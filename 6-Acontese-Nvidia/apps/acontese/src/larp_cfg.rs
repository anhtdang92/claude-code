//! Leitura e gravação lossless (preservando comentários e chaves extras) dos
//! arquivos nativos do LARP:
//! - `<raiz>\options.ini` (`frame_rate`, `stream_budget`)
//! - `<data_dir>\7952987A\settings.ini` (`[picture]` e `[untested]`)
//! - `<data_dir>\7952987A\menu_style.ini` (`console`, `display_mode`, `stretch`, `prompts`, `style`, etc.)
//! - `<raiz>\controls.ini` (atalhos de teclado e mouse)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::Launcher;
use crate::ui::opcoes;

const TITLE_ID: &str = "7952987A";

pub fn options_ini_path() -> PathBuf {
    crate::config::exe_dir().join("options.ini")
}

pub fn settings_ini_path(cfg: &Launcher) -> PathBuf {
    cfg.data_path().join(TITLE_ID).join("settings.ini")
}

pub fn menu_style_ini_path(cfg: &Launcher) -> PathBuf {
    cfg.data_path().join(TITLE_ID).join("menu_style.ini")
}

pub fn controls_ini_path(cfg: &Launcher) -> PathBuf {
    let next_to_launcher = crate::config::exe_dir().join("controls.ini");
    if next_to_launcher.is_file() {
        return next_to_launcher;
    }
    let in_engine = cfg.engine_dir().join("controls.ini");
    if in_engine.is_file() {
        return in_engine;
    }
    next_to_launcher
}

/// Atualiza `options.ini`, `data\7952987A\settings.ini`, `data\7952987A\menu_style.ini`
/// e `controls.ini`, preservando comentários e opções extras sem travar o menu F10.
pub fn sincronizar_para_larp(cfg: &Launcher) -> Result<(), String> {
    sincronizar_em(
        cfg,
        &options_ini_path(),
        &settings_ini_path(cfg),
        &menu_style_ini_path(cfg),
        &controls_ini_path(cfg),
    )
}

fn sincronizar_em(
    cfg: &Launcher,
    options_path: &Path,
    settings_path: &Path,
    menu_path: &Path,
    ctrl_path: &Path,
) -> Result<(), String> {
    let opt_pairs = [
        ("frame_rate", if cfg.frame_rate == "default" { "60" } else { cfg.frame_rate.as_str() }),
        ("stream_budget", cfg.stream_budget.as_str()),
    ];
    upsert_ini_file(options_path, &opt_pairs, None, "; Configuracao base do motor LARP\r\n")?;

    let exp_str = format_exposure(cfg.exposure);
    let cvv_str = if cfg.nvapi_cvv { "on" } else { "off" };
    let fp_str = if cfg.first_person { "on" } else { "off" };
    let picture_pairs = [
        ("language", cfg.language.as_str()),
        ("resolution", cfg.resolution.as_str()),
        ("frame_rate", cfg.frame_rate.as_str()),
        ("sync_interval", cfg.sync_interval.as_str()),
        ("upscaler", cfg.upscaler.as_str()),
        ("scaling_mode", cfg.scaling_mode.as_str()),
        ("upscaler_mode", cfg.upscaler_mode.as_str()),
        ("upscaler_sharpening", cfg.upscaler_sharpening.as_str()),
        ("taa", cfg.taa.as_str()),
        ("texture_detail", cfg.texture_detail.as_str()),
        ("frame_generation", cfg.frame_generation.as_str()),
        ("frame_generator", cfg.frame_generator.as_str()),
        ("reflex", cfg.reflex.as_str()),
        ("motion_blur", cfg.motion_blur.as_str()),
        ("motion_blur_limit", cfg.motion_blur_limit.as_str()),
        ("motion_blur_scale", cfg.motion_blur_scale.as_str()),
        ("gamma", cfg.gamma.as_str()),
        ("exposure", exp_str.as_str()),
        ("hud_placement", cfg.hud_placement.as_str()),
        ("hud_scale", cfg.hud_scale.as_str()),
        ("nvapi_cvv", cvv_str),
        ("first_person", fp_str),
    ];

    if let Some(parent) = settings_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("não deu para criar {}: {e}", parent.display()))?;
    }
    let existing_settings = std::fs::read_to_string(settings_path).unwrap_or_default();
    let existing_map = parse_ini(&existing_settings);
    let mut updated_settings = upsert_ini_content(
        &existing_settings,
        &picture_pairs,
        Some("[picture]"),
        "; Configuracoes sincronizadas pelo AconteseNvidia v1.1\r\n",
    );

    let mut extra_updates: Vec<(String, String)> = Vec::new();
    for opt in opcoes::GAME_OPTS {
        if let Some(val) = cfg.game_extras.get(opt.key) {
            if !val.trim().is_empty() {
                extra_updates.push((opt.key.to_owned(), val.clone()));
            }
        } else if existing_map.get(opt.key).is_some_and(|v| v != "default") {
            extra_updates.push((opt.key.to_owned(), "default".to_owned()));
        }
    }
    if !extra_updates.is_empty() {
        let refs: Vec<(&str, &str)> = extra_updates.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        updated_settings = upsert_ini_content(
            &updated_settings,
            &refs,
            Some("[untested]"),
            "; Configuracoes sincronizadas pelo AconteseNvidia v1.1\r\n",
        );
    }
    std::fs::write(settings_path, updated_settings)
        .map_err(|e| format!("não deu para gravar {}: {e}", settings_path.display()))?;

    sincronizar_menu_style(cfg, menu_path)?;

    if !ctrl_path.is_file() {
        garantir_controls_ini_em(ctrl_path)?;
    }
    let sens = format_clean_f32(cfg.mouse_sens);
    let inv = if cfg.mouse_invert_y { "1" } else { "0" };
    let wheel = if cfg.wheel_invert { "1" } else { "0" };
    let kbd = if cfg.keyboard_driving { "1" } else { "0" };
    upsert_ini_file(
        ctrl_path,
        &[
            ("sensitivity", sens.as_str()),
            ("invert_y", inv),
            ("wheel_invert", wheel),
            ("vehicle_auto_center", cfg.vehicle_auto_center.as_str()),
            ("keyboard_driving", kbd),
        ],
        None,
        "; Controles Teclado e Mouse (LARP)\r\n",
    )?;

    Ok(())
}

fn sincronizar_menu_style(cfg: &Launcher, menu_path: &Path) -> Result<(), String> {
    if let Some(parent) = menu_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("não deu para criar {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(menu_path).unwrap_or_default();
    let mut vals: BTreeMap<String, String> = parse_ini(&existing);

    vals.insert(
        "console".to_owned(),
        if cfg.console == "series-s" { "series-s" } else { "series-x" }.to_owned(),
    );
    if cfg.display_mode != "windowed" {
        vals.insert("display_mode".to_owned(), "borderless".to_owned());
    } else {
        vals.remove("display_mode");
    }
    if cfg.stretch {
        vals.insert("stretch".to_owned(), "1".to_owned());
    } else {
        vals.remove("stretch");
    }
    if cfg.stream_budget != "default" && cfg.stream_budget.trim().parse::<u64>().is_ok_and(|n| n > 0) {
        vals.insert("stream_budget".to_owned(), cfg.stream_budget.trim().to_owned());
    } else {
        vals.remove("stream_budget");
    }
    if cfg.card_budget != "default" && cfg.card_budget.trim().parse::<u64>().is_ok_and(|n| n > 0) {
        vals.insert("card_budget".to_owned(), cfg.card_budget.trim().to_owned());
    } else {
        vals.remove("card_budget");
    }
    if matches!(cfg.prompts.as_str(), "xbox" | "playstation" | "keys") {
        vals.insert("prompts".to_owned(), cfg.prompts.clone());
    } else {
        vals.remove("prompts");
    }
    if cfg.ds_triggers {
        vals.insert("ds_triggers".to_owned(), "1".to_owned());
    } else {
        vals.remove("ds_triggers");
    }
    if cfg.mfg_unlocker {
        vals.insert("mfg_unlocker".to_owned(), "1".to_owned());
    } else {
        vals.remove("mfg_unlocker");
    }
    if cfg.perf_overlay {
        vals.insert("perf_overlay".to_owned(), "1".to_owned());
    } else {
        vals.remove("perf_overlay");
    }
    if !cfg.advisor {
        vals.insert("advisor".to_owned(), "0".to_owned());
    } else {
        vals.remove("advisor");
    }
    vals.insert(
        "style".to_owned(),
        if cfg.menu_style == "classic" { "classic" } else { "new" }.to_owned(),
    );
    if cfg.menu_see != "20" && !cfg.menu_see.trim().is_empty() {
        vals.insert("see".to_owned(), cfg.menu_see.trim().to_owned());
    } else {
        vals.remove("see");
    }
    if cfg.menu_text != "small" && !cfg.menu_text.trim().is_empty() {
        vals.insert("text".to_owned(), cfg.menu_text.trim().to_owned());
    } else {
        vals.remove("text");
    }

    let text: String = vals.iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
    std::fs::write(menu_path, text)
        .map_err(|e| format!("não deu para gravar {}: {e}", menu_path.display()))
}

/// Puxa alterações feitas pelo usuário no menu `F10` (`settings.ini`, `menu_style.ini`,
/// `controls.ini`) para `Launcher`.
pub fn importar_de_settings(cfg: &mut Launcher) {
    importar_de(
        cfg,
        &settings_ini_path(cfg),
        &menu_style_ini_path(cfg),
        &controls_ini_path(cfg),
    );
}

fn importar_de(cfg: &mut Launcher, settings_path: &Path, menu_path: &Path, ctrl_path: &Path) {
    if let Ok(text) = std::fs::read_to_string(settings_path) {
        let map = parse_ini(&text);
        if let Some(v) = map.get("language") { cfg.language = v.clone(); }
        if let Some(v) = map.get("resolution") { cfg.resolution = v.clone(); }
        if let Some(v) = map.get("frame_rate") { cfg.frame_rate = v.clone(); }
        if let Some(v) = map.get("sync_interval") { cfg.sync_interval = v.clone(); }
        if let Some(v) = map.get("upscaler") { cfg.upscaler = v.clone(); }
        if let Some(v) = map.get("scaling_mode") { cfg.scaling_mode = v.clone(); }
        if let Some(v) = map.get("upscaler_mode") { cfg.upscaler_mode = v.clone(); }
        if let Some(v) = map.get("upscaler_sharpening") { cfg.upscaler_sharpening = v.clone(); }
        if let Some(v) = map.get("taa") { cfg.taa = v.clone(); }
        if let Some(v) = map.get("frame_generation") { cfg.frame_generation = v.clone(); }
        if let Some(v) = map.get("frame_generator") { cfg.frame_generator = v.clone(); }
        if let Some(v) = map.get("reflex") { cfg.reflex = v.clone(); }
        if let Some(v) = map.get("texture_detail") { cfg.texture_detail = v.clone(); }
        if let Some(v) = map.get("motion_blur") { cfg.motion_blur = v.clone(); }
        if let Some(v) = map.get("motion_blur_limit") { cfg.motion_blur_limit = v.clone(); }
        if let Some(v) = map.get("motion_blur_scale") { cfg.motion_blur_scale = v.clone(); }
        if let Some(v) = map.get("gamma") { cfg.gamma = v.clone(); }
        if let Some(v) = map.get("hud_placement") { cfg.hud_placement = v.clone(); }
        if let Some(v) = map.get("hud_scale") { cfg.hud_scale = v.clone(); }
        if let Some(v) = map.get("nvapi_cvv") { cfg.nvapi_cvv = v == "on" || v == "1"; }
        if let Some(v) = map.get("first_person") { cfg.first_person = v == "on" || v == "1"; }
        if let Some(v) = map.get("exposure")
            && let Ok(ev) = v.trim_start_matches('+').parse::<f32>()
        {
            cfg.exposure = ev.clamp(-2.0, 2.0);
        }
        for opt in opcoes::GAME_OPTS {
            if let Some(v) = map.get(opt.key) {
                if v == "default" || v.trim().is_empty() {
                    cfg.game_extras.remove(opt.key);
                } else {
                    cfg.game_extras.insert(opt.key.to_owned(), v.clone());
                }
            }
        }
    }

    if let Ok(text) = std::fs::read_to_string(menu_path) {
        let map = parse_ini(&text);
        if let Some(v) = map.get("console")
            && matches!(v.as_str(), "series-s" | "series-x")
        {
            cfg.console = v.clone();
        }
        cfg.display_mode = if map.get("display_mode").is_some_and(|v| v == "borderless") {
            "borderless".to_owned()
        } else {
            "windowed".to_owned()
        };
        cfg.stretch = map.get("stretch").is_some_and(|v| v == "1");
        cfg.stream_budget = map
            .get("stream_budget")
            .filter(|v| !v.is_empty())
            .cloned()
            .unwrap_or_else(|| "default".to_owned());
        cfg.card_budget = map
            .get("card_budget")
            .filter(|v| !v.is_empty())
            .cloned()
            .unwrap_or_else(|| "default".to_owned());
        cfg.prompts = map
            .get("prompts")
            .filter(|v| matches!(v.as_str(), "xbox" | "playstation" | "keys"))
            .cloned()
            .unwrap_or_else(|| "auto".to_owned());
        cfg.ds_triggers = map.get("ds_triggers").is_some_and(|v| v == "1");
        cfg.mfg_unlocker = map.get("mfg_unlocker").is_some_and(|v| v == "1");
        cfg.perf_overlay = map.get("perf_overlay").is_some_and(|v| v == "1");
        cfg.advisor = !map.get("advisor").is_some_and(|v| v == "0");
        cfg.menu_style = map
            .get("style")
            .filter(|v| matches!(v.as_str(), "new" | "classic"))
            .cloned()
            .unwrap_or_else(|| "classic".to_owned());
        cfg.menu_see = map
            .get("see")
            .filter(|v| !v.is_empty())
            .cloned()
            .unwrap_or_else(|| "20".to_owned());
        cfg.menu_text = map
            .get("text")
            .filter(|v| matches!(v.as_str(), "small" | "medium" | "large" | "xlarge"))
            .cloned()
            .unwrap_or_else(|| "small".to_owned());
    }

    if let Ok(text) = std::fs::read_to_string(ctrl_path) {
        let map = parse_ini(&text);
        if let Some(v) = map.get("sensitivity")
            && let Ok(s) = v.parse::<f32>()
        {
            cfg.mouse_sens = s.clamp(0.1, 10.0);
        }
        if let Some(v) = map.get("invert_y") {
            cfg.mouse_invert_y = v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on");
        }
        if let Some(v) = map.get("wheel_invert") {
            cfg.wheel_invert = v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on");
        }
        if let Some(v) = map.get("keyboard_driving") {
            cfg.keyboard_driving = v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on");
        }
        if let Some(v) = map.get("vehicle_auto_center") {
            cfg.vehicle_auto_center = match v.trim().to_ascii_lowercase().as_str() {
                "auto" => "auto".to_owned(),
                "0" | "false" | "off" => "0".to_owned(),
                _ => "1".to_owned(),
            };
        }
    }
}

pub fn ler_controls_binds(cfg: &Launcher) -> BTreeMap<String, String> {
    let path = controls_ini_path(cfg);
    if let Ok(text) = std::fs::read_to_string(&path) {
        parse_ini(&text)
    } else {
        default_controls_binds()
    }
}

fn garantir_controls_ini_em(path: &Path) -> Result<(), String> {
    if path.is_file() {
        return Ok(());
    }
    let mut init = String::from("; Controles Teclado e Mouse - AconteseNvidia v1.1\r\n");
    for (k, v) in default_controls_binds() {
        init.push_str(&format!("{k} = {v}\r\n"));
    }
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("não deu para criar {}: {e}", p.display()))?;
    }
    std::fs::write(path, init).map_err(|e| format!("não deu para criar {}: {e}", path.display()))
}

pub fn gravar_controls_bind(cfg: &Launcher, key: &str, val: &str) -> Result<(), String> {
    let path = controls_ini_path(cfg);
    garantir_controls_ini_em(&path)?;
    upsert_ini_file(&path, &[(key, val)], None, "; Controles Teclado e Mouse\r\n")
}

pub fn default_controls_binds() -> BTreeMap<String, String> {
    let pairs = [
        ("sensitivity", "1"),
        ("invert_y", "0"),
        ("wheel_invert", "0"),
        ("vehicle_auto_center", "1"),
        ("keyboard_driving", "0"),
        ("move_up", "W"),
        ("move_down", "S"),
        ("move_left", "A"),
        ("move_right", "D"),
        ("sprint", "SHIFT"),
        ("confirm", "ENTER"),
        ("jump", "SPACE"),
        ("reload", "R"),
        ("cancel", "BACKSPACE"),
        ("enter_vehicle", "F"),
        ("interact", "E"),
        ("weapon_wheel", "TAB"),
        ("cover", "Q"),
        ("crouch", "CTRL"),
        ("look_behind", "C"),
        ("view", "V"),
        ("menu", "ESC"),
        ("pause", "P"),
        ("map", "M"),
        ("aim_key", "Z"),
        ("shoot_key", "X"),
        ("dpad_up", "UP"),
        ("dpad_down", "DOWN"),
        ("dpad_left", "LEFT"),
        ("dpad_right", "RIGHT"),
    ];
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}

fn format_exposure(ev: f32) -> String {
    let rounded = (ev * 4.0).round() / 4.0;
    if rounded.abs() < 0.01 {
        "0.0".to_owned()
    } else if rounded > 0.0 {
        format!("+{rounded}")
    } else {
        format!("{rounded}")
    }
}

fn format_clean_f32(v: f32) -> String {
    let s = format!("{v:.2}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn parse_ini(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        let body = trimmed.split([';', '#']).next().unwrap_or("").trim();
        let Some((k, v)) = body.split_once('=') else { continue };
        map.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
    }
    map
}

pub fn upsert_ini_content(existing: &str, updates: &[(&str, &str)], section_header: Option<&str>, header_comment: &str) -> String {
    let mut seen = vec![false; updates.len()];
    let mut out_lines: Vec<String> = Vec::new();
    let eol = if existing.contains("\r\n") || existing.is_empty() { "\r\n" } else { "\n" };

    for line in existing.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() && !trimmed.starts_with(';') && !trimmed.starts_with('#') && !trimmed.starts_with('[')
            && let Some((k, _)) = trimmed.split_once('=')
        {
            let key_lc = k.trim().to_ascii_lowercase();
            if let Some(idx) = updates.iter().position(|(uk, _)| uk.eq_ignore_ascii_case(&key_lc)) {
                seen[idx] = true;
                out_lines.push(format!("{} = {}", updates[idx].0, updates[idx].1));
                continue;
            }
        }
        out_lines.push(line.to_owned());
    }

    if existing.is_empty() {
        let mut s = header_comment.replace("\r\n", eol);
        if let Some(sec) = section_header {
            s.push_str(sec);
            s.push_str(eol);
        }
        for (k, v) in updates {
            s.push_str(&format!("{k} = {v}{eol}"));
        }
        return s;
    }

    let missing: Vec<_> = updates
        .iter()
        .enumerate()
        .filter(|(i, _)| !seen[*i])
        .map(|(_, kv)| *kv)
        .collect();
    if !missing.is_empty() {
        if let Some(sec) = section_header {
            if let Some(sec_pos) = out_lines.iter().position(|l| l.trim().eq_ignore_ascii_case(sec)) {
                let end = out_lines[sec_pos + 1..]
                    .iter()
                    .position(|l| l.trim().starts_with('['))
                    .map_or(out_lines.len(), |n| sec_pos + 1 + n);
                let mut insert_at = end;
                for (offset, (k, v)) in missing.iter().enumerate() {
                    out_lines.insert(insert_at + offset, format!("{k} = {v}"));
                }
                let _ = &mut insert_at;
            } else {
                out_lines.push(sec.to_owned());
                for (k, v) in missing {
                    out_lines.push(format!("{k} = {v}"));
                }
            }
        } else {
            for (k, v) in missing {
                out_lines.push(format!("{k} = {v}"));
            }
        }
    }
    let mut res = out_lines.join(eol);
    res.push_str(eol);
    res
}

fn upsert_ini_file(path: &Path, updates: &[(&str, &str)], section_header: Option<&str>, header_comment: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("não deu para criar {}: {e}", parent.display()))?;
    }
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let updated = upsert_ini_content(&existing, updates, section_header, header_comment);
    std::fs::write(path, updated).map_err(|e| format!("não deu para gravar {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_preserves_comments_and_other_keys() {
        let orig = "; Comentario do LARP\r\n[picture]\r\nresolution = 3840x2160\r\n; Outra linha\r\nshadow_soft_shadows = high\r\n";
        let next = upsert_ini_content(
            orig,
            &[("resolution", "1920x1080"), ("upscaler", "dlss")],
            Some("[picture]"),
            "; hdr\r\n",
        );
        assert!(next.contains("; Comentario do LARP"));
        assert!(next.contains("; Outra linha"));
        assert!(next.contains("shadow_soft_shadows = high"));
        assert!(next.contains("resolution = 1920x1080"));
        assert!(next.contains("upscaler = dlss"));
        assert!(!next.contains("3840x2160"));
    }

    #[test]
    fn sincronizacao_e_reimportacao_completas() {
        let base = std::env::temp_dir().join(format!("acontese-larpcfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let opts = base.join("options.ini");
        let settings = base.join("data").join("7952987A").join("settings.ini");
        let menu = base.join("data").join("7952987A").join("menu_style.ini");
        let ctrls = base.join("controls.ini");

        let mut cfg = Launcher::default();
        cfg.console = "series-s".to_owned();
        cfg.stream_budget = "3000".to_owned();
        cfg.card_budget = "8192".to_owned();
        cfg.display_mode = "windowed".to_owned();
        cfg.stretch = true;
        cfg.prompts = "playstation".to_owned();
        cfg.frame_generation = "2x".to_owned();
        cfg.taa = "0".to_owned();
        cfg.gamma = "18".to_owned();
        cfg.mouse_sens = 1.5;
        cfg.wheel_invert = true;
        cfg.vehicle_auto_center = "auto".to_owned();
        cfg.perf_overlay = true;
        cfg.advisor = false;
        cfg.menu_style = "classic".to_owned();
        cfg.menu_see = "40".to_owned();
        cfg.menu_text = "large".to_owned();
        cfg.game_extras.insert("shadow_soft_shadows".to_owned(), "low".to_owned());

        sincronizar_em(&cfg, &opts, &settings, &menu, &ctrls).unwrap();

        let s_txt = std::fs::read_to_string(&settings).unwrap();
        assert!(s_txt.contains("frame_generation = 2x"));
        assert!(s_txt.contains("taa = 0"));
        assert!(s_txt.contains("gamma = 18"));
        assert!(s_txt.contains("[untested]"));
        assert!(s_txt.contains("shadow_soft_shadows = low"));

        let m_txt = std::fs::read_to_string(&menu).unwrap();
        assert!(m_txt.contains("console = series-s"));
        assert!(!m_txt.contains("display_mode ="));
        assert!(m_txt.contains("stretch = 1"));
        assert!(m_txt.contains("prompts = playstation"));
        assert!(m_txt.contains("perf_overlay = 1"));
        assert!(m_txt.contains("advisor = 0"));
        assert!(m_txt.contains("style = classic"));

        let c_txt = std::fs::read_to_string(&ctrls).unwrap();
        assert!(c_txt.contains("sensitivity = 1.5"));
        assert!(c_txt.contains("wheel_invert = 1"));
        assert!(c_txt.contains("vehicle_auto_center = auto"));

        // Simula alteração pelo F10 dentro do jogo e reimportação.
        let mut cfg2 = Launcher::default();
        importar_de(&mut cfg2, &settings, &menu, &ctrls);
        assert_eq!(cfg2.console, "series-s");
        assert_eq!(cfg2.display_mode, "windowed");
        assert!(cfg2.stretch);
        assert_eq!(cfg2.prompts, "playstation");
        assert_eq!(cfg2.frame_generation, "2x");
        assert_eq!(cfg2.taa, "0");
        assert_eq!(cfg2.gamma, "18");
        assert!((cfg2.mouse_sens - 1.5).abs() < 1e-4);
        assert!(cfg2.wheel_invert);
        assert_eq!(cfg2.vehicle_auto_center, "auto");
        assert!(cfg2.perf_overlay);
        assert!(!cfg2.advisor);
        assert_eq!(cfg2.menu_style, "classic");
        assert_eq!(cfg2.menu_see, "40");
        assert_eq!(cfg2.menu_text, "large");
        assert_eq!(cfg2.game_extras.get("shadow_soft_shadows").map(String::as_str), Some("low"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
