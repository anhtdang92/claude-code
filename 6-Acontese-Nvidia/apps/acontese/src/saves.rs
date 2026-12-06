//! Migrador 1-clique de saves (com backup automático) de instalações antigas
//! (`AconteseNvidia v1.0 / acontecese\dados`, `VIctory / Darner`) para o caminho
//! oficial do LARP (`<data_dir>\7952987A\storage`).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const TITLE_ID: &str = "7952987A";

#[derive(Clone, Debug)]
pub struct FonteSaves {
    pub origem: PathBuf,
    pub arquivos: usize,
    pub tamanho_bytes: u64,
}

/// Procura pastas de saves legados conhecidas ao lado do launcher ou da pasta do jogo.
pub fn detectar_saves_legados(data_atual: &Path, game_dir: &str) -> Vec<FonteSaves> {
    let exe_dir = crate::config::exe_dir();
    let destino_can = std::fs::canonicalize(data_atual.join(TITLE_ID)).ok();
    let mut candidatos = vec![
        exe_dir.join("acontese").join("dados").join(TITLE_ID),
        exe_dir.join("acontese").join("dados"),
        exe_dir.join("dados").join(TITLE_ID),
        exe_dir.join("saves"),
        exe_dir.join("data").join(TITLE_ID),
    ];
    if !game_dir.trim().is_empty() {
        let g = Path::new(game_dir);
        candidatos.push(g.join("acontese").join("dados").join(TITLE_ID));
        candidatos.push(g.join("data").join(TITLE_ID));
    }

    let mut encontrados = Vec::new();
    for cand in candidatos {
        if !cand.is_dir() {
            continue;
        }
        if let (Some(dc), Ok(cc)) = (&destino_can, std::fs::canonicalize(&cand))
            && *dc == cc
        {
            continue;
        }
        let (arquivos, tamanho_bytes) = contar_arquivos(&cand);
        if arquivos > 0 && !encontrados.iter().any(|f: &FonteSaves| f.origem == cand) {
            encontrados.push(FonteSaves {
                origem: cand,
                arquivos,
                tamanho_bytes,
            });
        }
    }
    encontrados
}

pub fn migrar_para_larp(origem: &Path, data_atual: &Path) -> Result<String, String> {
    if !origem.is_dir() {
        return Err(format!("pasta de saves não encontrada: {}", origem.display()));
    }
    let destino = data_atual.join(TITLE_ID);
    if destino.exists() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let backup = data_atual.join(format!("{TITLE_ID}_backup_{ts}"));
        copiar_recursivo(&destino, &backup)?;
    }
    let copiados = copiar_recursivo(origem, &destino)?;
    Ok(format!("{copiados} arquivo(s) migrado(s) com backup automático para {}", destino.display()))
}

fn contar_arquivos(dir: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else { return (0, 0) };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let (c, b) = contar_arquivos(&p);
            count += c;
            bytes += b;
        } else if let Ok(m) = entry.metadata() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            // Ignora settings.ini isolado sem saves reais
            if name != "settings.ini" {
                count += 1;
                bytes += m.len();
            }
        }
    }
    (count, bytes)
}

fn copiar_recursivo(src: &Path, dst: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("não deu para criar {}: {e}", dst.display()))?;
    let mut count = 0usize;
    let entries = std::fs::read_dir(src).map_err(|e| format!("não deu para ler {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let out = dst.join(entry.file_name());
        if p.is_dir() {
            count += copiar_recursivo(&p, &out)?;
        } else {
            std::fs::copy(&p, &out)
                .map_err(|e| format!("erro copiando {} para {}: {e}", p.display(), out.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_saves_with_automatic_backup() {
        let root = std::env::temp_dir().join(format!("acontese-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let src = root.join("old_v10").join(TITLE_ID).join("storage");
        let data = root.join("new_data");
        let existing_dst = data.join(TITLE_ID).join("storage");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&existing_dst).unwrap();
        std::fs::write(src.join("save01.dat"), b"NEW_SAVE").unwrap();
        std::fs::write(existing_dst.join("save01.dat"), b"OLD_SAVE").unwrap();

        let msg = migrar_para_larp(&root.join("old_v10").join(TITLE_ID), &data).unwrap();
        assert!(msg.contains("1 arquivo(s)"));
        assert_eq!(std::fs::read(existing_dst.join("save01.dat")).unwrap(), b"NEW_SAVE");
        let has_backup = std::fs::read_dir(&data)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("7952987A_backup_"));
        assert!(has_backup);
        let _ = std::fs::remove_dir_all(&root);
    }
}
