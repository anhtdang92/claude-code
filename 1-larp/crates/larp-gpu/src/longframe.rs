//! What a long frame was made of, said in every build.
//!
//! The periodic lines give averages over a second or five, and the counts
//! of streaming work are a diagnostics build's debug lines: a release
//! build's log shows that a frame was long (the times between presents)
//! and not what the layer did in it. Here a few counts of that work are
//! kept in every build ([`add`]; and counters the frame line keeps anyway),
//! read at each present ([`Frames::frame`]), and a frame whose time from the
//! present before is `LARP_LONG_FRAME_MS` or more (45 by default; `0` turns
//! all of this off) is said in one info line with each count's share of
//! that frame: at most [`LINES_A_SECOND`] lines a second and
//! [`LINES_A_REPORT`] between two reports, the others counted. Every report
//! also says how many frames were over 33.4, 45 and 60 ms
//! ([`Frames::summary`]), and the first present says the settings a pacing
//! run goes by ([`start`]).
//!
//! The cost is some tens of atomic loads a present and an atomic add at
//! each counted event. Nothing is counted per draw: the events are a
//! texture event, a storage request, a mip handle's change, a submission.
//! A frame's share is what all threads did between its two presents, and
//! a time is counted when its work ends, not as it runs: a submission, a
//! copy back, a feed or a drain that ends just after a present is whole in
//! the next frame's share. The copies' time ("copies", `crate::host`'s
//! `PREPARING`) is each parallel job's own time until the jobs' excess over
//! the time they took together is taken off, so a present between the two
//! says too much for that frame and too little for the next.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// The counts kept here, since the start.
#[derive(Clone, Copy)]
pub(crate) enum C {
    /// Texture events of the title (`crate::texevents`), every kind.
    TexEvents,
    /// Bytes of placements read and detiled by the texture thread, and by
    /// a drain on the submit path, with the drains' microseconds.
    TexThreadBytes,
    TexDrainBytes,
    TexDrainUs,
    /// Level copies the drains sent to the card.
    TexCopies,
    /// The title's own texture objects fed at an unlock, a making or a
    /// video write-back, on the title's thread: textures, bytes read and
    /// detiled, microseconds.
    FeedTextures,
    FeedBytes,
    FeedUs,
    /// Mip handles (`crate::mips`): handed out; level sets grown or shrunk;
    /// released; reads into transient buffers and their bytes; bytes
    /// detiled as reads landed; bytes copied on the card; microseconds
    /// waited for the card's read-back.
    MipHanded,
    MipChanged,
    MipReleased,
    MipReads,
    MipReadBytes,
    MipDetiledBytes,
    MipCardBytes,
    MipCardWaitUs,
    /// Chunks of reserved buffers mapped and unmapped (`crate::sparse`).
    TilesMapped,
    TilesUnmapped,
    /// Storage requests finished by the workers and their destination
    /// bytes ([`storage_request`]).
    StorageRequests,
    StorageBytes,
    Count,
}

static TOTAL: [AtomicU64; C::Count as usize] = [const { AtomicU64::new(0) }; C::Count as usize];

/// `n` more of `c`.
#[inline]
pub(crate) fn add(c: C, n: u64) {
    TOTAL[c as usize].fetch_add(n, Relaxed);
}

/// A storage worker finished a request of `bytes` destination bytes
/// (`larp_hle`'s dstorage).
pub fn storage_request(bytes: u64) {
    add(C::StorageRequests, 1);
    add(C::StorageBytes, bytes);
}

/// The long-frame lines said in any one second at most.
const LINES_A_SECOND: u32 = 4;

/// The long-frame lines said between two reports at most: a scene whose
/// every frame is long (a loading screen, a threshold under the median)
/// says these and counts the rest.
const LINES_A_REPORT: u64 = 20;

/// `LARP_LONG_FRAME_MS`, in microseconds: `None` for `0` (nothing read or
/// said), 45 ms when unset or not a number.
fn parse_threshold(value: Option<&str>) -> Option<u32> {
    const DEFAULT: u32 = 45_000;
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Some(DEFAULT);
    };
    match value.parse::<f64>() {
        Ok(ms) if ms == 0.0 => None,
        Ok(ms) if ms > 0.0 && ms.is_finite() => Some((ms * 1e3).min(f64::from(u32::MAX)) as u32),
        _ => {
            tracing::warn!("LARP_LONG_FRAME_MS: {value:?} is not a number of milliseconds; 45 is used");
            Some(DEFAULT)
        }
    }
}

/// The threshold ([`parse_threshold`]), read once.
fn threshold() -> Option<u32> {
    static US: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *US.get_or_init(|| parse_threshold(std::env::var("LARP_LONG_FRAME_MS").ok().as_deref()))
}

/// How many of `sorted` (ascending) are over `us`.
fn over(sorted: &[u32], us: u32) -> usize {
    sorted.len() - sorted.partition_point(|&t| t <= us)
}

/// No more than [`LINES_A_SECOND`] in any second counted from the first
/// one allowed in it.
#[derive(Default)]
struct Limit {
    since: Option<Instant>,
    said: u32,
}

impl Limit {
    fn allow(&mut self, now: Instant) -> bool {
        if self.since.is_none_or(|since| now.saturating_duration_since(since) >= Duration::from_secs(1)) {
            (self.since, self.said) = (Some(now), 0);
        }
        self.said += 1;
        self.said <= LINES_A_SECOND
    }
}

// The figures read at each present. The first [`TAKEN`] are counters the
// one-second lines take (set to 0): `crate::host`'s stage times and copies,
// the record reads' sleeps, the heap's passes, the draws dropped.
const PREPARING_US: usize = 0;
const GPU_US: usize = 1;
const COPY_US: usize = 2;
const COPY_BYTES: usize = 3;
const BACK_US: usize = 4;
const BACK_BYTES: usize = 5;
const READ_SLEEPS: usize = 6;
const HEAP_PASSES: usize = 7;
const HEAP_US: usize = 8;
const DROPPED: usize = 9;
const TAKEN: usize = 10;
// Since the start: draws, submissions, host textures made by each
// `crate::texevents::Maker`, then [`TOTAL`].
const DRAWS: usize = 10;
const SUBMISSIONS: usize = 11;
const MADE_BY: usize = 12;
const COUNTED: usize = 16;
const FIGURES: usize = COUNTED + C::Count as usize;

fn read() -> [u64; FIGURES] {
    let mut v = [0; FIGURES];
    let [preparing, gpu, copy_us, copy_bytes, back_us, back_bytes, submissions] = crate::host::stage_counters();
    v[PREPARING_US] = preparing;
    v[GPU_US] = gpu;
    v[COPY_US] = copy_us;
    v[COPY_BYTES] = copy_bytes;
    v[BACK_US] = back_us;
    v[BACK_BYTES] = back_bytes;
    v[READ_SLEEPS] = crate::descriptor::read_sleeps();
    v[HEAP_PASSES] = crate::draw::HEAP_BUFFER_PASSES.load(Relaxed);
    v[HEAP_US] = crate::draw::HEAP_BUFFER_MICROS.load(Relaxed);
    v[DROPPED] = crate::draw::dropped_now();
    v[DRAWS] = crate::draw::drawn();
    v[SUBMISSIONS] = submissions;
    v[MADE_BY..MADE_BY + 4].copy_from_slice(&crate::texevents::made_by());
    for (figure, total) in v[COUNTED..].iter_mut().zip(&TOTAL) {
        *figure = total.load(Relaxed);
    }
    v
}

/// A long frame's line: its time and each figure's share of it; `queued`
/// host pipelines wait to be made and `making` are being made now; `unsaid`
/// long frames had no line since the last one.
fn line(us: u32, frame: u64, d: &[u64; FIGURES], [queued, making]: [u64; 2], unsaid: u64) -> String {
    let ms = |i: usize| d[i] as f64 / 1e3;
    let mb = |i: usize| d[i] as f64 / 1e6;
    let c = |c: C| d[COUNTED + c as usize];
    let c_ms = |c: C| d[COUNTED + c as usize] as f64 / 1e3;
    let c_mb = |c: C| d[COUNTED + c as usize] as f64 / 1e6;
    format!(
        "long frame: {:.1} ms (frame {frame}), {} draws, {} dropped, {} submissions; pipelines queued and not made \
         {queued}, being made now {making}; long frames not said since the last line {unsaid}\n  stages, each time in \
         the frame its work ended in: preparing {:.1} ms (copies {:.1} ms {:.2} MB, {} heap passes {:.1} ms), on the \
         GPU {:.1} ms, copying back {:.1} ms {:.2} MB\n  texture events {}, read by the texture thread {:.2} MB, by \
         drains {:.2} MB in {:.1} ms, {} level copies; title textures fed {} with {:.2} MB in {:.1} ms; textures made \
         by thread/drain/slot/worker {}/{}/{}/{}\n  mips: {} handed out, {} level changes, {} released, {} reads \
         {:.2} MB, detiled {:.2} MB, copied on the card {:.2} MB, waited for the card {:.1} ms; storage requests {} \
         with {:.2} MB; chunks mapped {}, unmapped {}; record read sleeps {}",
        f64::from(us) / 1e3,
        d[DRAWS],
        d[DROPPED],
        d[SUBMISSIONS],
        ms(PREPARING_US),
        ms(COPY_US),
        mb(COPY_BYTES),
        d[HEAP_PASSES],
        ms(HEAP_US),
        ms(GPU_US),
        ms(BACK_US),
        mb(BACK_BYTES),
        c(C::TexEvents),
        c_mb(C::TexThreadBytes),
        c_mb(C::TexDrainBytes),
        c_ms(C::TexDrainUs),
        c(C::TexCopies),
        c(C::FeedTextures),
        c_mb(C::FeedBytes),
        c_ms(C::FeedUs),
        d[MADE_BY],
        d[MADE_BY + 1],
        d[MADE_BY + 2],
        d[MADE_BY + 3],
        c(C::MipHanded),
        c(C::MipChanged),
        c(C::MipReleased),
        c(C::MipReads),
        c_mb(C::MipReadBytes),
        c_mb(C::MipDetiledBytes),
        c_mb(C::MipCardBytes),
        c_ms(C::MipCardWaitUs),
        c(C::StorageRequests),
        c_mb(C::StorageBytes),
        c(C::TilesMapped),
        c(C::TilesUnmapped),
        d[READ_SLEEPS],
    )
}

/// The presenter's state: the figures at the present before, and the lines
/// said and not said.
pub(crate) struct Frames {
    last: [u64; FIGURES],
    limit: Limit,
    /// Long frames with no line since the last line, and since the last
    /// summary those with a line and those without.
    unsaid: u64,
    lines: [u64; 2],
}

impl Frames {
    pub(crate) fn new() -> Frames {
        Frames {
            last: if threshold().is_some() { read() } else { [0; FIGURES] },
            limit: Limit::default(),
            unsaid: 0,
            lines: [0; 2],
        }
    }

    /// A present at `now`, `interval` microseconds after the one before
    /// (none before the first): the figures are read, and said if the
    /// frame was long.
    pub(crate) fn frame(&mut self, now: Instant, interval: Option<u32>) {
        let Some(long) = threshold() else { return };
        start();
        let figures = read();
        let d: [u64; FIGURES] = std::array::from_fn(|i| figures[i].saturating_sub(self.last[i]));
        self.last = figures;
        let Some(us) = interval.filter(|&us| us >= long) else { return };
        if !self.allow(now) {
            self.unsaid += 1;
            self.lines[1] += 1;
            return;
        }
        self.lines[0] += 1;
        let unsaid = std::mem::take(&mut self.unsaid);
        let [_, _, making, queued] = crate::pipeline::host_counts();
        tracing::info!("{}", line(us, crate::frame::current(), &d, [queued, making], unsaid));
    }

    /// Whether a long frame at `now` gets its line: fewer than
    /// [`LINES_A_REPORT`] said since the last report, and the second's
    /// limit.
    fn allow(&mut self, now: Instant) -> bool {
        self.lines[0] < LINES_A_REPORT && self.limit.allow(now)
    }

    /// The one-second lines took their counters: those count from 0 again.
    /// What was added to one between this present's read and its taking is
    /// in no frame's share.
    pub(crate) fn taken(&mut self) {
        self.last[..TAKEN].fill(0);
    }

    /// The report's line: of `sorted`, the times between presents since
    /// the last report in ascending microseconds, how many were long.
    pub(crate) fn summary(&mut self, sorted: &[u32]) {
        let Some(long) = threshold() else { return };
        whole_found();
        let [said, unsaid] = std::mem::take(&mut self.lines);
        if sorted.is_empty() {
            return;
        }
        let at = |share: f64| f64::from(sorted[((sorted.len() - 1) as f64 * share).round() as usize]) / 1e3;
        tracing::info!(
            "long frames over {} frames: {} over 33.4 ms, {} over 45 ms, {} over 60 ms; median {:.1} ms, 99th percentile \
             {:.1}; long frame lines (frames of {:.1} ms or more, LARP_LONG_FRAME_MS): {said} said, {unsaid} not said \
             (no more than {LINES_A_SECOND} a second, {LINES_A_REPORT} between two of these lines)",
            sorted.len(),
            over(sorted, 33_400),
            over(sorted, 45_000),
            over(sorted, 60_000),
            at(0.5),
            at(0.99),
            f64::from(long) / 1e3,
        );
    }
}

/// The name of a process priority class.
fn priority_name(class: u32) -> &'static str {
    match class {
        0x20 => "normal",
        0x40 => "idle",
        0x80 => "high",
        0x100 => "realtime",
        0x4000 => "below normal",
        0x8000 => "above normal",
        _ => "not known",
    }
}

/// Whether a line has said what `LARP_RT_WHOLE` came to
/// (`crate::sparse::whole_said`): the device's tiled resources are asked
/// at the first reserved buffer, which may come after the first present.
static WHOLE_SAID: AtomicBool = AtomicBool::new(false);

/// Says, once and at a report, what `LARP_RT_WHOLE` came to where the first
/// present's line ([`start`]) could not: the device not asked by then.
fn whole_found() {
    if WHOLE_SAID.load(Relaxed) {
        return;
    }
    let Some(found) = crate::sparse::whole_said() else { return };
    if !WHOLE_SAID.swap(true, Relaxed) {
        tracing::info!("pacing settings, LARP_RT_WHOLE as the device was found since the first present: {found}");
    }
}

/// A variable as the environment has it, for [`start`]'s line.
fn as_set(value: Result<String, std::env::VarError>) -> String {
    match value {
        Ok(value) => format!("{:?}", value.trim()),
        Err(std::env::VarError::NotPresent) => "not set in the environment".to_owned(),
        Err(std::env::VarError::NotUnicode(value)) => format!("{value:?} (not Unicode)"),
    }
}

/// Said once, at the first present: the settings a pacing run goes by, so
/// its log shows what it ran with. The variables are as the environment
/// has them: a setting may also come from the settings file (the frame
/// rate's cap does), which this does not read.
fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let said = |name: &str| as_set(std::env::var(name));
        // SAFETY: a plain query of this process.
        let class = unsafe {
            use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetPriorityClass};
            GetPriorityClass(GetCurrentProcess())
        };
        let kept = match crate::mips::kept_cap() {
            Some(bytes) => format!("no more than {} MB kept", bytes >> 20),
            None => "the limit worked out from the card's budget".to_owned(),
        };
        let long = match threshold() {
            Some(us) => format!("frames of {:.1} ms or more are said", f64::from(us) / 1e3),
            None => "off".to_owned(),
        };
        let whole = crate::sparse::whole_said();
        if whole.is_some() {
            WHOLE_SAID.store(true, Relaxed);
        }
        tracing::info!(
            "pacing settings at the first present: process priority class {} ({class:#x}); LARP_FRAME_RATE {}; \
             LARP_KEPT_MIPS_MB {} ({kept}); LARP_RT_WHOLE {} ({}); LARP_LONG_FRAME_MS: {long}",
            priority_name(class),
            said("LARP_FRAME_RATE"),
            said("LARP_KEPT_MIPS_MB"),
            said("LARP_RT_WHOLE"),
            whole.as_deref().unwrap_or(
                "the device's tiled resources not asked yet: said in a line of its own at the first report after they are"
            ),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_threshold_is_milliseconds_with_45_by_default_and_0_for_off() {
        assert_eq!(parse_threshold(None), Some(45_000));
        assert_eq!(parse_threshold(Some("")), Some(45_000));
        assert_eq!(parse_threshold(Some(" 60 ")), Some(60_000));
        assert_eq!(parse_threshold(Some("33.4")), Some(33_400));
        assert_eq!(parse_threshold(Some("0")), None);
        assert_eq!(parse_threshold(Some("0.0")), None);
        assert_eq!(parse_threshold(Some("-5")), Some(45_000));
        assert_eq!(parse_threshold(Some("long")), Some(45_000));
        assert_eq!(parse_threshold(Some("1e30")), Some(u32::MAX));
    }

    #[test]
    fn frames_over_a_time_are_those_strictly_longer() {
        let sorted = [16_000, 33_400, 33_401, 45_000, 45_001, 61_000];
        assert_eq!(over(&sorted, 33_400), 4);
        assert_eq!(over(&sorted, 45_000), 2);
        assert_eq!(over(&sorted, 60_000), 1);
        assert_eq!(over(&[], 45_000), 0);
    }

    #[test]
    fn no_more_than_four_lines_in_a_second_and_the_next_second_starts_again() {
        let start = Instant::now();
        let mut limit = Limit::default();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let allowed: Vec<bool> = (0..8).map(|i| limit.allow(at(i * 50))).collect();
        assert_eq!(allowed, [true, true, true, true, false, false, false, false]);
        assert!(!limit.allow(at(999)));
        assert!(limit.allow(at(1000)));
        assert!(limit.allow(at(1900)));
        // A second counted from the first line allowed in it.
        assert!(limit.allow(at(1950)));
        assert!(limit.allow(at(1990)));
        assert!(!limit.allow(at(1999)));
        assert!(limit.allow(at(2000)));
    }

    #[test]
    fn the_line_gives_each_figure_its_share_in_its_unit() {
        let mut d = [0u64; FIGURES];
        d[DRAWS] = 5210;
        d[PREPARING_US] = 9_100;
        d[COPY_BYTES] = 1_250_000;
        d[MADE_BY + 3] = 8;
        d[COUNTED + C::MipReadBytes as usize] = 6_200_000;
        d[COUNTED + C::StorageRequests as usize] = 14;
        d[COUNTED + C::FeedUs as usize] = 1_100;
        let line = line(52_300, 77, &d, [40, 2], 3);
        assert!(
            line.starts_with(
                "long frame: 52.3 ms (frame 77), 5210 draws, 0 dropped, 0 submissions; pipelines queued and not made 40, \
                 being made now 2; long frames not said since the last line 3\n  stages, "
            ),
            "{line}"
        );
        assert!(line.lines().all(|l| l.len() <= 230), "{line}");
        assert_eq!(line.lines().count(), 4, "{line}");
        assert!(line.lines().skip(1).all(|l| l.starts_with("  ") && !l.starts_with("   ")), "{line}");
        assert!(line.contains("preparing 9.1 ms (copies 0.0 ms 1.25 MB, 0 heap passes 0.0 ms)"), "{line}");
        assert!(line.contains("thread/drain/slot/worker 0/0/0/8"), "{line}");
        assert!(line.contains("0 reads 6.20 MB"), "{line}");
        assert!(line.contains("storage requests 14 with 0.00 MB"), "{line}");
        assert!(line.contains("title textures fed 0 with 0.00 MB in 1.1 ms"), "{line}");
        assert!(line.ends_with("chunks mapped 0, unmapped 0; record read sleeps 0"), "{line}");
    }

    #[test]
    fn a_variable_is_said_as_the_environment_has_it() {
        assert_eq!(as_set(Ok(" 30 ".to_owned())), "\"30\"");
        assert_eq!(as_set(Err(std::env::VarError::NotPresent)), "not set in the environment");
        assert!(as_set(Err(std::env::VarError::NotUnicode("x".into()))).ends_with("(not Unicode)"));
    }

    #[test]
    fn no_more_than_twenty_lines_between_two_reports() {
        let start = Instant::now();
        let mut frames = Frames { last: [0; FIGURES], limit: Limit::default(), unsaid: 0, lines: [0; 2] };
        // A long frame every 300 ms: the second's limit never refuses one.
        let mut said = 0;
        for i in 0..30 {
            if frames.allow(start + Duration::from_millis(i * 300)) {
                frames.lines[0] += 1;
                said += 1;
            }
        }
        assert_eq!(said, LINES_A_REPORT);
        // A report takes the count.
        frames.lines = [0; 2];
        assert!(frames.allow(start + Duration::from_secs(10)));
    }

    #[test]
    fn a_taken_counter_counts_from_0_again() {
        let mut frames = Frames { last: [7; FIGURES], limit: Limit::default(), unsaid: 0, lines: [0; 2] };
        frames.taken();
        assert!(frames.last[..TAKEN].iter().all(|&n| n == 0));
        assert!(frames.last[TAKEN..].iter().all(|&n| n == 7));
    }
}
