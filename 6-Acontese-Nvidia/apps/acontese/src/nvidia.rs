//! Validação de assinaturas Authenticode (NVIDIA Streamline/DLSS, Microsoft
//! D3D12 Agility SDK) e presença de binários opcionais (FSR 3.1, SDL3,
//! MFGUnlocker com conferência SHA-256).

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use crate::atualizar;

pub const DLLS: [&str; 8] = [
    "sl.interposer.dll",
    "sl.common.dll",
    "sl.dlss.dll",
    "sl.dlss_g.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
    "nvngx_dlss.dll",
    "nvngx_dlssg.dll",
];

const SIGNER_NVIDIA: &str = "NVIDIA Corporation";
pub const D3D12_DLLS: [&str; 2] = ["d3d12core.dll", "d3d12sdklayers.dll"];
const MICROSOFT_SIGNERS: [&str; 2] = ["Microsoft Corporation", "Microsoft Windows"];

/// `Ok` se todas as 8 DLLs do NVIDIA Streamline estão em `dir` e assinadas pela NVIDIA.
pub fn check(dir: &Path) -> Result<(), String> {
    for name in DLLS {
        let path = dir.join(name);
        if !path.is_file() {
            return Err(format!("falta {name}"));
        }
        let who = signer(&path)?;
        if who != SIGNER_NVIDIA {
            return Err(format!("{name} assinado por \"{who}\", não pela NVIDIA"));
        }
    }
    Ok(())
}

/// Estado do DLSS no LARP: aceita o pacote Streamline completo ou os binários
/// `nvngx_dlss.dll`/`nvngx_dlssg.dll` (modo NGX nativo do LARP) assinados pela NVIDIA.
pub fn check_dlss_any(dir: &Path) -> Result<&'static str, String> {
    if check(dir).is_ok() {
        return Ok("Streamline + DLSS completos (8 DLLs NVIDIA)");
    }
    let dlss = dir.join("nvngx_dlss.dll");
    if !dlss.is_file() {
        return Err("falta nvngx_dlss.dll na pasta dlss".to_owned());
    }
    let who = signer(&dlss)?;
    if who != SIGNER_NVIDIA {
        return Err(format!("nvngx_dlss.dll assinado por \"{who}\", não pela NVIDIA"));
    }
    let dlssg = dir.join("nvngx_dlssg.dll");
    if dlssg.is_file() {
        let who_g = signer(&dlssg)?;
        if who_g != SIGNER_NVIDIA {
            return Err(format!("nvngx_dlssg.dll assinado por \"{who_g}\", não pela NVIDIA"));
        }
        return Ok("DLSS + DLSS-G (NGX) assinados pela NVIDIA");
    }
    Ok("DLSS (NGX) assinado pela NVIDIA (sem Streamline)")
}

/// `Ok` se `dir` contém `D3D12Core.dll` oficial assinada pela Microsoft.
pub fn check_d3d12(dir: &Path) -> Result<(), String> {
    if !dir.is_dir() {
        return Err("falta a pasta D3D12".to_owned());
    }
    if !dir.join("D3D12Core.dll").is_file() {
        return Err("falta D3D12Core.dll".to_owned());
    }
    let entries = std::fs::read_dir(dir).map_err(|e| format!("não deu para ler {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            return Err(format!("subpasta não permitida em D3D12: {}", entry.file_name().to_string_lossy()));
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".dll") {
            if !D3D12_DLLS.contains(&lower.as_str()) {
                return Err(format!("DLL não permitida em D3D12: {name}"));
            }
            let who = signer(&path)?;
            if !MICROSOFT_SIGNERS.contains(&who.as_str()) {
                return Err(format!("{name} assinado por \"{who}\", não pela Microsoft"));
            }
        } else if !lower.ends_with(".txt") {
            return Err(format!("arquivo inesperado em D3D12: {name}"));
        }
    }
    Ok(())
}

/// Verifica presença dos binários AMD FidelityFX FSR 3.1 na pasta `fsr`.
pub fn check_fsr(dir: &Path) -> Result<String, String> {
    let loader = dir.join("amd_fidelityfx_loader_dx12.dll");
    let upscaler = dir.join("amd_fidelityfx_upscaler_dx12.dll");
    let legacy = dir.join("amd_fidelityfx_dx12.dll");
    if loader.is_file() || (upscaler.is_file() || legacy.is_file()) {
        if loader.is_file() {
            Ok("FidelityFX FSR 3.1 pronto".to_owned())
        } else {
            Ok("FidelityFX FSR presente".to_owned())
        }
    } else {
        Err("FSR não encontrado em bin\\fsr".to_owned())
    }
}

/// Calcula o SHA-256 em hex minúsculo de um arquivo (para validação explícita de
/// binários opcionais sem Authenticode, como MFGUnlocker).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let data = std::fs::read(path).map_err(|e| format!("não deu para ler {}: {e}", path.display()))?;
    let hash = atualizar::sha256_bytes(&data)?;
    Ok(atualizar::para_hex(&hash))
}

/// Nome de quem assinou `path`, se a assinatura Authenticode é válida.
pub(crate) fn signer(path: &Path) -> Result<String, String> {
    use windows_sys::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
    use windows_sys::Win32::Security::WinTrust::*;
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: file.as_ptr(),
        hFile: std::ptr::null_mut(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: estruturas preenchidas vivem durante as duas chamadas.
    let code = unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast()) };
    let mut name = String::new();
    if code == 0 {
        // SAFETY: estado aberto até WTD_STATEACTION_CLOSE abaixo.
        unsafe {
            let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
            if !provider.is_null() {
                let signer = WTHelperGetProvSignerFromChain(provider, 0, 0, 0);
                if !signer.is_null() && (*signer).csCertChain > 0 && !(*signer).pasCertChain.is_null() {
                    let cert = (*(*signer).pasCertChain).pCert;
                    let mut buf = [0u16; 256];
                    let n = CertGetNameStringW(
                        cert,
                        CERT_NAME_SIMPLE_DISPLAY_TYPE,
                        0,
                        std::ptr::null(),
                        buf.as_mut_ptr(),
                        buf.len() as u32,
                    );
                    if n > 1 {
                        name = String::from_utf16_lossy(&buf[..n as usize - 1]);
                    }
                }
            }
        }
    }
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: como acima.
    unsafe { WinVerifyTrust(std::ptr::null_mut(), &mut action, (&raw mut data).cast()) };
    if code != 0 {
        return Err(format!("{} sem assinatura válida ({:#x})", path.display(), code as u32));
    }
    Ok(name)
}
