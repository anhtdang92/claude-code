//! Assistente de configuração 1-clique: descoberta e validação da pasta do
//! jogo (`game_scarlett_master.exe` + `data\ttdb\graphics\ttdb_graphics.ttpf`),
//! download/validação de NVIDIA Streamline/DLSS e Microsoft D3D12 Agility SDK,
//! configuração UAC do NVIDIA Shader Heap (`larp.exe nv-profile`), preparo de
//! pipelines (`LARP_PRELOAD=1`) e pacote de suporte (`larp.exe zip-logs`).

use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::config::Launcher;
use crate::{net, nvidia};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const STREAMLINE_URL: &str =
    "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip";
pub const D3D12_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg";
pub const D3D12_FALLBACK_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.614.1/microsoft.direct3d.d3d12.1.614.1.nupkg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PastaJogoStatus {
    NaoInformada,
    FaltaExe(PathBuf),
    FaltaTtdb(PathBuf),
    Valida(PathBuf),
}

impl PastaJogoStatus {
    pub fn ok(&self) -> bool {
        matches!(self, PastaJogoStatus::Valida(_))
    }

    pub fn mensagem(&self) -> String {
        match self {
            PastaJogoStatus::NaoInformada => "Selecione a pasta onde está o game_scarlett_master.exe".to_owned(),
            PastaJogoStatus::FaltaExe(p) => {
                format!("Falta game_scarlett_master.exe em {}", p.display())
            }
            PastaJogoStatus::FaltaTtdb(p) => format!(
                "Falta data\\ttdb\\graphics\\ttdb_graphics.ttpf em {} (sem isso ocorre o erro +0x3e42541)",
                p.display()
            ),
            PastaJogoStatus::Valida(p) => format!("Pasta do jogo validada: {}", p.display()),
        }
    }
}

pub fn validar_pasta_jogo(dir: &str) -> PastaJogoStatus {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return PastaJogoStatus::NaoInformada;
    }
    let root = PathBuf::from(trimmed);
    if !root.join("game_scarlett_master.exe").is_file() {
        return PastaJogoStatus::FaltaExe(root);
    }
    let ttdb = root
        .join("data")
        .join("ttdb")
        .join("graphics")
        .join("ttdb_graphics.ttpf");
    if !ttdb.is_file() {
        return PastaJogoStatus::FaltaTtdb(root);
    }
    PastaJogoStatus::Valida(root)
}

/// Procura automaticamente a pasta do jogo ao lado do launcher ou em locais comuns.
pub fn descobrir_pasta_jogo() -> Option<PathBuf> {
    let exe_dir = crate::config::exe_dir();
    let mut candidatos = vec![exe_dir.clone()];
    if let Some(p) = exe_dir.parent() {
        candidatos.push(p.to_path_buf());
        if let Some(pp) = p.parent() {
            candidatos.push(pp.to_path_buf());
        }
    }
    for letter in b'C'..=b'Z' {
        let drive = format!("{}:\\", letter as char);
        let d = Path::new(&drive);
        if !d.exists() {
            continue;
        }
        for sub in [
            "GTA6",
            "GTA VI",
            "Games\\GTA6",
            "Games\\GTA VI",
            "Jogos\\GTA6",
            "Jogos\\GTA VI",
        ] {
            candidatos.push(d.join(sub));
        }
    }
    for c in candidatos {
        if validar_pasta_jogo(&c.to_string_lossy()).ok() {
            return Some(c);
        }
    }
    None
}

#[derive(Clone, Debug, Default)]
pub struct CacheStatus {
    pub shaders_count: usize,
    pub pipelines_count: usize,
    pub size_mb: u64,
}

pub fn status_cache_shaders(cache_dir: &Path) -> CacheStatus {
    let count_and_bytes = |sub: &str| -> (usize, u64) {
        let dir = cache_dir.join(sub);
        let Ok(entries) = std::fs::read_dir(&dir) else { return (0, 0) };
        let mut count = 0usize;
        let mut bytes = 0u64;
        for e in entries.flatten() {
            if let Ok(m) = e.metadata()
                && m.is_file()
            {
                count += 1;
                bytes += m.len();
            }
        }
        (count, bytes)
    };
    let (sc, sb) = count_and_bytes("shaders");
    let (pc, pb) = count_and_bytes("pipelines");
    CacheStatus {
        shaders_count: sc,
        pipelines_count: pc,
        size_mb: (sb + pb) >> 20,
    }
}

pub fn aplicar_nv_profile_uac(engine: &Path, mb: u32) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    if !engine.is_file() {
        return Err(format!("motor não encontrado em {}", engine.display()));
    }
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = engine.as_os_str().encode_wide().chain(Some(0)).collect();
    let params_str = format!("nv-profile --mb {mb}");
    let params: Vec<u16> = params_str.encode_utf16().chain(Some(0)).collect();
    let dir: Vec<u16> = engine
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();

    // SAFETY: strings NUL-terminated vivem durante ShellExecuteW.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            dir.as_ptr(),
            SW_HIDE,
        )
    } as isize;
    if rc <= 32 {
        return Err("elevação UAC cancelada ou recusada pelo Windows".to_owned());
    }
    // Aguarda brevemente o processo elevado aplicar o perfil no driver.
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if matches!(
            crate::hardware::consultar_nv_profile(engine),
            crate::hardware::ShaderHeapStatus::Configurado(v) if v == mb
        ) {
            return Ok(());
        }
    }
    Ok(())
}

/// Executa `larp.exe run <exe> --execute` com `LARP_PRELOAD=1` para pré-compilar
/// shaders e pipelines em segundo plano, relatando linhas de progresso.
pub fn executar_preload(
    cfg: &Launcher,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(&str, Option<(u64, u64)>),
) -> Result<(), String> {
    let exe = Path::new(&cfg.game_dir).join("game_scarlett_master.exe");
    if !exe.is_file() {
        return Err("pasta do jogo inválida para pré-carregar shaders".to_owned());
    }
    let engine = cfg.engine_path();
    if !engine.is_file() {
        return Err(format!("motor não encontrado em {}", engine.display()));
    }
    let _ = std::fs::create_dir_all(cfg.cache_path());
    let _ = std::fs::create_dir_all(cfg.data_path());

    progress("Iniciando pré-compilação de shaders e pipelines…", None);
    let mut cmd = Command::new(&engine);
    cmd.arg("run")
        .arg(&exe)
        .arg("--execute")
        .arg("--console")
        .arg(if cfg.console == "series-s" { "series-s" } else { "series-x" })
        .env("LARP_PRELOAD", "1")
        .env("LARP_PRELOAD_THREADS", &cfg.preload_threads)
        .env("LARP_CACHE_DIR", cfg.cache_path())
        .env("LARP_DATA_DIR", cfg.data_path())
        .env("LARP_GAME_DIR", &cfg.game_dir)
        .env("LARP_NO_ADVISOR", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let child = cmd.spawn().map_err(|e| format!("falha ao iniciar preload: {e}"))?;
    let logs_dir = cfg.logs_path();
    let log = std::fs::create_dir_all(&logs_dir)
        .and_then(|()| std::fs::File::create(logs_dir.join("preload.log")))
        .ok();
    acompanhar_preload(child, cancel, log, progress)
}

fn drenar_pipe(pipe: impl Read, tx: SyncSender<Vec<u8>>) {
    let mut reader = BufReader::new(pipe);
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if tx.send(line).is_err() {
                    break;
                }
            }
        }
    }
}

fn acompanhar_preload(
    mut child: Child,
    cancel: &AtomicBool,
    mut log: Option<std::fs::File>,
    progress: &mut dyn FnMut(&str, Option<(u64, u64)>),
) -> Result<(), String> {
    let (tx, rx) = mpsc::sync_channel(128);
    let stderr = child.stderr.take().expect("stderr redirecionado");
    let stdout = child.stdout.take().expect("stdout redirecionado");
    let tx_out = tx.clone();
    std::thread::spawn(move || drenar_pipe(stdout, tx_out));
    std::thread::spawn(move || drenar_pipe(stderr, tx));
    let intervalo = Duration::from_millis(50);
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("pré-carregamento cancelado pelo usuário".to_owned());
        }
        match rx.recv_timeout(intervalo) {
            Ok(bytes) => {
                if let Some(f) = log.as_mut() && f.write_all(&bytes).is_err() {
                    log = None;
                }
                let line = crate::telemetry::strip_ansi(String::from_utf8_lossy(&bytes).trim_end());
                let nums = parse_preload_progress(&line);
                let lower = line.to_ascii_lowercase();
                if nums.is_some() || ["pipeline", "shader", "preload"].iter().any(|key| lower.contains(key)) {
                    progress(&line, nums);
                }
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(status) = child.try_wait().map_err(|e| format!("erro aguardando preload: {e}"))? {
                    break status;
                }
                std::thread::sleep(intervalo);
            }
        }
    };
    if status.success() {
        progress("Shaders e pipelines pré-carregados com sucesso!", None);
        Ok(())
    } else {
        Err(format!("preload terminou com código {}", status.code().unwrap_or(-1)))
    }
}

fn parse_preload_progress(line: &str) -> Option<(u64, u64)> {
    let contagem = |feito, total| (total > 0 && feito <= total).then_some((feito, total));
    let numero = |s: &str| s.trim_matches(['(', ')', '[', ']', ',', ';', '.']).parse::<u64>().ok();
    let mut anterior = None;
    let mut made = None;
    let mut total = None;
    let mut tokens = line.split_whitespace().peekable();
    while let Some(tok) = tokens.next() {
        if let Some((a, b)) = tok.split_once('/') {
            let x = if a.is_empty() { anterior } else { numero(a) };
            let y = if b.is_empty() { tokens.peek().and_then(|s| numero(s)) } else { numero(b) };
            if let (Some(x), Some(y)) = (x, y) {
                return contagem(x, y);
            }
        }
        if let Some((key, val)) = tok.split_once('=') {
            match key {
                "made" => made = numero(val),
                "of" | "queued" | "listed" => total = numero(val),
                _ => {}
            }
        }
        anterior = numero(tok);
    }
    let feito = made?;
    if line.contains("pipelines: preload done") || line.contains("pipelines: every queued one is made") {
        return contagem(feito, feito);
    }
    contagem(feito, total?)
}

#[cfg(test)]
mod preload_tests {
    use super::*;

    #[test]
    fn interpreta_contagens_sem_confundir_fila_com_conclusao() {
        for line in ["shaders (3/7)", "pipelines: 3 / 7", "pipelines: queued=7 made=3"] {
            assert_eq!(parse_preload_progress(line), Some((3, 7)));
        }
        assert_eq!(parse_preload_progress("pipelines: preload done, leaving made=9"), Some((9, 9)));
        for line in ["pipelines: queued listed=10 queued=7", "shaders 0/0", "shaders 8/7", "path=C:/4/5"] {
            assert_eq!(parse_preload_progress(line), None);
        }
    }

    #[test]
    fn drena_os_dois_pipes_e_entrega_o_progresso_do_stderr() {
        let child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "[Console]::Error.WriteLine(('e' * 98304)); [Console]::Out.WriteLine(('o' * 98304)); \
                 [Console]::Error.WriteLine('pipelines: 3/7'); [Console]::Out.WriteLine('shader pronto')"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut mensagens = Vec::new();
        acompanhar_preload(child, &AtomicBool::new(false), None, &mut |linha, nums| {
            mensagens.push((linha.to_owned(), nums));
        }).unwrap();
        assert!(mensagens.contains(&("pipelines: 3/7".to_owned(), Some((3, 7)))));
        assert!(mensagens.contains(&("shader pronto".to_owned(), None)));
    }
}

pub fn exportar_zip_logs(cfg: &Launcher) -> Result<PathBuf, String> {
    let engine = cfg.engine_path();
    if !engine.is_file() {
        return Err(format!("motor não encontrado em {}", engine.display()));
    }
    let out = Command::new(&engine)
        .arg("zip-logs")
        .current_dir(crate::config::exe_dir())
        .env("LARP_DATA_DIR", cfg.data_path())
        .env("LARP_CACHE_DIR", cfg.cache_path())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("falha ao rodar larp zip-logs: {e}"))?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        return Err(format!("zip-logs falhou: {}", combined.trim()));
    }
    // Procura o arquivo .zip mais recente em logs\
    let logs_dir = cfg.logs_path();
    let newest = std::fs::read_dir(&logs_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "zip"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path());
    newest.ok_or_else(|| "pacote de logs criado, verifique a pasta logs\\".to_owned())
}

// --- Utilitários ZIP + CRC32 + Downloads Oficiais (Streamline & Agility SDK) ---

struct Entry {
    name: String,
    method: u16,
    crc: u32,
    csize: u64,
    usize: u64,
    offset: u64,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

pub fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    });
    !data.iter().fold(!0u32, |c, &b| table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8))
}

pub fn ler_zip(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let u16_em = |b: &[u8], i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]));
    let u32_em = |b: &[u8], i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let quebrado = || "zip quebrado".to_owned();
    let fim = zip.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("zip sem índice")?;
    let n = u16_em(zip, fim + 10).ok_or_else(quebrado)? as usize;
    let tamanho = u32_em(zip, fim + 12).ok_or_else(quebrado)? as usize;
    let inicio = u32_em(zip, fim + 16).ok_or_else(quebrado)? as usize;
    let cd = zip.get(inicio..inicio + tamanho).ok_or_else(quebrado)?;
    let mut arquivos = Vec::new();
    let mut p = 0usize;
    for _ in 0..n {
        if cd.get(p..p + 4) != Some(b"PK\x01\x02") {
            return Err("índice do zip inesperado".to_owned());
        }
        let campo16 = |i: usize| u16_em(cd, p + i).ok_or_else(quebrado);
        let campo32 = |i: usize| u32_em(cd, p + i).ok_or_else(quebrado);
        let (metodo, crc, comprimido, tamanho) = (campo16(10)?, campo32(16)?, campo32(20)? as usize, campo32(24)? as usize);
        let (nlen, elen, clen) = (campo16(28)? as usize, campo16(30)? as usize, campo16(32)? as usize);
        let local = campo32(42)? as usize;
        let nome = String::from_utf8_lossy(cd.get(p + 46..p + 46 + nlen).ok_or_else(quebrado)?).replace('\\', "/");
        p += 46 + nlen + elen + clen;
        if nome.ends_with('/') {
            continue;
        }
        let cabecalho = zip.get(local..local + 30).ok_or_else(quebrado)?;
        if &cabecalho[..4] != b"PK\x03\x04" {
            return Err(format!("cabeçalho local inesperado em {nome}"));
        }
        let dados_em = local + 30 + u16_em(cabecalho, 26).ok_or_else(quebrado)? as usize + u16_em(cabecalho, 28).ok_or_else(quebrado)? as usize;
        let bruto = zip.get(dados_em..dados_em + comprimido).ok_or_else(quebrado)?;
        let dados = match metodo {
            0 => bruto.to_vec(),
            8 => {
                let mut saida = vec![0u8; tamanho];
                let (lidos, rc) = zlib_rs::decompress_slice(&mut saida, bruto, zlib_rs::InflateConfig { window_bits: -15 });
                if rc != zlib_rs::ReturnCode::Ok || lidos.len() != tamanho {
                    return Err(format!("{nome}: não descompactou ({rc:?})"));
                }
                saida
            }
            m => return Err(format!("{nome}: método {m} não suportado")),
        };
        if dados.len() != tamanho || crc32(&dados) != crc {
            return Err(format!("{nome}: tamanho ou CRC32 não batem"));
        }
        arquivos.push((nome, dados));
    }
    Ok(arquivos)
}

fn index(url: &str, total: u64) -> Result<Vec<Entry>, String> {
    let tail_from = total.saturating_sub(65_536);
    let tail = net::range(url, tail_from, total - 1, &mut |_| {})?;
    let i = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("fim do índice do zip não encontrado")?;
    let (n, cd_size, cd_off) = (u16_at(&tail, i + 10), u32_at(&tail, i + 12), u32_at(&tail, i + 16));
    if cd_size == u32::MAX || cd_off == u32::MAX {
        return Err("zip64 não esperado".to_owned());
    }
    let cd = net::range(url, u64::from(cd_off), u64::from(cd_off) + u64::from(cd_size) - 1, &mut |_| {})?;
    let mut entries = Vec::new();
    let mut p = 0usize;
    for _ in 0..n {
        if cd.get(p..p + 4) != Some(b"PK\x01\x02") {
            return Err("índice do zip inesperado".to_owned());
        }
        let (nlen, elen, clen) = (u16_at(&cd, p + 28) as usize, u16_at(&cd, p + 30) as usize, u16_at(&cd, p + 32) as usize);
        entries.push(Entry {
            method: u16_at(&cd, p + 10),
            crc: u32_at(&cd, p + 16),
            csize: u64::from(u32_at(&cd, p + 20)),
            usize: u64::from(u32_at(&cd, p + 24)),
            offset: u64::from(u32_at(&cd, p + 42)),
            name: String::from_utf8_lossy(&cd[p + 46..p + 46 + nlen]).into_owned(),
        });
        p += 46 + nlen + elen + clen;
    }
    Ok(entries)
}

fn baixar_arquivos_zip(
    url: &str,
    chosen: &[(&Entry, String)],
    staging: &Path,
    progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<u64, String> {
    let all: u64 = chosen.iter().map(|(e, _)| e.csize).sum();
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).map_err(|e| format!("não deu para criar {}: {e}", staging.display()))?;
    let mut done = 0u64;
    for (e, name) in chosen {
        let file = e.name.rsplit('/').next().unwrap_or(&e.name);
        let text = format!("baixando {name}");
        let header = net::range(url, e.offset, e.offset + 29, &mut |_| {})?;
        if &header[..4] != b"PK\x03\x04" {
            return Err(format!("cabeçalho local inesperado em {}", e.name));
        }
        let start = e.offset + 30 + u64::from(u16_at(&header, 26)) + u64::from(u16_at(&header, 28));
        let packed = net::range(url, start, start + e.csize - 1, &mut |n| progress(done + n, all, &text))?;
        done += e.csize;
        let data = match e.method {
            0 => packed,
            8 => {
                let mut out = vec![0u8; e.usize as usize];
                let (got, rc) = zlib_rs::decompress_slice(&mut out, &packed, zlib_rs::InflateConfig { window_bits: -15 });
                if rc != zlib_rs::ReturnCode::Ok || got.len() as u64 != e.usize {
                    return Err(format!("{file}: não descompactou ({rc:?})"));
                }
                out
            }
            m => return Err(format!("{file}: método {m} não suportado")),
        };
        if data.len() as u64 != e.usize || crc32(&data) != e.crc {
            return Err(format!("{file}: tamanho ou CRC32 não batem com o índice do zip"));
        }
        std::fs::write(staging.join(name), &data).map_err(|err| format!("não deu para gravar {name}: {err}"))?;
    }
    Ok(all)
}

fn trocar_pasta(staging: &Path, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        let old = dest.with_extension("antiga");
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(dest, &old).map_err(|e| format!("não deu para trocar {}: {e}", dest.display()))?;
        let _ = std::fs::remove_dir_all(&old);
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(staging, dest).map_err(|e| format!("não deu para pôr os arquivos em {}: {e}", dest.display()))
}

fn wanted_streamline(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let file = lower.rsplit('/').next().unwrap_or("");
    let dir = lower.strip_suffix(file).unwrap_or("");
    let in_bin = dir.ends_with("bin/x64/") && !dir.contains("/development/");
    (in_bin && (nvidia::DLLS.contains(&file) || (file.contains("license") && file.ends_with(".txt"))))
        || (file == "license.txt" && dir.is_empty())
}

pub fn nvidia_download(dest: &Path, progress: &mut dyn FnMut(u64, u64, &str)) -> Result<String, String> {
    progress(0, 0, "procurando a release oficial no GitHub da NVIDIA…");
    let (url, total) = net::resolve(STREAMLINE_URL)?;
    let entries = index(&url, total)?;
    let chosen: Vec<(&Entry, String)> = entries
        .iter()
        .filter(|e| wanted_streamline(&e.name))
        .map(|e| {
            let file = e.name.rsplit('/').next().unwrap_or(&e.name);
            let name = if file.eq_ignore_ascii_case("license.txt") && !e.name.to_ascii_lowercase().contains("bin/x64/") {
                "streamline-license.txt".to_owned()
            } else {
                file.to_owned()
            };
            (e, name)
        })
        .collect();
    for dll in nvidia::DLLS {
        if !chosen.iter().any(|(e, _)| e.name.to_ascii_lowercase().ends_with(&format!("bin/x64/{dll}"))) {
            return Err(format!("{dll} não está no zip da NVIDIA"));
        }
    }
    let staging = dest.with_extension("baixando");
    let all = baixar_arquivos_zip(&url, &chosen, &staging, progress)?;
    progress(all, all, "conferindo assinaturas Authenticode da NVIDIA…");
    nvidia::check(&staging).map_err(|e| format!("arquivos baixados recusados: {e}"))?;
    trocar_pasta(&staging, dest)?;
    Ok(format!(
        "{} arquivos oficiais da NVIDIA ({:.1} MB baixados), assinaturas conferidas",
        chosen.len(),
        all as f64 / 1_048_576.0
    ))
}

fn wanted_d3d12(name: &str) -> Option<&'static str> {
    let norm = name.replace('\\', "/").to_ascii_lowercase();
    match norm.as_str() {
        "build/native/bin/x64/d3d12core.dll" => Some("D3D12Core.dll"),
        "build/native/bin/x64/d3d12sdklayers.dll" => Some("d3d12SDKLayers.dll"),
        "license.txt" => Some("LICENSE.txt"),
        "license-code.txt" => Some("LICENSE-CODE.txt"),
        _ => None,
    }
}

pub fn d3d12_download(dest: &Path, progress: &mut dyn FnMut(u64, u64, &str)) -> Result<String, String> {
    progress(0, 0, "procurando Microsoft D3D12 Agility SDK (NuGet)…");
    let (url, total) = net::resolve(D3D12_URL).or_else(|_| net::resolve(D3D12_FALLBACK_URL))?;
    let entries = index(&url, total)?;
    let chosen: Vec<(&Entry, String)> = entries
        .iter()
        .filter_map(|e| wanted_d3d12(&e.name).map(|out| (e, out.to_owned())))
        .collect();
    if !chosen.iter().any(|(_, out)| out == "D3D12Core.dll") {
        return Err("D3D12Core.dll não está no pacote oficial da Microsoft".to_owned());
    }
    let staging = dest.with_extension("baixando");
    let all = baixar_arquivos_zip(&url, &chosen, &staging, progress)?;
    progress(all, all, "conferindo assinaturas da Microsoft…");
    nvidia::check_d3d12(&staging).map_err(|e| format!("arquivos D3D12 recusados: {e}"))?;
    trocar_pasta(&staging, dest)?;
    Ok(format!(
        "Microsoft D3D12 Agility SDK instalado ({:.1} MB, assinado)",
        all as f64 / 1_048_576.0
    ))
}
