//! Live telemetry stream (`LARP_TELEMETRY_JSONL`) emitted from the same
//! lock-free counters as the F9 overlay, independent of whether the overlay
//! is visible.
//!
//! - `LARP_TELEMETRY_JSONL=<path>`: enables JSONL emission when non-empty.
//! - `LARP_TELEMETRY_INTERVAL_MS=<ms>`: emit interval in `[250, 5000]` (default `500`).
//!
//! Writes happen on a dedicated background thread over a bounded channel with
//! `try_send`, so disk stalls never block presentation or submission.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::hostmem::{Place, Pool};

const DEFAULT_INTERVAL_MS: u64 = 500;
const MIN_INTERVAL_MS: u64 = 250;
const MAX_INTERVAL_MS: u64 = 5000;
const RATE_OVER_MS: f32 = 1000.0;
const LOWS_OVER_MS: f32 = 60_000.0;
const LOWS_LEAST: usize = 30;
const PRESENT_SAMPLES: usize = 5;
const GRAPH_MAX_FRAMES: usize = 240;

static ENABLED: OnceLock<bool> = OnceLock::new();
static SENDER: OnceLock<Option<SyncSender<String>>> = OnceLock::new();
static PRESENTS: AtomicU64 = AtomicU64::new(0);
static LAST_SECOND: Mutex<Option<SecondSample>> = Mutex::new(None);
static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);
static START: OnceLock<Instant> = OnceLock::new();
static WARN_DROPPED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Default)]
pub(crate) struct SecondSample {
    pub fps: f64,
    pub frame_ms: f64,
    pub prep_ms: f64,
    pub gpu_ms: f64,
    pub gpu_busy_pct: f64,
    pub copy_ms: f64,
    pub copy_mb: f64,
    pub back_ms: f64,
    pub back_mb: f64,
    pub draws: f64,
    pub dropped: f64,
}

struct Sampler {
    interval: Duration,
    last: Instant,
    has_last: bool,
    times: VecDeque<f32>,
    minute: VecDeque<f32>,
    minute_ms: f32,
    emitted: Option<Instant>,
    presents: VecDeque<(Instant, u64)>,
    /// Title frames counted since the first, and those a whole tick late.
    pace: PaceCount,
}

/// How well title frames keep to the frame clock's interval: every frame
/// since the first is counted, so a whole run's share on time can be read
/// off the last record (`scripts/lock-report.py`).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct PaceCount {
    frames: u64,
    /// Within [`ON_PACE_MS`] of the interval.
    on_pace: u64,
    /// Half an interval late or more: a tick was missed.
    missed: u64,
}

/// How far from the interval a frame may be and still count as on pace.
const ON_PACE_MS: f32 = 2.0;

impl PaceCount {
    fn add(&mut self, ms: f32, interval_ms: f32) {
        self.frames += 1;
        if (ms - interval_ms).abs() <= ON_PACE_MS {
            self.on_pace += 1;
        }
        if ms >= interval_ms * 1.5 {
            self.missed += 1;
        }
    }
}

/// The share of the last minute's frames within [`ON_PACE_MS`] of
/// `interval_ms`, in percent, and how many of them missed a tick.
fn minute_pace(minute: &VecDeque<f32>, interval_ms: f32) -> Option<(f64, u64)> {
    if minute.is_empty() || interval_ms <= 0.0 {
        return None;
    }
    let mut count = PaceCount::default();
    for &ms in minute {
        count.add(ms, interval_ms);
    }
    Some((
        count.on_pace as f64 * 100.0 / count.frames as f64,
        count.missed,
    ))
}

fn clamp_interval_ms(raw: Option<&str>) -> u64 {
    raw.and_then(|s| s.trim().parse::<u64>().ok())
        .map_or(DEFAULT_INTERVAL_MS, |v| {
            v.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS)
        })
}

fn configured_path() -> Option<String> {
    std::env::var("LARP_TELEMETRY_JSONL")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn enabled() -> bool {
    *ENABLED.get_or_init(|| {
        let on = configured_path().is_some();
        if on {
            let _ = START.get_or_init(Instant::now);
            let _ = sender();
        }
        on
    })
}

fn sender() -> Option<&'static SyncSender<String>> {
    SENDER
        .get_or_init(|| {
            let path = configured_path()?;
            let file_path = Path::new(&path);
            if let Some(parent) = file_path.parent().filter(|p| !p.as_os_str().is_empty())
                && let Err(error) = std::fs::create_dir_all(parent)
            {
                tracing::warn!(path = %file_path.display(), %error, "telemetry: could not create parent directory");
                return None;
            }
            let file: File = match OpenOptions::new().create(true).append(true).open(file_path) {
                Ok(f) => f,
                Err(error) => {
                    tracing::warn!(path = %file_path.display(), %error, "telemetry: could not open JSONL output");
                    return None;
                }
            };
            let interval_ms = clamp_interval_ms(std::env::var("LARP_TELEMETRY_INTERVAL_MS").ok().as_deref());
            tracing::info!(path = %file_path.display(), interval_ms, "telemetry: live JSONL stream active");
            let (tx, rx) = sync_channel::<String>(64);
            let builder = std::thread::Builder::new().name("larp-telemetry".into());
            if let Err(error) = builder.spawn(move || {
                let mut writer = BufWriter::new(file);
                while let Ok(line) = rx.recv() {
                    if writeln!(writer, "{line}").is_err() || writer.flush().is_err() {
                        break;
                    }
                }
            }) {
                tracing::warn!(%error, "telemetry: failed to spawn writer thread");
                return None;
            }
            Some(tx)
        })
        .as_ref()
}

/// Counts one swap-chain `Present` (title or generated frame).
pub(crate) fn presented() {
    if !enabled() {
        return;
    }
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// Records the latest 1-second aggregate metrics from `Meter`.
pub(crate) fn second(sample: SecondSample) {
    if !enabled() {
        return;
    }
    *LAST_SECOND.lock().unwrap_or_else(|e| e.into_inner()) = Some(sample);
}

/// Samples frame timing and emits a JSONL record at the configured interval.
pub(crate) fn frame() {
    if !enabled() {
        return;
    }
    let Some(tx) = sender() else {
        return;
    };
    let now = Instant::now();
    let interval_ms =
        clamp_interval_ms(std::env::var("LARP_TELEMETRY_INTERVAL_MS").ok().as_deref());
    let mut held = SAMPLER.lock().unwrap_or_else(|e| e.into_inner());
    let s = held.get_or_insert_with(|| Sampler {
        interval: Duration::from_millis(interval_ms),
        last: now,
        has_last: false,
        times: VecDeque::with_capacity(GRAPH_MAX_FRAMES + 1),
        minute: VecDeque::new(),
        minute_ms: 0.0,
        emitted: None,
        presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
        pace: PaceCount::default(),
    });
    if s.has_last {
        let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
        s.times.push_back(ms);
        if s.times.len() > GRAPH_MAX_FRAMES {
            s.times.pop_front();
        }
        s.minute.push_back(ms);
        s.minute_ms += ms;
        s.pace
            .add(ms, crate::frame::pace_interval().as_secs_f32() * 1000.0);
        while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
            s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
        }
    } else {
        s.has_last = true;
    }
    s.last = now;
    if s.emitted
        .is_some_and(|at| now.duration_since(at) < s.interval)
    {
        return;
    }
    s.emitted = Some(now);
    s.presents
        .push_back((now, PRESENTS.load(Ordering::Relaxed)));
    if s.presents.len() > PRESENT_SAMPLES {
        s.presents.pop_front();
    }

    let line = build_record(s, now);
    if tx.try_send(line).is_err() && !WARN_DROPPED.swap(true, Ordering::Relaxed) {
        tracing::warn!("telemetry: writer channel full, dropping samples");
    }
}

fn compute_rate_and_frame_ms(times: &VecDeque<f32>) -> (f64, f64) {
    let (mut n, mut sum) = (0u32, 0.0f32);
    for &ms in times.iter().rev() {
        if sum >= RATE_OVER_MS {
            break;
        }
        n += 1;
        sum += ms;
    }
    if n == 0 || sum <= 0.0 {
        return (0.0, 0.0);
    }
    let avg_ms = f64::from(sum) / f64::from(n);
    (1000.0 / avg_ms, avg_ms)
}

fn compute_lows(minute: &VecDeque<f32>) -> Option<(f64, f64, f64)> {
    if minute.len() < LOWS_LEAST {
        return None;
    }
    let mut slowest: Vec<f32> = minute.iter().copied().collect();
    slowest.sort_by(|a, b| b.total_cmp(a));
    let mean_top = |share: f32| -> f64 {
        let k = ((slowest.len() as f32 * share).ceil() as usize)
            .max(1)
            .min(slowest.len());
        f64::from(slowest[..k].iter().sum::<f32>()) / k as f64
    };
    Some((mean_top(0.01), mean_top(0.001), f64::from(slowest[0])))
}

fn pool_key(pool: Pool) -> &'static str {
    match pool {
        Pool::Streamed => "streamed",
        Pool::Textures => "textures",
        Pool::Copies => "copies",
        Pool::FedHeap => "fed_heap",
        Pool::Geometry => "geometry",
        Pool::RayTracing => "ray_tracing",
        Pool::Bind => "bind",
        Pool::FrameGen => "frame_gen",
        Pool::Sharpen => "sharpen",
        Pool::Upload => "upload",
        Pool::ReadBack => "read_back",
        Pool::Diagnostics => "diagnostics",
        Pool::AliasPool => "alias_pool",
    }
}

struct Snapshot {
    ts_ms: u64,
    uptime_ms: u64,
    fps: f64,
    fg_fps: Option<f64>,
    frame_ms: f64,
    lows: Option<(f64, f64, f64)>,
    sec: SecondSample,
    ram_gb: f64,
    vram: Option<[f64; 4]>, // [used, target, budget, shared]
    pipelines: [u64; 3],    // [ready, compiling, queued]
    pools_mb: Vec<(&'static str, f64)>,
    /// The frame clock's interval in ms, and whether a cap sets it.
    pace_ms: f64,
    capped: bool,
    minute_pace: Option<(f64, u64)>,
    pace: PaceCount,
}

fn build_record(s: &Sampler, now: Instant) -> String {
    let ts_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let uptime_ms = START
        .get()
        .map_or(0, |t0| now.duration_since(*t0).as_millis() as u64);

    let (inst_fps, inst_ms) = compute_rate_and_frame_ms(&s.times);
    let pace_ms = crate::frame::pace_interval().as_secs_f64() * 1000.0;
    let sec = LAST_SECOND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_default();
    let fps = if inst_fps > 0.0 { inst_fps } else { sec.fps };
    let frame_ms = if inst_ms > 0.0 { inst_ms } else { sec.frame_ms };

    let fg_fps = match (s.presents.front(), s.presents.back()) {
        (Some(&(t0, c0)), Some(&(t1, c1)))
            if crate::dlssfg::generated_each() > 0 && t1 > t0 && c1 >= c0 =>
        {
            Some((c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64())
        }
        _ => None,
    };

    let gb = |bytes: u64| bytes as f64 / f64::from(1u32 << 30);
    let ram_gb = gb(crate::host::private_resident());
    let vram = crate::host::host()
        .and_then(|h| h.video_memory_groups())
        .map(|g| {
            let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
            [gb(g[0][1]), gb(target), gb(g[0][0]), gb(g[1][1])]
        });

    let [made, loaded, making, waiting] = crate::pipeline::host_counts();
    let pipelines = [made + loaded, making, waiting.saturating_sub(making)];

    let account = crate::hostmem::now();
    let pools_mb = account
        .largest(Place::Card)
        .into_iter()
        .map(|(p, bytes)| (pool_key(p), bytes as f64 / f64::from(1u32 << 20)))
        .collect();

    format_snapshot(&Snapshot {
        ts_ms,
        uptime_ms,
        fps,
        fg_fps,
        frame_ms,
        lows: compute_lows(&s.minute),
        sec,
        ram_gb,
        vram,
        pipelines,
        pools_mb,
        pace_ms,
        capped: crate::frame::cap_interval().is_some(),
        minute_pace: minute_pace(&s.minute, pace_ms as f32),
        pace: s.pace,
    })
}

fn push_f64(out: &mut String, v: f64, decimals: usize) {
    if v.is_finite() {
        let _ = write!(out, "{v:.decimals$}");
    } else {
        out.push_str("null");
    }
}

fn push_opt_f64(out: &mut String, v: Option<f64>, decimals: usize) {
    match v {
        Some(x) => push_f64(out, x, decimals),
        None => out.push_str("null"),
    }
}

fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn format_snapshot(snap: &Snapshot) -> String {
    let mut out = String::with_capacity(512);
    let _ = write!(
        out,
        "{{\"ts_ms\":{},\"uptime_ms\":{},\"fps\":",
        snap.ts_ms, snap.uptime_ms
    );
    push_f64(&mut out, snap.fps, 2);
    out.push_str(",\"fg_fps\":");
    push_opt_f64(&mut out, snap.fg_fps, 2);
    out.push_str(",\"frame_ms\":");
    push_f64(&mut out, snap.frame_ms, 2);
    out.push_str(",\"p1_low_ms\":");
    push_opt_f64(&mut out, snap.lows.map(|l| l.0), 2);
    out.push_str(",\"p01_low_ms\":");
    push_opt_f64(&mut out, snap.lows.map(|l| l.1), 2);
    out.push_str(",\"longest_ms\":");
    push_opt_f64(&mut out, snap.lows.map(|l| l.2), 2);
    out.push_str(",\"prep_ms\":");
    push_f64(&mut out, snap.sec.prep_ms, 2);
    out.push_str(",\"gpu_ms\":");
    push_f64(&mut out, snap.sec.gpu_ms, 2);
    out.push_str(",\"gpu_busy_pct\":");
    push_f64(&mut out, snap.sec.gpu_busy_pct, 1);
    out.push_str(",\"copy_ms\":");
    push_f64(&mut out, snap.sec.copy_ms, 2);
    out.push_str(",\"copy_mb\":");
    push_f64(&mut out, snap.sec.copy_mb, 2);
    out.push_str(",\"back_ms\":");
    push_f64(&mut out, snap.sec.back_ms, 2);
    out.push_str(",\"back_mb\":");
    push_f64(&mut out, snap.sec.back_mb, 2);
    out.push_str(",\"draws\":");
    push_f64(&mut out, snap.sec.draws, 0);
    out.push_str(",\"dropped\":");
    push_f64(&mut out, snap.sec.dropped, 2);
    out.push_str(",\"ram_gb\":");
    push_f64(&mut out, snap.ram_gb, 2);
    out.push_str(",\"vram_used_gb\":");
    push_opt_f64(&mut out, snap.vram.map(|v| v[0]), 2);
    out.push_str(",\"vram_target_gb\":");
    push_opt_f64(&mut out, snap.vram.map(|v| v[1]), 2);
    out.push_str(",\"vram_budget_gb\":");
    push_opt_f64(&mut out, snap.vram.map(|v| v[2]), 2);
    out.push_str(",\"shared_vram_gb\":");
    push_opt_f64(&mut out, snap.vram.map(|v| v[3]), 2);
    let _ = write!(
        out,
        ",\"pipelines_ready\":{},\"pipelines_compiling\":{},\"pipelines_queued\":{},\"vram_pools\":{{",
        snap.pipelines[0], snap.pipelines[1], snap.pipelines[2]
    );
    for (i, &(name, mb)) in snap.pools_mb.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_str(&mut out, name);
        out.push(':');
        push_f64(&mut out, mb, 1);
    }
    out.push_str("},\"pace_ms\":");
    push_f64(&mut out, snap.pace_ms, 3);
    let _ = write!(out, ",\"pace_capped\":{},\"on_pace_pct\":", snap.capped);
    push_opt_f64(&mut out, snap.minute_pace.map(|m| m.0), 3);
    out.push_str(",\"missed_minute\":");
    match snap.minute_pace {
        Some((_, missed)) => {
            let _ = write!(out, "{missed}");
        }
        None => out.push_str("null"),
    }
    let _ = write!(
        out,
        ",\"frames_total\":{},\"on_pace_total\":{},\"missed_total\":{}}}",
        snap.pace.frames, snap.pace.on_pace, snap.pace.missed
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_clamping_respects_bounds() {
        assert_eq!(clamp_interval_ms(None), 500);
        assert_eq!(clamp_interval_ms(Some("bad")), 500);
        assert_eq!(clamp_interval_ms(Some("50")), 250);
        assert_eq!(clamp_interval_ms(Some(" 750 ")), 750);
        assert_eq!(clamp_interval_ms(Some("99999")), 5000);
    }

    #[test]
    fn lows_and_rate_compute_correctly() {
        let mut times = VecDeque::new();
        for _ in 0..40 {
            times.push_back(20.0);
        }
        let (fps, avg) = compute_rate_and_frame_ms(&times);
        assert!((fps - 50.0).abs() < 0.01);
        assert!((avg - 20.0).abs() < 0.01);

        let mut minute = VecDeque::new();
        for i in 0..100 {
            minute.push_back(if i == 0 { 120.0 } else { 20.0 });
        }
        let (p1, p01, longest) = compute_lows(&minute).unwrap();
        assert!((p1 - 120.0).abs() < 0.01);
        assert!((p01 - 120.0).abs() < 0.01);
        assert!((longest - 120.0).abs() < 0.01);
    }

    #[test]
    fn frames_count_as_on_pace_late_or_missed() {
        let mut count = PaceCount::default();
        for ms in [33.3, 34.9, 31.5, 36.0, 50.0, 66.7] {
            count.add(ms, 33.333);
        }
        assert_eq!(
            count,
            PaceCount {
                frames: 6,
                on_pace: 3,
                missed: 2
            }
        );
        let minute: VecDeque<f32> = [33.3, 33.4, 33.2, 66.7].into_iter().collect();
        let (pct, missed) = minute_pace(&minute, 33.333).unwrap();
        assert!((pct - 75.0).abs() < 1e-9);
        assert_eq!(missed, 1);
        assert!(minute_pace(&VecDeque::new(), 33.333).is_none());
    }

    #[test]
    fn json_formatting_and_escaping_are_valid() {
        let snap = Snapshot {
            ts_ms: 1_700_000_000_000,
            uptime_ms: 4200,
            fps: 33.33,
            fg_fps: Some(66.66),
            frame_ms: 30.0,
            lows: Some((45.5, 62.1, 80.0)),
            sec: SecondSample {
                fps: 33.0,
                frame_ms: 30.3,
                prep_ms: 4.1,
                gpu_ms: 12.5,
                gpu_busy_pct: 74.2,
                copy_ms: 0.2,
                copy_mb: 0.3,
                back_ms: 0.0,
                back_mb: 0.0,
                draws: 4200.0,
                dropped: 0.0,
            },
            ram_gb: 11.4,
            vram: Some([8.5, 11.0, 12.0, 0.2]),
            pipelines: [80000, 2, 10],
            pools_mb: vec![("streamed", 3200.5), ("textures", 1100.0)],
            pace_ms: 33.333,
            capped: true,
            minute_pace: Some((99.5, 1)),
            pace: PaceCount {
                frames: 1000,
                on_pace: 995,
                missed: 1,
            },
        };
        let json = format_snapshot(&snap);
        assert!(json.starts_with('{') && json.ends_with('}'));
        assert!(json.contains("\"fps\":33.33"));
        assert!(json.contains("\"fg_fps\":66.66"));
        assert!(json.contains("\"vram_pools\":{\"streamed\":3200.5,\"textures\":1100.0}"));
        assert!(json.contains(
            "\"pace_ms\":33.333,\"pace_capped\":true,\"on_pace_pct\":99.500,\"missed_minute\":1,\
             \"frames_total\":1000,\"on_pace_total\":995,\"missed_total\":1}"
        ));

        let mut escaped = String::new();
        push_json_str(&mut escaped, "a\"b\\c\n");
        assert_eq!(escaped, "\"a\\\"b\\\\c\\n\"");
    }
}
