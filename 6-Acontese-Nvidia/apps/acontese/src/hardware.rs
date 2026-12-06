//! Autodetecção de hardware (GPU/VRAM via DXGI, RAM via GlobalMemoryStatusEx,
//! CPU, versão do Windows 10/11 via RtlGetVersion e status do NVIDIA Shader Heap
//! via `larp.exe nv-profile`).

use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1,
    IDXGIDevice, IDXGIFactory1,
};
use windows::core::Interface;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Outro,
}

impl GpuVendor {
    pub fn nome(self) -> &'static str {
        match self {
            GpuVendor::Nvidia => "NVIDIA",
            GpuVendor::Amd => "AMD",
            GpuVendor::Intel => "Intel",
            GpuVendor::Outro => "Outro",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShaderHeapStatus {
    Desconhecido,
    PadraoDriver,
    Configurado(u32),
}

#[derive(Clone, Debug)]
pub struct HardwareInfo {
    pub gpu_nome: String,
    pub vendor: GpuVendor,
    pub driver_version: String,
    pub gpu_temp_c: Option<u32>,
    pub vram_mb: u64,
    pub ram_total_mb: u64,
    pub cpu_threads: usize,
    pub win_major: u32,
    pub win_build: u32,
    pub shader_heap: ShaderHeapStatus,
    pub gpu_upload_suportado: bool,
}

impl HardwareInfo {
    pub fn is_windows_10(&self) -> bool {
        self.win_major == 10 && self.win_build < 22000
    }

    pub fn os_label(&self) -> String {
        if self.win_build >= 22000 {
            format!("Windows 11 (build {})", self.win_build)
        } else if self.win_build > 0 {
            format!("Windows 10 (build {})", self.win_build)
        } else {
            "Windows".to_owned()
        }
    }

    pub fn heap_recomendado_mb(&self) -> u32 {
        if self.vram_mb >= 10_000 { 2048 } else { 1024 }
    }

    pub fn perfil_recomendado(&self) -> &'static str {
        if self.vram_mb >= 14_000 && self.ram_total_mb >= 24_000 {
            "vram16"
        } else if self.vram_mb >= 10_500 {
            "vram12"
        } else {
            "vram8"
        }
    }
}

pub fn detectar(engine: &Path, logs_dir: &Path) -> HardwareInfo {
    let adapter = detectar_gpu();
    let (gpu_nome, vendor, vram_mb, driver_version) = adapter.as_ref().map_or_else(
        || ("GPU não detectada".to_owned(), GpuVendor::Outro, 0, String::new()),
        |(adapter, desc)| {
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let nome = String::from_utf16_lossy(&desc.Description[..end]).trim().to_owned();
            let vendor = match desc.VendorId {
                0x10DE => GpuVendor::Nvidia,
                0x1002 => GpuVendor::Amd,
                0x8086 => GpuVendor::Intel,
                _ => GpuVendor::Outro,
            };
            let vram_mb = (desc.DedicatedVideoMemory as u64) >> 20;
            (nome, vendor, vram_mb, detectar_driver(adapter, vendor))
        },
    );
    let device_id = adapter.as_ref().filter(|_| vendor == GpuVendor::Nvidia).map(|(_, d)| d.DeviceId);
    {
        let mut cache = TEMPERATURA.lock().unwrap_or_else(|e| e.into_inner());
        if cache.device_id != device_id {
            *cache = CacheTemperatura { device_id, ..Default::default() };
        }
    }
    consultar_temp_gpu(); // Inicia a primeira leitura enquanto os demais dados são detectados.
    let ram_total_mb = detectar_ram_mb();
    let cpu_threads = std::thread::available_parallelism().map_or(8, |n| n.get());
    let (win_major, win_build) = detectar_windows();
    let shader_heap = if vendor == GpuVendor::Nvidia && engine.is_file() {
        consultar_nv_profile(engine)
    } else {
        ShaderHeapStatus::Desconhecido
    };
    let gpu_upload_suportado = detectar_gpu_upload(logs_dir, win_build);

    HardwareInfo {
        gpu_nome,
        vendor,
        driver_version,
        gpu_temp_c: consultar_temp_gpu(),
        vram_mb,
        ram_total_mb,
        cpu_threads,
        win_major,
        win_build,
        shader_heap,
        gpu_upload_suportado,
    }
}

fn detectar_gpu() -> Option<(IDXGIAdapter1, DXGI_ADAPTER_DESC1)> {
    // SAFETY: CreateDXGIFactory1 cria factory DXGI válida no thread atual.
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        let mut best: Option<(IDXGIAdapter1, DXGI_ADAPTER_DESC1)> = None;
        for idx in 0..16 {
            let Ok(adapter): Result<IDXGIAdapter1, _> = factory.EnumAdapters1(idx) else { break };
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            if best.as_ref().is_none_or(|(_, d)| desc.DedicatedVideoMemory > d.DedicatedVideoMemory) {
                best = Some((adapter, desc));
            }
        }
        best
    }
}

fn detectar_driver(adapter: &IDXGIAdapter1, vendor: GpuVendor) -> String {
    // SAFETY: o adaptador está vivo e a IID identifica a interface DXGI do driver.
    unsafe { adapter.CheckInterfaceSupport(&IDXGIDevice::IID) }
        .ok()
        .filter(|&v| v > 0)
        .map_or_else(String::new, |v| formatar_driver(v as u64, vendor))
}

fn formatar_driver(versao: u64, vendor: GpuVendor) -> String {
    let [a, b, c, d] = [48, 32, 16, 0].map(|shift| (versao >> shift) & 0xffffu64);
    if vendor == GpuVendor::Nvidia {
        // A mesma codificação UMD usada pelo LARP: 32.0.15.8194 representa 581.94.
        let numero = (c % 10) * 10_000 + d;
        format!("{}.{:02}", numero / 100, numero % 100)
    } else {
        format!("{a}.{b}.{c}.{d}")
    }
}

#[derive(Default)]
struct CacheTemperatura {
    device_id: Option<u32>,
    leitura: Option<mpsc::Receiver<Option<u32>>>,
    inicio: Option<Instant>,
    valor: Option<u32>,
}

static TEMPERATURA: Mutex<CacheTemperatura> = Mutex::new(CacheTemperatura {
    device_id: None,
    leitura: None,
    inicio: None,
    valor: None,
});

/// Última temperatura da GPU detectada. Agenda a atualização em segundo plano.
pub fn consultar_temp_gpu() -> Option<u32> {
    let mut cache = TEMPERATURA.lock().unwrap_or_else(|e| e.into_inner());
    let id = cache.device_id?;
    if let Some(rx) = &cache.leitura {
        match rx.try_recv() {
            Ok(valor) => cache.valor = valor,
            Err(mpsc::TryRecvError::Disconnected) => cache.valor = None,
            Err(mpsc::TryRecvError::Empty) => return cache.valor,
        }
        cache.leitura = None;
    }
    if cache.inicio.is_none_or(|t| t.elapsed() >= Duration::from_secs(5)) {
        let (tx, rx) = mpsc::channel();
        cache.inicio = Some(Instant::now());
        let worker = std::thread::Builder::new().name("temperatura-gpu".into()).spawn(move || {
            let _ = tx.send(ler_temperatura(id));
        });
        if worker.is_ok() {
            cache.leitura = Some(rx);
        } else {
            cache.valor = None;
        }
    }
    cache.valor
}

fn ler_temperatura(device_id: u32) -> Option<u32> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut dir = [0u16; 260];
    // SAFETY: o buffer tem o tamanho em WCHARs informado à API.
    let n = unsafe { GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) } as usize;
    if n == 0 || n >= dir.len() {
        return None;
    }
    let sistema = std::ffi::OsString::from_wide(&dir[..n]);
    let mut child = Command::new(Path::new(&sistema).join("nvidia-smi.exe"))
        .args(["--query-gpu=pci.device_id,temperature.gpu", "--format=csv,noheader,nounits"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn().ok()?;
    let inicio = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return None,
            Ok(None) if inicio.elapsed() < Duration::from_millis(800) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let out = child.wait_with_output().ok()?;
    temperatura_do_adaptador(std::str::from_utf8(&out.stdout).ok()?, device_id)
}

fn temperatura_do_adaptador(csv: &str, device_id: u32) -> Option<u32> {
    let pci = (device_id << 16) | 0x10de;
    let mut temperaturas = csv.lines().filter_map(|line| {
        let (id, temp) = line.split_once(',')?;
        let id = id.trim().trim_start_matches("0x");
        (u32::from_str_radix(id, 16).ok()? == pci).then_some(temp.trim())
    });
    let temp = temperaturas.next()?.parse::<f64>().ok()?;
    // Duas placas idênticas não podem ser distinguidas apenas pelo ID de dispositivo.
    (temperaturas.next().is_none() && (0.0..=150.0).contains(&temp)).then(|| temp.round() as u32)
}

fn detectar_ram_mb() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: struct com dwLength preenchido.
    if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 {
        mem.ullTotalPhys >> 20
    } else {
        0
    }
}

fn detectar_windows() -> (u32, u32) {
    #[repr(C)]
    struct OsVersionInfoW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
    }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(lp_version_information: *mut OsVersionInfoW) -> i32;
    }
    let mut info = OsVersionInfoW {
        dw_os_version_info_size: size_of::<OsVersionInfoW>() as u32,
        dw_major_version: 0,
        dw_minor_version: 0,
        dw_build_number: 0,
        dw_platform_id: 0,
        sz_csd_version: [0; 128],
    };
    // SAFETY: struct zerado e tamanho preenchido.
    if unsafe { RtlGetVersion(&mut info) } == 0 {
        (info.dw_major_version, info.dw_build_number)
    } else {
        (10, 0)
    }
}

pub fn consultar_nv_profile(engine: &Path) -> ShaderHeapStatus {
    let out = Command::new(engine)
        .arg("nv-profile")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else { return ShaderHeapStatus::Desconhecido };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    parse_nv_profile_output(&text)
}

pub fn parse_nv_profile_output(text: &str) -> ShaderHeapStatus {
    let lower = text.to_ascii_lowercase();
    if lower.contains("2048 mib") || lower.contains("0x80000000") {
        ShaderHeapStatus::Configurado(2048)
    } else if lower.contains("1024 mib") || lower.contains("0x40000000") {
        ShaderHeapStatus::Configurado(1024)
    } else if lower.contains("default") || lower.contains("not set") || lower.contains("no profile") {
        ShaderHeapStatus::PadraoDriver
    } else {
        ShaderHeapStatus::Desconhecido
    }
}

fn detectar_gpu_upload(logs_dir: &Path, win_build: u32) -> bool {
    let play_log = logs_dir.join("play.log");
    if let Ok(text) = std::fs::read_to_string(&play_log) {
        if text.contains("way=\"GPU_UPLOAD\"") {
            return true;
        }
        if text.contains("way=\"CVV\"") {
            return false;
        }
    }
    win_build >= 26100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formata_versao_umd_da_gpu_selecionada() {
        let umd = (32u64 << 48) | (15 << 16) | 8194;
        assert_eq!(formatar_driver(umd, GpuVendor::Nvidia), "581.94");
        assert_eq!(formatar_driver(umd - 90, GpuVendor::Nvidia), "581.04");
        assert_eq!(formatar_driver(umd, GpuVendor::Intel), "32.0.15.8194");
    }

    #[test]
    fn seleciona_temperatura_pelo_id_pci() {
        let csv = "0x250410DE, 40\r\n0x270410DE, 56\r\n";
        assert_eq!(temperatura_do_adaptador(csv, 0x2704), Some(56));
        assert_eq!(temperatura_do_adaptador(csv, 0x1234), None);
        assert_eq!(temperatura_do_adaptador(&csv.repeat(2), 0x2704), None);
        assert_eq!(temperatura_do_adaptador("0x270410DE, [N/A]", 0x2704), None);
        assert_eq!(temperatura_do_adaptador("0x270410DE, 34.69", 0x2704), Some(35));
    }

    #[test]
    fn parses_nv_profile_strings() {
        assert_eq!(
            parse_nv_profile_output("larp.exe: profile \"Larp (shader heap)\", shader heap 2048 MiB (0x80000000)"),
            ShaderHeapStatus::Configurado(2048)
        );
        assert_eq!(
            parse_nv_profile_output("shader heap 1024 MiB"),
            ShaderHeapStatus::Configurado(1024)
        );
        assert_eq!(
            parse_nv_profile_output("no profile found; driver default (512 MiB)"),
            ShaderHeapStatus::PadraoDriver
        );
    }
}
