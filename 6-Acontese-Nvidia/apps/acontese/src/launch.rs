//! Orquestração da execução do `larp.exe`: valida pasta do jogo + motor +
//! assinatura de DLLs, sincroniza `options.ini` / `settings.ini` / `menu_style.ini`
//! / `controls.ini`, aplica variáveis `LARP_*` que não travam o menu F10 e
//! redireciona `logs\play.log`.

use std::fs::File;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::config::Launcher;
use crate::{larp_cfg, nvidia, setup};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Variáveis que travam opções no menu F10 ou bloqueiam edição in-game quando
/// definidas pelo ambiente: o launcher as grava nos arquivos do LARP e NÃO as
/// envia por `LARP_*`.
#[cfg(test)]
pub const VARS_QUE_TRAVAM_F10: &[&str] = &[
    "LARP_LANGUAGE",
    "LARP_RESOLUTION",
    "LARP_FRAME_RATE",
    "LARP_UPSCALER",
    "LARP_UPSCALER_SCALE",
    "LARP_SHARPENING",
    "LARP_HUD_PLACEMENT",
    "LARP_HUD_SCALE",
    "LARP_EXPOSURE",
    "LARP_FRAME_GENERATION",
    "LARP_FRAME_GENERATOR",
    "LARP_REFLEX",
    "LARP_TEXTURE_DETAIL",
    "LARP_CVV",
    "LARP_FIRST_PERSON",
    "LARP_DISPLAY_MODE",
    "LARP_STRETCH",
    "LARP_PROMPTS",
    "LARP_DS_TRIGGERS",
    "LARP_MFG_UNLOCKER",
    "LARP_PERF_OVERLAY",
    "LARP_NO_ADVISOR",
    "LARP_MOUSE_SENS",
    "LARP_MOUSE_INVERT_Y",
    "LARP_WHEEL_SCROLL_INVERT",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_KEYBOARD_DRIVING",
];

pub fn game_running() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };

    // SAFETY: snapshot Win32 fechado antes do retorno.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return false;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if name.eq_ignore_ascii_case("larp.exe") || name.eq_ignore_ascii_case("victory.exe") {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

pub fn env_vars_para_execucao(
    cfg: &Launcher,
    engine_dir: &Path,
    cache_dir: &Path,
    data_dir: &Path,
    logs_dir: &Path,
) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    let mut push = |k: &str, v: String| vars.push((k.to_owned(), v));

    push("LARP_GAME_DIR", cfg.game_dir.clone());
    push("LARP_CACHE_DIR", cache_dir.to_string_lossy().into_owned());
    push("LARP_DATA_DIR", data_dir.to_string_lossy().into_owned());

    push("LARP_FG_BACKEND", cfg.fg_backend.clone());
    push("LARP_FG_HUDLESS", if cfg.fg_hudless { "1" } else { "0" }.to_owned());
    push("LARP_NO_MODS", if cfg.no_mods { "1" } else { "0" }.to_owned());
    push("LARP_INDIANO", if cfg.indiano_mod { "1" } else { "0" }.to_owned());
    push("LARP_TRAINER", if cfg.trainer { "1" } else { "0" }.to_owned());
    push("LARP_SKIP_INTRO", if cfg.skip_intro { "1" } else { "0" }.to_owned());
    push("LARP_SKIP_BINK", cfg.skip_bink.clone());
    push("LARP_PRELOAD_THREADS", cfg.preload_threads.clone());

    // LARP_CONTROLS só é enviado se explicitamente fixado (mnk ou pad).
    if matches!(cfg.controls.as_str(), "mnk" | "pad") {
        push("LARP_CONTROLS", cfg.controls.clone());
    }
    if cfg.mouse_camera == "direct" {
        push("LARP_MOUSE_CAMERA", "direct".to_owned());
    }
    if !cfg.map_mouse {
        push("LARP_MAP_MOUSE", "0".to_owned());
    }
    if cfg.ds_trigger_rumble {
        push("LARP_DS_TRIGGER_RUMBLE", "1".to_owned());
    }
    if cfg.ds_lightbar != "default" && !cfg.ds_lightbar.trim().is_empty() {
        push("LARP_DS_LIGHTBAR", cfg.ds_lightbar.trim().to_owned());
    }

    if cfg.hdr {
        push("LARP_HDR", "1".to_owned());
        push("LARP_HDR_PAPER_WHITE", cfg.hdr_paper_white.to_string());
        if cfg.hdr_max_nits >= 200 {
            push("LARP_HDR_MAX_NITS", cfg.hdr_max_nits.to_string());
        }
    }

    let dlss_dir = engine_dir.join("dlss");
    if dlss_dir.is_dir() && nvidia::check_dlss_any(&dlss_dir).is_ok() {
        push("LARP_DLSS_PATH", dlss_dir.to_string_lossy().into_owned());
        if nvidia::check(&dlss_dir).is_ok() && cfg.fg_backend == "streamline" {
            push("LARP_STREAMLINE_DIR", dlss_dir.to_string_lossy().into_owned());
        }
    }
    let fsr_dir = engine_dir.join("fsr");
    if fsr_dir.is_dir() {
        push("LARP_FSR_PATH", fsr_dir.to_string_lossy().into_owned());
    }
    if !cfg.neural_plugin_path.trim().is_empty() {
        push("LARP_DITTOSR_PATH", cfg.neural_plugin_path.trim().to_owned());
    } else if engine_dir.join("dittosr").is_dir() {
        push("LARP_DITTOSR_PATH", engine_dir.join("dittosr").to_string_lossy().into_owned());
    }

    if cfg.pipeline_wait_ms > 0 {
        push("LARP_PIPELINE_WAIT_MS", cfg.pipeline_wait_ms.to_string());
    }
    if cfg.sim_vram_mb > 0 {
        push("LARP_SIM_VRAM_MB", cfg.sim_vram_mb.to_string());
    }
    if !cfg.leave_out.trim().is_empty() {
        push("LARP_LEAVE_OUT", cfg.leave_out.trim().to_owned());
    }
    if cfg.disable_watchdog {
        push("LARP_TITLE_WATCHDOG", "0".to_owned());
    }
    if cfg.dred_enabled {
        push("LARP_D3D12_DRED", "1".to_owned());
    }
    if cfg.telemetry_enabled {
        let jsonl = logs_dir.join("telemetry.jsonl");
        push("LARP_TELEMETRY_JSONL", jsonl.to_string_lossy().into_owned());
        push("LARP_TELEMETRY_INTERVAL_MS", "500".to_owned());
    }

    vars
}

pub fn play(cfg: &Launcher) -> Result<String, String> {
    let pasta_status = setup::validar_pasta_jogo(&cfg.game_dir);
    if !pasta_status.ok() {
        return Err(pasta_status.mensagem());
    }
    let game_exe = Path::new(&cfg.game_dir).join("game_scarlett_master.exe");
    let engine = cfg.engine_path();
    if !engine.is_file() {
        return Err(format!(
            "Não achei o motor LARP em {}. Baixe ou aponte o engine\\larp.exe nas configurações.",
            engine.display()
        ));
    }
    let engine_dir = cfg.engine_dir();

    // Política #2: nenhuma DLL de proxy não validada ao lado do motor.
    for proxy in [
        "winmm.dll",
        "version.dll",
        "dxgi.dll",
        "d3d12.dll",
        "xinput1_4.dll",
        "dinput8.dll",
        "winhttp.dll",
    ] {
        if engine_dir.join(proxy).exists() {
            return Err(format!(
                "Arquivo de proxy não permitido ao lado do motor: {}",
                engine_dir.join(proxy).display()
            ));
        }
    }

    let d3d12_dir = engine_dir.join("D3D12");
    if d3d12_dir.exists() {
        nvidia::check_d3d12(&d3d12_dir).map_err(|e| format!("Pasta D3D12 inválida: {e}"))?;
    }

    if cfg.mfg_unlocker && !cfg.mfg_sha256.trim().is_empty() {
        let mfg_dll = engine_dir.join("mfg").join("winmm.dll");
        if mfg_dll.is_file() {
            let actual = nvidia::sha256_file(&mfg_dll)?;
            let expected = cfg.mfg_sha256.trim().to_ascii_lowercase();
            if actual != expected {
                return Err(format!(
                    "SHA-256 de mfg\\winmm.dll não confere ({actual} != {expected})"
                ));
            }
        }
    }

    larp_cfg::sincronizar_para_larp(cfg)?;

    let cache_dir = cfg.cache_path();
    let data_dir = cfg.data_path();
    let logs_dir = cfg.logs_path();
    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("erro criando cache: {e}"))?;
    std::fs::create_dir_all(&data_dir).map_err(|e| format!("erro criando data: {e}"))?;
    std::fs::create_dir_all(&logs_dir).map_err(|e| format!("erro criando logs: {e}"))?;

    if cfg.telemetry_enabled {
        let _ = std::fs::remove_file(logs_dir.join("telemetry.jsonl"));
    }

    let log_path = logs_dir.join("play.log");
    let log_file = File::create(&log_path)
        .map_err(|e| format!("não deu para abrir {}: {e}", log_path.display()))?;
    let err_file = log_file
        .try_clone()
        .map_err(|e| format!("erro clonando handle do log: {e}"))?;

    let mut cmd = Command::new(&engine);
    cmd.current_dir(crate::config::exe_dir())
        .arg("run")
        .arg(&game_exe)
        .arg("--execute")
        .arg("--");
    if cfg.skip_intro {
        cmd.arg("-skipToIIS");
    }

    // Ambiente limpo para LARP_*: nenhuma variável herdada trava o menu F10.
    for (k, _) in std::env::vars_os() {
        let ks = k.to_string_lossy();
        if ks.starts_with("LARP_") {
            cmd.env_remove(&k);
        }
    }

    for (k, v) in env_vars_para_execucao(cfg, &engine_dir, &cache_dir, &data_dir, &logs_dir) {
        cmd.env(k, v);
    }

    cmd.stdout(Stdio::from(log_file))
        .stderr(Stdio::from(err_file))
        .creation_flags(CREATE_NO_WINDOW);

    cmd.spawn()
        .map_err(|e| format!("não deu para iniciar {}: {e}", engine.display()))?;

    Ok(format!("Jogo iniciado via LARP ({}). Log em {}", cfg.console, log_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nenhuma_variavel_que_trava_f10_e_emitida() {
        let mut cfg = Launcher::default();
        cfg.game_dir = r"G:\Games\Test".to_owned();
        cfg.console = "series-s".to_owned();
        cfg.resolution = "2560x1440".to_owned();
        cfg.frame_generation = "2x".to_owned();
        cfg.prompts = "playstation".to_owned();
        cfg.display_mode = "borderless".to_owned();
        cfg.stretch = true;
        cfg.ds_triggers = true;
        cfg.mfg_unlocker = true;
        cfg.perf_overlay = true;
        cfg.advisor = false;
        cfg.mouse_sens = 1.5;
        cfg.mouse_invert_y = true;
        cfg.wheel_invert = true;
        cfg.keyboard_driving = true;
        cfg.vehicle_auto_center = "auto".to_owned();
        cfg.hdr = true;
        cfg.hdr_max_nits = 1000;
        cfg.disable_watchdog = true;

        let p = Path::new("G:\\Test");
        let vars = env_vars_para_execucao(&cfg, p, p, p, p);
        for (k, _) in &vars {
            assert!(
                !VARS_QUE_TRAVAM_F10.contains(&k.as_str()),
                "variável {k} travaria o menu F10 in-game!"
            );
        }
        assert!(vars.iter().all(|(k, _)| k != "LARP_CONTROLS"));
        assert!(vars.iter().any(|(k, v)| k == "LARP_HDR" && v == "1"));
        assert!(vars.iter().any(|(k, v)| k == "LARP_TITLE_WATCHDOG" && v == "0"));
    }
}
