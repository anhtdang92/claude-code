//! Gerenciador de mods na pasta `mods\` (`.dll`, `.asi` e desativados `.disabled`).

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModItem {
    pub nome: String,
    pub ativo: bool,
    pub path: PathBuf,
}

pub fn pasta_mods(engine_dir: &Path) -> PathBuf {
    let local = crate::config::exe_dir().join("mods");
    if local.is_dir() {
        return local;
    }
    engine_dir.join("mods")
}

pub fn listar(engine_dir: &Path) -> Vec<ModItem> {
    let dir = pasta_mods(engine_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file = entry.file_name().to_string_lossy().into_owned();
        let lower = file.to_ascii_lowercase();
        if lower.ends_with(".dll") || lower.ends_with(".asi") {
            items.push(ModItem { nome: file, ativo: true, path });
        } else if lower.ends_with(".dll.disabled") || lower.ends_with(".asi.disabled") {
            let clean = file.trim_end_matches(".disabled").to_owned();
            items.push(ModItem { nome: clean, ativo: false, path });
        }
    }
    items.sort_by(|a, b| a.nome.cmp(&b.nome));
    items
}

pub fn alternar(item: &ModItem) -> Result<(), String> {
    let name = item
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or("nome de arquivo inválido")?;
    let next_name = if item.ativo {
        format!("{name}.disabled")
    } else if let Some(stripped) = name.strip_suffix(".disabled") {
        stripped.to_owned()
    } else {
        return Ok(());
    };
    let dst = item.path.with_file_name(next_name);
    std::fs::rename(&item.path, &dst).map_err(|e| format!("não deu para renomear {}: {e}", item.nome))
}
