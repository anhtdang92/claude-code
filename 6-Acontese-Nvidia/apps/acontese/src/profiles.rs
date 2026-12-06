//! Perfis automáticos por hardware (estilo Project Alpha): aplicam em 1 clique
//! os melhores ajustes para 8 GB VRAM / 16 GB RAM, 12 GB VRAM, 16 GB+ Series X
//! ou Máximo FPS Nativo.

use crate::config::Launcher;
use crate::hardware::{GpuVendor, HardwareInfo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perfil {
    Vram8,
    Vram12,
    Vram16,
    MaxFps,
    Custom,
}

impl Perfil {
    pub const ALL: [Perfil; 5] = [
        Perfil::Vram8,
        Perfil::Vram12,
        Perfil::Vram16,
        Perfil::MaxFps,
        Perfil::Custom,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Perfil::Vram8 => "vram8",
            Perfil::Vram12 => "vram12",
            Perfil::Vram16 => "vram16",
            Perfil::MaxFps => "max_fps",
            Perfil::Custom => "custom",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "vram8" => Perfil::Vram8,
            "vram12" => Perfil::Vram12,
            "vram16" => Perfil::Vram16,
            "max_fps" => Perfil::MaxFps,
            _ => Perfil::Custom,
        }
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Perfil::Vram8 => "8 GB VRAM / 16 GB RAM",
            Perfil::Vram12 => "12 GB VRAM (Equilibrado)",
            Perfil::Vram16 => "16 GB+ Series X (Qualidade)",
            Perfil::MaxFps => "Máximo FPS Nativo",
            Perfil::Custom => "Personalizado",
        }
    }

    pub fn descricao(self) -> &'static str {
        match self {
            Perfil::Vram8 => "Para placas de 8 GB: Series S em 1080p, texturas um nível abaixo e DLSS/FSR em Desempenho",
            Perfil::Vram12 => "Para placas de 12 GB: Series X em 1080p com DLSS/FSR em Desempenho",
            Perfil::Vram16 => "Para 16 GB ou mais: Series X em 1440p, DLSS/FSR em Qualidade e Frame Gen 2x",
            Perfil::MaxFps => "Series S mirando 60 FPS estáveis, sem geração de quadros",
            Perfil::Custom => "Suas escolhas nas abas Gráficos, Controles e Mods",
        }
    }

    /// O nome curto, para os botões de perfil da tela inicial.
    pub fn titulo_curto(self) -> &'static str {
        match self {
            Perfil::Vram8 => "Leve",
            Perfil::Vram12 => "Equilibrado",
            Perfil::Vram16 => "Qualidade",
            Perfil::MaxFps => "Máx FPS",
            Perfil::Custom => "Meu ajuste",
        }
    }

    /// A linha de baixo do botão de perfil (para quem é).
    pub fn sub(self) -> &'static str {
        match self {
            Perfil::Vram8 => "8 GB",
            Perfil::Vram12 => "12 GB",
            Perfil::Vram16 => "16 GB+",
            Perfil::MaxFps => "sem FG",
            Perfil::Custom => "manual",
        }
    }
}

pub fn aplicar(cfg: &mut Launcher, perfil: Perfil, hw: Option<&HardwareInfo>) {
    cfg.perfil = perfil.id().to_owned();
    let is_nvidia = hw.is_some_and(|h| h.vendor == GpuVendor::Nvidia);
    let need_cvv = hw.is_some_and(|h| h.vendor == GpuVendor::Nvidia && !h.gpu_upload_suportado);
    match perfil {
        Perfil::Vram8 => {
            cfg.console = "series-s".to_owned();
            cfg.resolution = "1920x1080".to_owned();
            cfg.stream_budget = "2000".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "performance".to_owned();
            cfg.texture_detail = "1 level down".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::Vram12 => {
            cfg.console = "series-x".to_owned();
            cfg.resolution = "1920x1080".to_owned();
            cfg.stream_budget = "4000".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "performance".to_owned();
            cfg.texture_detail = "full".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::Vram16 => {
            cfg.console = "series-x".to_owned();
            cfg.resolution = "2560x1440".to_owned();
            cfg.stream_budget = "default".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "quality".to_owned();
            cfg.texture_detail = "full".to_owned();
            cfg.frame_generation = "2x".to_owned();
            cfg.frame_generator = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::MaxFps => {
            cfg.console = "series-s".to_owned();
            cfg.resolution = "1920x1080".to_owned();
            cfg.stream_budget = "3000".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "performance".to_owned();
            cfg.texture_detail = "full".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.reflex = if is_nvidia { "boost" } else { "on" }.to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::Custom => {}
    }
}
