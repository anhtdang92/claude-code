//! AconteseNvidia v1.1 — Launcher portátil em Rust nativo (Win32 + Direct2D)
//! para o motor LARP.
//!
//! Uso:
//! - Sem argumentos: abre a interface gráfica (ou o Assistente de Primeiros Passos).
//! - `--play`: inicia o jogo diretamente com as configurações salvas.
//! - `--gerar-chave <pasta>` / `--assinar <zip> <priv.bin>` / `--conferir <zip>`:
//!   ferramentas de assinatura ECDSA P-256 para Releases do GitHub.

#![windows_subsystem = "windows"]

mod atualizar;
mod changelog;
mod config;
mod dialog;
mod hardware;
mod icone;
mod json;
mod larp_cfg;
mod launch;
mod mods;
mod net;
mod nvidia;
mod profiles;
mod saves;
mod setup;
mod telemetry;
mod ui;

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cfg = config::Launcher::load();

    if args.iter().any(|a| a == "--play") {
        if let Err(e) = launch::play(&cfg) {
            message_box(&e);
            std::process::exit(1);
        }
        return;
    }

    if let Some(i) = args.iter().position(|a| a == "--gerar-chave") {
        let Some(pasta) = args.get(i + 1) else { return };
        match atualizar::gerar_chave(Path::new(pasta)) {
            Ok((privada, publica)) => message_box(&format!(
                "Chaves ECDSA P-256 criadas.\n\nPRIVADA (nunca publicar):\n{}\n\nPÚBLICA:\n{}",
                privada.display(),
                publica.display()
            )),
            Err(e) => {
                message_box(&e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(i) = args.iter().position(|a| a == "--assinar") {
        let (Some(zip), Some(chave)) = (args.get(i + 1), args.get(i + 2)) else {
            std::process::exit(2);
        };
        match atualizar::assinar_pacote(Path::new(zip), Path::new(chave)) {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                let _ = std::fs::write(format!("{zip}.sig.erro.txt"), e);
                std::process::exit(1);
            }
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--conferir") {
        let Some(zip) = args.get(i + 1) else {
            std::process::exit(2);
        };
        match atualizar::conferir_pacote(Path::new(zip)) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                let _ = std::fs::write(format!("{zip}.sig.erro.txt"), e);
                std::process::exit(1);
            }
        }
    }

    atualizar::limpar_restos(&cfg.engine_path());
    if !config::file().exists() {
        let _ = cfg.save();
    }
    let atualizado = args
        .iter()
        .position(|a| a == "--atualizado")
        .and_then(|i| args.get(i + 1))
        .cloned();
    ui::run(cfg, atualizado);
}

pub(crate) fn message_box(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("AconteseNvidia"));
    // SAFETY: textos NUL-terminated válidos durante a chamada.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING) };
}
