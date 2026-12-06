//! Leitor incremental de telemetria ao vivo (`LARP_TELEMETRY_JSONL`) + tail de
//! `logs\play.log`, classificação automática de gargalos e gerador de resumo
//! sanitizado pronto para análise Multi-IA (ChatGPT 6 Astra / Claude).

use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::Path;

use crate::json::{self, Value};

const MAX_SAMPLES: usize = 120;
const MAX_LOG_ALERTS: usize = 32;
// Desconsidera picos espúrios de inicialização (quadros de menos de 1 ms).
const MAX_FPS: f64 = 1000.0;

fn fps_valido(fps: f64) -> bool {
    fps > 0.0 && fps <= MAX_FPS
}

#[derive(Clone, Debug, Default)]
pub struct Sample {
    pub uptime_ms: u64,
    pub fps: f64,
    pub fg_fps: Option<f64>,
    pub frame_ms: f64,
    pub p1_low_ms: Option<f64>,
    pub p01_low_ms: Option<f64>,
    pub longest_ms: Option<f64>,
    pub prep_ms: f64,
    pub gpu_ms: f64,
    pub gpu_busy_pct: f64,
    pub copy_mb: f64,
    pub draws: u64,
    pub ram_gb: f64,
    pub vram_used_gb: Option<f64>,
    pub vram_budget_gb: Option<f64>,
    pub shared_vram_gb: Option<f64>,
    pub pipelines_ready: u64,
    pub pipelines_compiling: u64,
    pub pipelines_queued: u64,
}

#[derive(Clone, Debug, Default)]
pub struct ResumoAoVivo {
    pub fps_atual: f64,
    pub fps_medio: f64,
    pub fps_1_low: Option<f64>,
    pub frame_ms_atual: f64,
    pub gpu_busy_pct: f64,
    pub vram_usada_gb: Option<f64>,
    pub vram_total_gb: Option<f64>,
    pub vram_pct: Option<f32>,
    pub ram_usada_gb: f64,
    pub ram_pct: f32,
    pub gpu_temp_c: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct LiveTelemetry {
    pub samples: VecDeque<Sample>,
    pub log_alerts: VecDeque<String>,
    pub erro_0x887a0005: usize,
    pub erro_regions: usize,
    pub dred_capturado: bool,
    jsonl_offset: u64,
    log_offset: u64,
}

impl LiveTelemetry {
    pub fn reset(&mut self) {
        self.samples.clear();
        self.log_alerts.clear();
        self.erro_0x887a0005 = 0;
        self.erro_regions = 0;
        self.dred_capturado = false;
        self.jsonl_offset = 0;
        self.log_offset = 0;
    }

    pub fn poll(&mut self, jsonl_path: &Path, play_log_path: &Path) {
        self.poll_jsonl(jsonl_path);
        self.poll_log(play_log_path);
    }

    fn poll_jsonl(&mut self, path: &Path) {
        let Ok(meta) = std::fs::metadata(path) else { return };
        if meta.len() < self.jsonl_offset {
            self.jsonl_offset = 0;
            self.samples.clear();
        }
        let Ok(mut file) = File::open(path) else { return };
        if file.seek(SeekFrom::Start(self.jsonl_offset)).is_err() {
            return;
        }
        let mut reader = BufReader::new(file);
        let mut line = String::new();
        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            self.jsonl_offset += n as u64;
            if let Some(s) = parse_sample_line(line.trim()) {
                if self.samples.len() >= MAX_SAMPLES {
                    self.samples.pop_front();
                }
                self.samples.push_back(s);
            }
            line.clear();
        }
    }

    fn poll_log(&mut self, path: &Path) {
        let Ok(meta) = std::fs::metadata(path) else { return };
        if meta.len() < self.log_offset {
            self.log_offset = 0;
            self.log_alerts.clear();
            self.erro_0x887a0005 = 0;
            self.erro_regions = 0;
            self.dred_capturado = false;
        }
        let Ok(mut file) = File::open(path) else { return };
        if file.seek(SeekFrom::Start(self.log_offset)).is_err() {
            return;
        }
        let mut reader = BufReader::new(file);
        let mut line = String::new();
        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            self.log_offset += n as u64;
            let clean = strip_ansi(line.trim());
            if clean.contains("0x887A0005") || clean.to_ascii_lowercase().contains("device removed") {
                self.erro_0x887a0005 += 1;
                self.push_alert(clean.clone());
            } else if clean.contains("larp_gpu::regions:") && clean.contains(" ERROR ") {
                self.erro_regions += 1;
                self.push_alert(clean.clone());
            } else if clean.contains(" ERROR ") || clean.contains(" WARN ") {
                self.push_alert(clean.clone());
            }
            if (clean.contains("DRED") || clean.to_ascii_lowercase().contains("breadcrumb"))
                && !clean.contains("device-removed data is off")
            {
                self.dred_capturado = true;
                self.push_alert(clean);
            }
            line.clear();
        }
    }

    fn push_alert(&mut self, msg: String) {
        if self.log_alerts.len() >= MAX_LOG_ALERTS {
            self.log_alerts.pop_front();
        }
        self.log_alerts.push_back(sanitize_user_path(&msg));
    }

    pub fn latest(&self) -> Option<&Sample> {
        self.samples.back()
    }

    fn fps_validos(&self) -> impl DoubleEndedIterator<Item = f64> + '_ {
        self.samples.iter().map(|s| s.fps).filter(|&fps| fps_valido(fps))
    }

    /// FPS nativo recente, do mais antigo ao mais novo, sem preencher lacunas.
    pub fn serie_fps(&self, max_pontos: usize) -> Vec<f32> {
        let mut pontos: Vec<_> = self.fps_validos().rev().take(max_pontos).map(|fps| fps as f32).collect();
        pontos.reverse();
        pontos
    }

    /// Uso de memória do processo LARP em GiB. As barras de memória usam frações de 0 a 1.
    pub fn resumo_ao_vivo(&self, ram_total_mb: u64, vram_total_mb: u64) -> Option<ResumoAoVivo> {
        let s = self.latest()?;
        let (soma, n) = self.fps_validos().fold((0.0, 0usize), |(soma, n), fps| (soma + fps, n + 1));
        let vram_usada_gb = s.vram_used_gb.filter(|v| v.is_finite() && *v >= 0.0);
        let vram_total_gb = if vram_total_mb > 0 {
            Some(vram_total_mb as f64 / 1024.0)
        } else {
            s.vram_budget_gb.filter(|v| v.is_finite() && *v > 0.0)
        };
        let fracao = |usada: f64, total: f64| (usada / total).clamp(0.0, 1.0) as f32;
        let ram_usada_gb = if s.ram_gb.is_finite() { s.ram_gb.max(0.0) } else { 0.0 };
        Some(ResumoAoVivo {
            fps_atual: if fps_valido(s.fps) { s.fps } else { 0.0 },
            fps_medio: if n == 0 { 0.0 } else { soma / n as f64 },
            fps_1_low: s.p1_low_ms.filter(|ms| ms.is_finite() && *ms > 0.0)
                .map(|ms| 1000.0 / ms).filter(|fps| fps.is_finite()),
            frame_ms_atual: if s.frame_ms.is_finite() { s.frame_ms.max(0.0) } else { 0.0 },
            gpu_busy_pct: if s.gpu_busy_pct.is_finite() { s.gpu_busy_pct.clamp(0.0, 100.0) } else { 0.0 },
            vram_usada_gb,
            vram_total_gb,
            vram_pct: vram_usada_gb.zip(vram_total_gb).map(|(u, t)| fracao(u, t)),
            ram_usada_gb,
            ram_pct: if ram_total_mb == 0 { 0.0 } else { fracao(ram_usada_gb, ram_total_mb as f64 / 1024.0) },
            gpu_temp_c: crate::hardware::consultar_temp_gpu(),
        })
    }

    pub fn classificar_gargalo(&self) -> &'static str {
        if self.erro_0x887a0005 > 0 {
            return "FALHA GPU (0x887A0005 / Device Removed)";
        }
        let Some(s) = self.latest() else {
            return "Aguardando amostras de telemetria";
        };
        if s.pipelines_compiling > 0 || s.pipelines_queued > 0 {
            return "Compilação de pipelines em andamento";
        }
        if s.shared_vram_gb.is_some_and(|sh| sh >= 0.5) {
            return "Pressão de VRAM (usando memória compartilhada)";
        }
        if s.gpu_ms >= 16.0 || s.gpu_busy_pct >= 92.0 {
            return "Limitado pela GPU (saturação de shaders/resolução)";
        }
        if s.prep_ms >= 10.0 {
            return "Limitado por CPU Prep (submissão D3D12)";
        }
        if s.draws >= 500 && s.frame_ms - (s.prep_ms + s.gpu_ms) >= 15.0 {
            return "Limitado por CPU do título / sincronização";
        }
        "Fluxo equilibrado"
    }

    pub fn resumo_multi_ia(&self) -> String {
        let mut out = String::from("## Pacote de Contexto Multi-IA — AconteseNvidia v1.1\n");
        if let Some(s) = self.latest() {
            let vram = s.vram_used_gb.unwrap_or(0.0);
            let budget = s.vram_budget_gb.unwrap_or(0.0);
            let shared = s.shared_vram_gb.unwrap_or(0.0);
            out.push_str(&format!(
                "- **Última amostra:** FPS `{:.1}` | Frame `{:.1}` ms | Prep `{:.1}` ms | GPU `{:.1}` ms (`{:.0}%`) | Draws `{}` | VRAM `{:.2}/{:.2}` GB (Shared `{:.2}` GB) | RAM `{:.2}` GB\n",
                s.fps, s.frame_ms, s.prep_ms, s.gpu_ms, s.gpu_busy_pct, s.draws, vram, budget, shared, s.ram_gb
            ));
        }
        out.push_str(&format!("- **Classificação atual:** {}\n", self.classificar_gargalo()));
        out.push_str(&format!(
            "- **Erros:** `0x887A0005`={} | `larp_gpu::regions`={} | DRED={}\n",
            self.erro_0x887a0005, self.erro_regions, self.dred_capturado
        ));
        if !self.log_alerts.is_empty() {
            out.push_str("- **Últimos alertas sanitizados:**\n");
            for a in self.log_alerts.iter().rev().take(6) {
                out.push_str(&format!("  - `{a}`\n"));
            }
        }
        out
    }
}

pub fn parse_sample_line(line: &str) -> Option<Sample> {
    if line.is_empty() {
        return None;
    }
    let v = json::parse(line).ok()?;
    Some(Sample {
        uptime_ms: v.get("uptime_ms").and_then(Value::as_u64).unwrap_or(0),
        fps: v.get("fps").and_then(Value::as_f64).unwrap_or(0.0),
        fg_fps: v.get("fg_fps").and_then(Value::as_f64),
        frame_ms: v.get("frame_ms").and_then(Value::as_f64).unwrap_or(0.0),
        p1_low_ms: v.get("p1_low_ms").and_then(Value::as_f64),
        p01_low_ms: v.get("p01_low_ms").and_then(Value::as_f64),
        longest_ms: v.get("longest_ms").and_then(Value::as_f64),
        prep_ms: v.get("prep_ms").and_then(Value::as_f64).unwrap_or(0.0),
        gpu_ms: v.get("gpu_ms").and_then(Value::as_f64).unwrap_or(0.0),
        gpu_busy_pct: v.get("gpu_busy_pct").and_then(Value::as_f64).unwrap_or(0.0),
        copy_mb: v.get("copy_mb").and_then(Value::as_f64).unwrap_or(0.0),
        draws: v.get("draws").and_then(Value::as_u64).unwrap_or(0),
        ram_gb: v.get("ram_gb").and_then(Value::as_f64).unwrap_or(0.0),
        vram_used_gb: v.get("vram_used_gb").and_then(Value::as_f64),
        vram_budget_gb: v.get("vram_budget_gb").and_then(Value::as_f64),
        shared_vram_gb: v.get("shared_vram_gb").and_then(Value::as_f64),
        pipelines_ready: v.get("pipelines_ready").and_then(Value::as_u64).unwrap_or(0),
        pipelines_compiling: v.get("pipelines_compiling").and_then(Value::as_u64).unwrap_or(0),
        pipelines_queued: v.get("pipelines_queued").and_then(Value::as_u64).unwrap_or(0),
    })
}

pub(crate) fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.next() == Some('[') {
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn sanitize_user_path(s: &str) -> String {
    if let Some(idx) = s.to_ascii_lowercase().find("\\users\\")
        && idx >= 2
    {
        let start = idx - 2;
        let rest = &s[idx + 7..];
        let user_len = rest.find(['\\', '/']).unwrap_or(rest.len());
        let mut out = String::with_capacity(s.len());
        out.push_str(&s[..start]);
        out.push_str("C:\\Users\\<user>");
        out.push_str(&rest[user_len..]);
        return out;
    }
    s.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumo_usa_ultima_amostra_e_media_da_janela() {
        let mut tel = LiveTelemetry::default();
        assert!(tel.resumo_ao_vivo(0, 0).is_none());
        tel.samples.push_back(Sample { fps: 50.0, ..Default::default() });
        tel.samples.push_back(Sample {
            fps: 30.0, frame_ms: 33.3, p1_low_ms: Some(50.0), gpu_busy_pct: 92.5,
            vram_used_gb: Some(6.0), vram_budget_gb: Some(7.0), ram_gb: 4.0,
            ..Default::default()
        });
        let r = tel.resumo_ao_vivo(16 * 1024, 8 * 1024).unwrap();
        assert_eq!((r.fps_atual, r.fps_medio, r.fps_1_low), (30.0, 40.0, Some(20.0)));
        assert_eq!((r.frame_ms_atual, r.gpu_busy_pct), (33.3, 92.5));
        assert_eq!((r.ram_usada_gb, r.ram_pct), (4.0, 0.25));
        assert_eq!((r.vram_usada_gb, r.vram_total_gb, r.vram_pct), (Some(6.0), Some(8.0), Some(0.75)));
    }

    #[test]
    fn resumo_trata_totais_ausentes_e_limita_barras() {
        let mut tel = LiveTelemetry::default();
        tel.samples.push_back(Sample {
            fps: f64::NAN, p1_low_ms: Some(0.0), vram_used_gb: Some(5.0),
            vram_budget_gb: Some(4.0), ram_gb: 3.0, ..Default::default()
        });
        let r = tel.resumo_ao_vivo(1024, 0).unwrap();
        assert_eq!((r.fps_medio, r.fps_1_low, r.ram_pct), (0.0, None, 1.0));
        assert_eq!((r.vram_total_gb, r.vram_pct), (Some(4.0), Some(1.0)));
        tel.samples.push_back(Sample::default());
        let r = tel.resumo_ao_vivo(0, 0).unwrap();
        assert_eq!((r.vram_usada_gb, r.vram_total_gb, r.vram_pct, r.ram_pct), (None, None, None, 0.0));
    }

    #[test]
    fn serie_seleciona_os_ultimos_pontos_validos_em_ordem() {
        let mut tel = LiveTelemetry::default();
        for fps in [72.0, 0.0, 30.0, f64::NAN, -5.0, 45.0, 50_000.0, f64::INFINITY] {
            tel.samples.push_back(Sample { fps, ..Default::default() });
        }
        assert!(tel.serie_fps(0).is_empty());
        assert_eq!(tel.serie_fps(2), [30.0, 45.0]);
        assert_eq!(tel.serie_fps(usize::MAX), [72.0, 30.0, 45.0]);
        assert_eq!(tel.resumo_ao_vivo(0, 0).unwrap().fps_medio, 49.0);
    }

    #[test]
    fn parses_telemetry_and_classifies_bottleneck() {
        let mut tel = LiveTelemetry::default();
        let line = r#"{"ts_ms":10,"uptime_ms":500,"fps":28.5,"fg_fps":null,"frame_ms":35.1,"p1_low_ms":45.0,"p01_low_ms":55.0,"longest_ms":60.0,"prep_ms":5.2,"gpu_ms":18.4,"gpu_busy_pct":96.0,"copy_ms":0.0,"copy_mb":0.3,"back_ms":0.0,"back_mb":0.0,"draws":5500,"dropped":0,"ram_gb":14.2,"vram_used_gb":9.5,"vram_target_gb":11.0,"vram_budget_gb":12.0,"shared_vram_gb":0.1,"pipelines_ready":80000,"pipelines_compiling":0,"pipelines_queued":0,"vram_pools":{"streamed":3200.0}}"#;
        let sample = parse_sample_line(line).unwrap();
        assert!((sample.fps - 28.5).abs() < 0.01);
        assert_eq!(sample.draws, 5500);
        tel.samples.push_back(sample);
        assert!(tel.classificar_gargalo().contains("GPU"));
        let md = tel.resumo_multi_ia();
        assert!(md.contains("FPS `28.5`"));
    }
}
