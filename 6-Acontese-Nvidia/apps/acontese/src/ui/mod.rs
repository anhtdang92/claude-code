//! Janela principal nativa Win32 + Direct2D com o visual "Leonida":
//! - a arte do jogo (da cópia do usuário) no fundo, painéis de vidro e o pôr do sol rosa→laranja
//! - barra lateral com a marca, a navegação e o horizonte de Leonida no pé + barra superior arrastável
//! - barra fixa no pé da janela com a placa de vídeo e os atalhos (pasta do jogo, logs, configurações)
//! - Assistente de Primeiros Passos em 5 etapas
//! - 6 abas + tarefas com progresso + mouse, teclado e controle Xbox
//! - a janela só é redesenhada quando algo muda (mouse, tarefa, telemetria, animação)

mod gfx;
pub mod opcoes;
mod telas;
mod theme;
mod wizard;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetClientRect, GetMessageW, IDC_ARROW, IDC_HAND, IDI_APPLICATION, IDYES,
    IMAGE_ICON, IsZoomed, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MB_DEFBUTTON2,
    MB_ICONWARNING, MB_YESNO, MINMAXINFO, MSG, MessageBoxW, NCCALCSIZE_PARAMS, PostQuitMessage,
    RegisterClassExW, SC_MINIMIZE, SM_CXFRAME, SM_CXPADDEDBORDER, SW_SHOW, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SetCursor, SetTimer, SetWindowPos, ShowWindow, SendMessageW,
    TranslateMessage, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_SIZE, WM_SYSCOMMAND,
    WM_TIMER, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::{PCWSTR, w};

use crate::config::{self, Launcher};
use crate::hardware::{GpuVendor, HardwareInfo, ShaderHeapStatus};
use crate::mods::ModItem;
use crate::profiles::Perfil;
use crate::saves::FonteSaves;
use crate::setup::CacheStatus;
use crate::telemetry::LiveTelemetry;
use crate::{atualizar, dialog, icone, larp_cfg, launch, mods, nvidia, profiles, saves, setup};
use gfx::{Alinha, Cor, Enquadra, Estilo, Gfx, Ret};
use theme::{EstiloBotao, ic};

const TOPO: f32 = 46.0;
const SIDEBAR_W: f32 = 216.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pagina {
    Inicio,
    Graficos,
    Controles,
    Mods,
    Telemetria,
    Sistema,
}

impl Pagina {
    /// A navegação da barra lateral, nesta ordem (LB/RB e PgUp/PgDn também seguem ela).
    const ALL: [(Pagina, &str, &str); 6] = [
        (Pagina::Inicio, "Início", ic::CASA),
        (Pagina::Graficos, "Gráficos", ic::MONITOR),
        (Pagina::Controles, "Controles", ic::CONTROLE),
        (Pagina::Telemetria, "Desempenho", ic::PULSO),
        (Pagina::Mods, "Mods", ic::PECA),
        (Pagina::Sistema, "Configurações", ic::ENGRENAGEM),
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Campo {
    Dados,
    Cache,
    Logs,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Acao {
    Aba(Pagina),
    SubAba(u8),
    /// Vai direto para uma sub-aba de outra página (ex.: "Ver changelog" leva a Configurações › Changelog).
    AbaSub(Pagina, u8),
    /// Abre um endereço no navegador (o repositório e a licença, no Sobre).
    AbrirLink(String),
    Jogar,
    Minimizar,
    Maximizar,
    Fechar,
    AbrirWizard(u8),
    WizardPasso(u8),
    WizardConcluir(bool),
    WizardPular,
    DetectarJogo,
    EscolherJogo,
    EscolherMotor,
    EscolherPasta(Campo),
    EscolherCapa,
    EscolherPluginNeural,
    AplicarPerfil(Perfil),
    CorrigirTudo,
    BaixarNvidia,
    BaixarAgility,
    AplicarNvProfile(u32),
    BaixarMotor,
    PreloadShaders,
    CancelarTarefa,
    MigrarSaves(usize),
    CiclarOpcao { chave: &'static str, passo: i32 },
    DefinirOpcao { chave: &'static str, valor: &'static str },
    ToggleBool { chave: &'static str },
    ResetarExtrasJogo,
    CriarControlsIni,
    AbrirControlsIni,
    AlternarMod(usize),
    RecarregarMods,
    AbrirPasta(String),
    CopiarMultiAi,
    ExportarZipLogs,
    AbrirPlayLog,
    ProcurarAtualizacao,
    InstalarAtualizacao,
    InstalarDeArquivo,
    CriarAtalhos,
    AbrirGuia,
    TrocarFundo,
    UsarArteDoJogo,
    VerificarDeNovo,
}

pub struct Alvo {
    pub r: Ret,
    pub acao: Acao,
    pub focavel: bool,
}

#[derive(Clone)]
pub struct Foto {
    pub hw: HardwareInfo,
    pub pasta_ok: bool,
    pub pasta_msg: String,
    pub motor_ok: bool,
    pub dlss_msg: Result<String, String>,
    pub agility_msg: Result<(), String>,
    pub cache: CacheStatus,
    pub saves_legados: Vec<FonteSaves>,
    pub mods: Vec<ModItem>,
    pub rodando: bool,
    /// As imagens de fundo, na ordem do rodízio (a escolhida pelo usuário, a pasta `fundos\` e a arte do jogo).
    pub fundos: Vec<String>,
    pub icone: Option<String>,
    pub procurando_upd: bool,
    pub upd_conferida: bool,
    pub nova_versao: Option<atualizar::Versao>,
    pub erro_upd: Option<String>,
}

impl Default for Foto {
    fn default() -> Self {
        Self {
            hw: HardwareInfo {
                gpu_nome: "Detectando placa…".to_owned(),
                vendor: GpuVendor::Outro,
                driver_version: String::new(),
                gpu_temp_c: None,
                vram_mb: 0,
                ram_total_mb: 0,
                cpu_threads: 8,
                win_major: 10,
                win_build: 0,
                shader_heap: ShaderHeapStatus::Desconhecido,
                gpu_upload_suportado: false,
            },
            pasta_ok: false,
            pasta_msg: "Validando pasta…".to_owned(),
            motor_ok: false,
            dlss_msg: Err("verificando…".to_owned()),
            agility_msg: Err("verificando…".to_owned()),
            cache: CacheStatus::default(),
            saves_legados: Vec::new(),
            mods: Vec::new(),
            rodando: false,
            fundos: Vec::new(),
            icone: None,
            procurando_upd: false,
            upd_conferida: false,
            nova_versao: None,
            erro_upd: None,
        }
    }
}

#[derive(Clone)]
struct Tarefa {
    titulo: String,
    texto: String,
    fracao: Option<f32>,
    cancelavel: bool,
}

struct Comum {
    cfg: Mutex<Launcher>,
    foto: Mutex<Foto>,
    tarefa: Mutex<Option<Tarefa>>,
    avisos: Mutex<Vec<(bool, String)>>,
    refresh_foto: AtomicBool,
    /// Sobe a cada `foto` nova: a tela só copia a foto quando ela muda.
    versao_foto: AtomicU64,
    cancelar: AtomicBool,
    reiniciar: Mutex<Option<(PathBuf, String)>>,
}

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Estado {
    pub cfg: Launcher,
    pub foto: Foto,
    pub tel: LiveTelemetry,
    pub pagina: Pagina,
    pub wizard_ativo: bool,
    pub wizard_etapa: u8,
    pub subaba: u8,
    pub scroll: f32,
    pub scroll_max: f32,
    pub mouse: Option<(f32, f32)>,
    pub foco_ret: Option<Ret>,
    tarefa: Option<Tarefa>,
    alvos: Vec<Alvo>,
    foco: usize,
    teclado: bool,
    apertado: Option<Acao>,
    aviso: Option<(bool, String, Instant)>,
    escala: f32,
    hwnd: HWND,
    s: Arc<Comum>,
    icone_win: Option<(String, isize, isize)>,
    pad_slot: Option<u32>,
    pad_procurado: Option<Instant>,
    pad_botoes: u16,
    pad_repetiu: Instant,
    last_tel_poll: Instant,
    /// Quando a aba atual abriu (o conteúdo aparece num fade curto).
    aba_desde: Instant,
    /// Até quando redesenhar sem parar (transições).
    animar_ate: Instant,
    foto_vista: u64,
    pub relogio: Instant,
}

impl Estado {
    pub fn ocupado(&self) -> bool {
        self.tarefa.is_some()
    }

    pub fn hover_em(&self, r: &Ret) -> bool {
        self.mouse.is_some_and(|(mx, my)| r.contem(mx, my))
    }

    pub fn focado_em(&self, r: &Ret) -> bool {
        self.teclado && self.foco_ret == Some(*r)
    }

    fn avisar(&mut self, ok: bool, msg: impl Into<String>) {
        self.aviso = Some((ok, msg.into(), Instant::now()));
    }

    fn animar(&mut self, ms: u64) {
        self.animar_ate = self.animar_ate.max(Instant::now() + Duration::from_millis(ms));
    }

    fn trocar_tela(&mut self) {
        self.scroll = 0.0;
        self.foco = 0;
        self.aba_desde = Instant::now();
        self.animar(260);
    }

    fn salvar_cfg(&mut self) {
        let _ = self.cfg.save();
        let _ = larp_cfg::sincronizar_para_larp(&self.cfg);
        *trava(&self.s.cfg) = self.cfg.clone();
        self.s.refresh_foto.store(true, Ordering::Relaxed);
    }
}

enum Modal {
    Jogo,
    Motor,
    Pasta(Campo),
    Capa,
    PluginNeural,
    PacoteZip,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tecla {
    Cima,
    Baixo,
    Esquerda,
    Direita,
    Confirmar,
    Voltar,
    Proximo,
    Anterior,
    AbaAnterior,
    AbaSeguinte,
    JogarAtalho,
}

struct App {
    gfx: Gfx,
    est: Estado,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn com_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn escala(hwnd: HWND) -> f32 {
    // SAFETY: GetDpiForWindow lê apenas o DPI atual da janela.
    (unsafe { GetDpiForWindow(hwnd) }.max(96)) as f32 / 96.0
}

fn baixo16(v: isize) -> i32 {
    (v & 0xffff) as u16 as i16 as i32
}

fn alto16(v: isize) -> i32 {
    ((v >> 16) & 0xffff) as u16 as i16 as i32
}

pub fn run(mut cfg: Launcher, atualizado: Option<String>) {
    // SAFETY: DPI por monitor e COM STA nesta thread da UI.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    // Sincroniza eventuais alterações feitas no menu F10 dentro do jogo
    larp_cfg::importar_de_settings(&mut cfg);
    if cfg.game_dir.trim().is_empty()
        && let Some(det) = setup::descobrir_pasta_jogo()
    {
        cfg.game_dir = det.to_string_lossy().into_owned();
        let _ = cfg.save();
    }

    let pasta_ok = setup::validar_pasta_jogo(&cfg.game_dir).ok();
    let wizard_ativo = !cfg.wizard_done || !pasta_ok;

    let foto_inicial = fotografar(&cfg, false, None);
    let comum = Arc::new(Comum {
        cfg: Mutex::new(cfg.clone()),
        foto: Mutex::new(foto_inicial.clone()),
        tarefa: Mutex::new(None),
        avisos: Mutex::new(Vec::new()),
        refresh_foto: AtomicBool::new(true),
        versao_foto: AtomicU64::new(0),
        cancelar: AtomicBool::new(false),
        reiniciar: Mutex::new(None),
    });

    if let Some(v) = atualizado {
        trava(&comum.avisos).push((true, format!("Atualizado para a versão {v}.")));
    }

    vigiar(comum.clone());
    procurar_atualizacao_bg(comum.clone());

    // SAFETY: criação da janela Win32 principal.
    let hwnd = match unsafe { criar_janela() } {
        Ok(h) => h,
        Err(e) => return crate::message_box(&format!("A janela não abriu: {e}")),
    };
    let gfx = match Gfx::new(hwnd) {
        Ok(g) => g,
        Err(e) => return crate::message_box(&format!("Direct2D falhou ao iniciar: {e}")),
    };

    let now = Instant::now();
    let app = App {
        gfx,
        est: Estado {
            cfg,
            foto: foto_inicial,
            tel: LiveTelemetry::default(),
            pagina: Pagina::Inicio,
            wizard_ativo,
            wizard_etapa: 1,
            subaba: 0,
            scroll: 0.0,
            scroll_max: 0.0,
            mouse: None,
            foco_ret: None,
            tarefa: None,
            alvos: Vec::new(),
            foco: 0,
            teclado: false,
            apertado: None,
            aviso: None,
            escala: escala(hwnd),
            hwnd,
            s: comum,
            icone_win: None,
            pad_slot: None,
            pad_procurado: None,
            pad_botoes: 0,
            pad_repetiu: now,
            last_tel_poll: now - Duration::from_secs(5),
            aba_desde: now,
            animar_ate: now + Duration::from_millis(400),
            foto_vista: 0,
            relogio: now,
        },
    };
    APP.with(|a| *a.borrow_mut() = Some(app));

    // SAFETY: laço principal de mensagens até o fechamento da janela.
    unsafe {
        aparencia(hwnd);
        posicionar(hwnd);
        SetTimer(Some(hwnd), 1, 33, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with(|a| a.borrow_mut().take());
}

unsafe fn criar_janela() -> windows::core::Result<HWND> {
    // SAFETY: classe e janela nossas.
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let classe = w!("AconteseNvidia.v11.Janela");
        let h_icon_sm = LoadImageW(Some(inst.into()), PCWSTR(1 as _), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR)
            .ok()
            .map(|h| windows::Win32::UI::WindowsAndMessaging::HICON(h.0))
            .unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(janela),
            hInstance: inst,
            hIcon: LoadIconW(Some(inst), PCWSTR(1 as _))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default(),
            hIconSm: h_icon_sm,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: classe,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            classe,
            w!("AconteseNvidia"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            740,
            None,
            None,
            Some(inst),
            None,
        )
    }
}

unsafe fn aparencia(hwnd: HWND) {
    // SAFETY: atributos DWM para moldura escura e cantos arredondados.
    unsafe {
        let escuro: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const escuro).cast(), 4);
        let canto = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const canto).cast(), size_of_val(&canto) as u32);
        let margem = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margem);
    }
}

unsafe fn posicionar(hwnd: HWND) {
    // SAFETY: centraliza a janela no monitor de trabalho.
    unsafe {
        let e = escala(hwnd);
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let area = info.rcWork;
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let largura = ((1180.0 * e) as i32).min(aw - 40);
        let altura = ((740.0 * e) as i32).min(ah - 40);
        let x = area.left + (aw - largura) / 2;
        let y = area.top + (ah - altura) / 2;
        let _ = SetWindowPos(hwnd, None, x, y, largura, altura, SWP_NOZORDER | SWP_FRAMECHANGED);
    }
    com_app(|a| {
        a.est.escala = escala(hwnd);
        a.gfx.set_dpi(a.est.escala * 96.0);
    });
}

unsafe extern "system" fn janela(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: despacho padrão de mensagens Win32 para a nossa janela.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp.0 != 0 => {
                if IsZoomed(hwnd).as_bool() {
                    let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                    let dpi = GetDpiForWindow(hwnd);
                    let borda = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let r = &mut p.rgrc[0];
                    r.left += borda;
                    r.top += borda;
                    r.right -= borda;
                    r.bottom -= borda;
                }
                LRESULT(0)
            }
            WM_NCACTIVATE => DefWindowProcW(hwnd, msg, wp, LPARAM(-1)),
            WM_NCHITTEST => LRESULT(onde(hwnd, lp)),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                com_app(|a| a.pintar());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER => {
                let (teclas, sujo) = com_app(|a| a.tick()).unwrap_or_default();
                let mexeu = !teclas.is_empty();
                for t in teclas {
                    tecla(hwnd, t);
                }
                if sujo || mexeu {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_SIZE => {
                let (w, h) = (baixo16(lp.0) as u16 as u32, alto16(lp.0) as u16 as u32);
                com_app(|a| a.gfx.redimensionar(w, h));
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                com_app(|a| {
                    a.est.escala = escala(hwnd);
                    a.gfx.set_dpi(a.est.escala * 96.0);
                });
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let mm = &mut *(lp.0 as *mut MINMAXINFO);
                let e = escala(hwnd);
                mm.ptMinTrackSize = POINT { x: (960.0 * e) as i32, y: (620.0 * e) as i32 };
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let armar = com_app(|a| a.mover(baixo16(lp.0) as f32, alto16(lp.0) as f32)).unwrap_or(false);
                if armar {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                com_app(|a| a.est.mouse = None);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = alto16(wp.0 as isize) as f32 / 120.0;
                com_app(|a| {
                    a.est.scroll = (a.est.scroll - delta * 46.0).clamp(0.0, a.est.scroll_max);
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                com_app(|a| a.apertar(baixo16(lp.0) as f32, alto16(lp.0) as f32));
                SetCapture(hwnd);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                if let Some(Some(acao)) = com_app(|a| a.soltar_botao(baixo16(lp.0) as f32, alto16(lp.0) as f32)) {
                    agir(hwnd, acao);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_SETCURSOR if (lp.0 & 0xffff) == 1 => {
                let mao = com_app(|a| a.sobre_alvo()).unwrap_or(false);
                SetCursor(LoadCursorW(None, if mao { IDC_HAND } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_KEYDOWN => {
                let shift = GetKeyState(0x10) < 0;
                let t = match wp.0 as u16 {
                    0x74 => Some(Tecla::JogarAtalho), // F5
                    0x26 => Some(Tecla::Cima),
                    0x28 => Some(Tecla::Baixo),
                    0x25 => Some(Tecla::Esquerda),
                    0x27 => Some(Tecla::Direita),
                    0x0D | 0x20 => Some(Tecla::Confirmar),
                    0x1B | 0x08 => Some(Tecla::Voltar),
                    0x09 if shift => Some(Tecla::Anterior),
                    0x09 => Some(Tecla::Proximo),
                    0x21 | 0x51 => Some(Tecla::AbaAnterior),
                    0x22 | 0x45 => Some(Tecla::AbaSeguinte),
                    _ => None,
                };
                if let Some(t) = t {
                    tecla(hwnd, t);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let ocupado = com_app(|a| a.est.ocupado()).unwrap_or(false);
                if ocupado {
                    let r = MessageBoxW(
                        Some(hwnd),
                        w!("Há uma tarefa em andamento. Deseja realmente fechar agora?"),
                        w!("AconteseNvidia"),
                        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                    );
                    if r != IDYES {
                        return LRESULT(0);
                    }
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn onde(hwnd: HWND, lp: LPARAM) -> isize {
    // SAFETY: consulta retângulo cliente e bordas da janela.
    unsafe {
        let mut p = POINT { x: baixo16(lp.0), y: alto16(lp.0) };
        let _ = ScreenToClient(hwnd, &mut p);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let e = escala(hwnd);
        if !IsZoomed(hwnd).as_bool() {
            let borda = (6.0 * e) as i32;
            let (esq, dir, cima, baixo) = (p.x < borda, p.x >= rc.right - borda, p.y < borda, p.y >= rc.bottom - borda);
            let ht = match (esq, dir, cima, baixo) {
                (true, _, true, _) => 13,
                (_, true, true, _) => 14,
                (true, _, _, true) => 16,
                (_, true, _, true) => 17,
                (true, _, _, _) => 10,
                (_, true, _, _) => 11,
                (_, _, true, _) => 12,
                (_, _, _, true) => 15,
                _ => 0,
            };
            if ht != 0 {
                return ht;
            }
        }
        let (x, y) = (p.x as f32 / e, p.y as f32 / e);
        let em_botao = com_app(|a| a.est.alvos.iter().any(|al| al.r.contem(x, y))).unwrap_or(true);
        if y < TOPO && !em_botao { 2 } else { 1 }
    }
}

fn agir(hwnd: HWND, acao: Acao) {
    if let Some(Some(m)) = com_app(|a| a.executar(acao)) {
        modal(hwnd, m);
    }
}

fn tecla(hwnd: HWND, t: Tecla) {
    if let Some(Some(acao)) = com_app(|a| a.navegar(t)) {
        agir(hwnd, acao);
    }
}

fn modal(hwnd: HWND, m: Modal) {
    let dono = hwnd.0 as isize;
    match m {
        Modal::Jogo => {
            if let Some(pasta) = dialog::pick_folder(dono, "Escolha a pasta do jogo (com game_scarlett_master.exe e data\\ttdb)") {
                com_app(|a| {
                    a.est.cfg.game_dir = pasta;
                    a.est.salvar_cfg();
                    let st = setup::validar_pasta_jogo(&a.est.cfg.game_dir);
                    a.est.avisar(st.ok(), st.mensagem());
                });
            }
        }
        Modal::Motor => {
            if let Some(arq) = dialog::pick_file(dono, "Escolha o executável do motor (larp.exe)", "Executáveis", "*.exe") {
                com_app(|a| {
                    a.est.cfg.engine = arq;
                    a.est.salvar_cfg();
                    a.est.avisar(true, "Caminho do motor LARP atualizado.");
                });
            }
        }
        Modal::Pasta(campo) => {
            if let Some(pasta) = dialog::pick_folder(dono, "Escolha a pasta") {
                com_app(|a| {
                    match campo {
                        Campo::Dados => a.est.cfg.data_dir = pasta,
                        Campo::Cache => a.est.cfg.cache_dir = pasta,
                        Campo::Logs => a.est.cfg.logs_dir = pasta,
                    }
                    a.est.salvar_cfg();
                    a.est.avisar(true, "Pasta salva.");
                });
            }
        }
        Modal::Capa => {
            if let Some(arq) = dialog::pick_file(dono, "Escolha uma imagem PNG ou JPG para capa", "Imagens", "*.png;*.jpg;*.jpeg") {
                com_app(|a| {
                    a.est.cfg.capa = arq;
                    a.est.salvar_cfg();
                    a.est.avisar(true, "Imagem de fundo atualizada.");
                });
            }
        }
        Modal::PluginNeural => {
            if let Some(pasta) = dialog::pick_folder(dono, "Escolha a pasta do plugin neural (DittoSR / futuro ANR)") {
                com_app(|a| {
                    a.est.cfg.neural_plugin_path = pasta;
                    a.est.salvar_cfg();
                    a.est.avisar(true, "Slot de plugin neural atualizado.");
                });
            }
        }
        Modal::PacoteZip => {
            if let Some(zip) = dialog::pick_file(dono, "Escolha o AconteseNvidia-vX.Y.Z.zip (com .sig ao lado)", "Pacotes", "*.zip") {
                com_app(|a| {
                    iniciar_instalar_arquivo(a.est.s.clone(), a.est.cfg.clone(), PathBuf::from(zip));
                });
            }
        }
    }
}

impl App {
    /// Uma volta do relógio (a cada 33 ms): volta as teclas do controle e se a tela precisa ser redesenhada.
    fn tick(&mut self) -> (Vec<Tecla>, bool) {
        let mut sujo = false;
        // A foto de background só é copiada quando muda.
        let versao = self.est.s.versao_foto.load(Ordering::Relaxed);
        let copia = if versao != self.est.foto_vista { self.est.s.foto.try_lock().ok().map(|g| g.clone()) } else { None };
        if let Some(foto) = copia {
            let acabou_de_fechar = self.est.foto.rodando && !foto.rodando;
            self.est.foto = foto;
            self.est.foto_vista = versao;
            self.aplicar_icone_janela();
            if acabou_de_fechar {
                larp_cfg::importar_de_settings(&mut self.est.cfg);
                let _ = self.est.cfg.save();
                *trava(&self.est.s.cfg) = self.est.cfg.clone();
            }
            sujo = true;
        }
        if let Ok(g) = self.est.s.tarefa.try_lock() {
            let nova = g.clone();
            drop(g);
            sujo |= nova.is_some() || self.est.tarefa.is_some();
            self.est.tarefa = nova;
        }
        let novo_aviso = self.est.s.avisos.try_lock().ok().and_then(|mut av| av.pop());
        if let Some((ok, msg)) = novo_aviso {
            self.est.avisar(ok, msg);
        }
        if let Ok(mut rei) = self.est.s.reiniciar.try_lock()
            && let Some((exe, tag)) = rei.take()
        {
            let _ = std::process::Command::new(exe).args(["--atualizado", &tag]).spawn();
            // SAFETY: fecha este launcher antigo para o novo assumir.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(self.est.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }

        // Poll de telemetria a cada ~450 ms
        if self.est.last_tel_poll.elapsed() >= Duration::from_millis(450) {
            self.est.last_tel_poll = Instant::now();
            let antes = (self.est.tel.samples.len(), self.est.tel.latest().map(|s| s.uptime_ms), self.est.tel.log_alerts.len());
            let logs = self.est.cfg.logs_path();
            self.est.tel.poll(&logs.join("telemetry.jsonl"), &logs.join("play.log"));
            let depois = (self.est.tel.samples.len(), self.est.tel.latest().map(|s| s.uptime_ms), self.est.tel.log_alerts.len());
            sujo |= antes != depois;
        }

        // O aviso aparece e some com fade; expira após 5 s.
        if let Some((_, _, quando)) = &self.est.aviso {
            sujo = true;
            if quando.elapsed() >= Duration::from_secs(5) {
                self.est.aviso = None;
            }
        }

        self.gfx.definir_fundos(&self.est.foto.fundos);
        sujo |= self.gfx.tick_fundos();
        sujo |= Instant::now() < self.est.animar_ate;

        (self.ler_pad(), sujo)
    }

    fn aplicar_icone_janela(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::{ICON_BIG, ICON_SMALL, WM_SETICON};
        if self.est.icone_win.is_some() {
            return;
        }
        // SAFETY: garante os ícones 32x32 e 16x16 do recurso embutido `1` ("AN") na janela.
        unsafe {
            let Ok(inst) = GetModuleHandleW(None) else { return };
            let inst_h: HINSTANCE = inst.into();
            let big = LoadImageW(Some(inst_h), PCWSTR(1 as _), IMAGE_ICON, 32, 32, LR_DEFAULTCOLOR)
                .map(|h| h.0 as isize)
                .unwrap_or(0);
            let small = LoadImageW(Some(inst_h), PCWSTR(1 as _), IMAGE_ICON, 16, 16, LR_DEFAULTCOLOR)
                .map(|h| h.0 as isize)
                .unwrap_or(0);
            if big != 0 {
                SendMessageW(self.est.hwnd, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(big)));
            }
            if small != 0 {
                SendMessageW(self.est.hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(small)));
            }
            self.est.icone_win = Some(("embedded".to_owned(), big, small));
        }
    }

    fn ler_pad(&mut self) -> Vec<Tecla> {
        let mut out = Vec::new();
        let agora = Instant::now();
        if self.est.pad_slot.is_none()
            && self.est.pad_procurado.is_none_or(|p| agora.duration_since(p) >= Duration::from_secs(2))
        {
            self.est.pad_procurado = Some(agora);
            for slot in 0..4 {
                let mut st = XINPUT_STATE::default();
                // SAFETY: struct válida.
                if unsafe { XInputGetState(slot, &mut st) } == 0 {
                    self.est.pad_slot = Some(slot);
                    break;
                }
            }
        }
        let Some(slot) = self.est.pad_slot else { return out };
        let mut st = XINPUT_STATE::default();
        // SAFETY: struct válida.
        if unsafe { XInputGetState(slot, &mut st) } != 0 {
            self.est.pad_slot = None;
            self.est.pad_botoes = 0;
            return out;
        }
        let b = st.Gamepad.wButtons.0;
        let pressed = b & !self.est.pad_botoes;
        self.est.pad_botoes = b;
        for (bit, t) in [
            (0x0001u16, Tecla::Cima),
            (0x0002, Tecla::Baixo),
            (0x0004, Tecla::Esquerda),
            (0x0008, Tecla::Direita),
            (0x1000, Tecla::Confirmar), // A
            (0x2000, Tecla::Voltar),    // B
            (0x0100, Tecla::AbaAnterior), // LB
            (0x0200, Tecla::AbaSeguinte), // RB
        ] {
            if pressed & bit != 0 {
                out.push(t);
            }
        }
        out
    }

    fn mover(&mut self, px: f32, py: f32) -> bool {
        let fora = self.est.mouse.is_none();
        self.est.mouse = Some((px / self.est.escala, py / self.est.escala));
        self.est.teclado = false;
        fora
    }

    fn apertar(&mut self, px: f32, py: f32) {
        let (x, y) = (px / self.est.escala, py / self.est.escala);
        self.est.mouse = Some((x, y));
        self.est.apertado = self.est.alvos.iter().rev().find(|a| a.r.contem(x, y)).map(|a| a.acao.clone());
    }

    fn soltar_botao(&mut self, px: f32, py: f32) -> Option<Acao> {
        let (x, y) = (px / self.est.escala, py / self.est.escala);
        let ap = self.est.apertado.take()?;
        let sobre = self.est.alvos.iter().rev().find(|a| a.r.contem(x, y)).map(|a| &a.acao);
        (sobre == Some(&ap)).then_some(ap)
    }

    fn sobre_alvo(&self) -> bool {
        self.est.mouse.is_some_and(|(x, y)| self.est.alvos.iter().any(|a| a.r.contem(x, y)))
    }

    fn navegar(&mut self, t: Tecla) -> Option<Acao> {
        if t == Tecla::JogarAtalho {
            return Some(Acao::Jogar);
        }
        self.est.teclado = true;
        let focaveis: Vec<usize> = self
            .est
            .alvos
            .iter()
            .enumerate()
            .filter(|(_, a)| a.focavel)
            .map(|(i, _)| i)
            .collect();
        match t {
            Tecla::AbaAnterior | Tecla::AbaSeguinte if !self.est.wizard_ativo => {
                let idx = Pagina::ALL.iter().position(|(p, _, _)| *p == self.est.pagina).unwrap_or(0);
                let next = if t == Tecla::AbaSeguinte {
                    (idx + 1) % Pagina::ALL.len()
                } else {
                    (idx + Pagina::ALL.len() - 1) % Pagina::ALL.len()
                };
                return Some(Acao::Aba(Pagina::ALL[next].0));
            }
            Tecla::Cima | Tecla::Anterior if !focaveis.is_empty() => {
                let pos = focaveis.iter().position(|&i| i == self.est.foco).unwrap_or(0);
                self.est.foco = focaveis[(pos + focaveis.len() - 1) % focaveis.len()];
            }
            Tecla::Baixo | Tecla::Proximo if !focaveis.is_empty() => {
                let pos = focaveis.iter().position(|&i| i == self.est.foco).unwrap_or(0);
                self.est.foco = focaveis[(pos + 1) % focaveis.len()];
            }
            Tecla::Esquerda | Tecla::Direita => {
                if let Some(a) = self.est.alvos.get(self.est.foco)
                    && let Acao::CiclarOpcao { chave, .. } = a.acao
                {
                    let passo = if t == Tecla::Direita { 1 } else { -1 };
                    return Some(Acao::CiclarOpcao { chave, passo });
                }
            }
            Tecla::Confirmar => {
                if let Some(a) = self.est.alvos.get(self.est.foco) {
                    return Some(a.acao.clone());
                }
            }
            Tecla::Voltar if self.est.wizard_ativo => {
                if self.est.wizard_etapa > 1 {
                    return Some(Acao::WizardPasso(self.est.wizard_etapa - 1));
                }
                return Some(Acao::WizardPular);
            }
            _ => {}
        }
        self.est.foco_ret = self.est.alvos.get(self.est.foco).map(|a| a.r);
        None
    }

    fn executar(&mut self, acao: Acao) -> Option<Modal> {
        match acao {
            Acao::Minimizar => {
                // SAFETY: minimiza nossa janela.
                unsafe { windows::Win32::UI::WindowsAndMessaging::SendMessageW(self.est.hwnd, WM_SYSCOMMAND, Some(WPARAM(SC_MINIMIZE as usize)), Some(LPARAM(0))) };
            }
            Acao::Fechar => {
                // SAFETY: fecha nossa janela.
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(self.est.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            Acao::Maximizar => {
                use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MAXIMIZE, SC_RESTORE};
                // Pela fila de mensagens: o WM_SIZE que vem em seguida precisa do App livre para redimensionar o desenho.
                // SAFETY: maximiza ou restaura nossa janela.
                unsafe {
                    let cmd = if IsZoomed(self.est.hwnd).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                    let _ = PostMessageW(Some(self.est.hwnd), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
                }
            }
            Acao::Aba(p) => {
                if self.est.wizard_ativo || self.est.pagina != p {
                    self.est.subaba = 0;
                    self.est.trocar_tela();
                }
                self.est.wizard_ativo = false;
                self.est.pagina = p;
            }
            Acao::SubAba(n) => {
                if self.est.subaba != n {
                    self.est.subaba = n;
                    self.est.trocar_tela();
                }
            }
            Acao::AbaSub(p, n) => {
                if self.est.wizard_ativo || self.est.pagina != p || self.est.subaba != n {
                    self.est.trocar_tela();
                }
                self.est.wizard_ativo = false;
                self.est.pagina = p;
                self.est.subaba = n;
            }
            Acao::AbrirLink(url) => abrir_externo(&url),
            Acao::AbrirWizard(etapa) => {
                self.est.wizard_ativo = true;
                self.est.wizard_etapa = etapa.clamp(1, 5);
                self.est.trocar_tela();
            }
            Acao::WizardPasso(etapa) => {
                self.est.wizard_etapa = etapa.clamp(1, 5);
                self.est.trocar_tela();
            }
            Acao::WizardPular => {
                self.est.wizard_ativo = false;
                self.est.cfg.wizard_done = true;
                self.est.salvar_cfg();
                self.est.trocar_tela();
            }
            Acao::WizardConcluir(jogar_agora) => {
                self.est.trocar_tela();
                self.est.wizard_ativo = false;
                self.est.cfg.wizard_done = true;
                self.est.salvar_cfg();
                if jogar_agora {
                    return self.executar(Acao::Jogar);
                }
            }
            Acao::Jogar => {
                if self.est.ocupado() {
                    self.est.avisar(false, "Aguarde a tarefa atual terminar.");
                    return None;
                }
                self.est.tel.reset();
                match launch::play(&self.est.cfg) {
                    Ok(msg) => {
                        self.est.avisar(true, msg);
                        self.est.s.refresh_foto.store(true, Ordering::Relaxed);
                    }
                    Err(e) => self.est.avisar(false, e),
                }
            }
            Acao::DetectarJogo => {
                if let Some(pasta) = setup::descobrir_pasta_jogo() {
                    self.est.cfg.game_dir = pasta.to_string_lossy().into_owned();
                    self.est.salvar_cfg();
                    self.est.avisar(true, format!("Jogo detectado em {}", self.est.cfg.game_dir));
                } else {
                    self.est.avisar(false, "Não achei automaticamente. Clique em Escolher Pasta do Jogo.");
                }
            }
            Acao::EscolherJogo => return Some(Modal::Jogo),
            Acao::EscolherMotor => return Some(Modal::Motor),
            Acao::EscolherPasta(c) => return Some(Modal::Pasta(c)),
            Acao::EscolherCapa => return Some(Modal::Capa),
            Acao::EscolherPluginNeural => return Some(Modal::PluginNeural),
            Acao::InstalarDeArquivo => return Some(Modal::PacoteZip),
            Acao::AplicarPerfil(p) => {
                profiles::aplicar(&mut self.est.cfg, p, Some(&self.est.foto.hw));
                self.est.salvar_cfg();
                self.est.avisar(true, format!("Perfil \"{}\" aplicado.", p.titulo()));
            }
            Acao::CorrigirTudo => iniciar_corrigir_tudo(self.est.s.clone(), self.est.cfg.clone(), self.est.foto.hw.clone()),
            Acao::BaixarNvidia => iniciar_baixar_nvidia(self.est.s.clone(), self.est.cfg.clone()),
            Acao::BaixarAgility => iniciar_baixar_agility(self.est.s.clone(), self.est.cfg.clone()),
            Acao::AplicarNvProfile(mb) => iniciar_nv_profile(self.est.s.clone(), self.est.cfg.clone(), mb),
            Acao::BaixarMotor => iniciar_baixar_motor(self.est.s.clone(), self.est.cfg.clone()),
            Acao::PreloadShaders => iniciar_preload(self.est.s.clone(), self.est.cfg.clone()),
            Acao::CancelarTarefa => {
                self.est.s.cancelar.store(true, Ordering::Relaxed);
            }
            Acao::MigrarSaves(idx) => {
                if let Some(src) = self.est.foto.saves_legados.get(idx).cloned() {
                    iniciar_migrar_saves(self.est.s.clone(), src.origem, self.est.cfg.data_path());
                }
            }
            Acao::CiclarOpcao { chave, passo } => {
                opcoes::ciclar(&mut self.est.cfg, chave, passo);
                self.est.cfg.perfil = "custom".to_owned();
                self.est.salvar_cfg();
            }
            Acao::DefinirOpcao { chave, valor } => {
                if opcoes::atual(&self.est.cfg, chave) != valor {
                    opcoes::definir(&mut self.est.cfg, chave, valor);
                    self.est.cfg.perfil = "custom".to_owned();
                    self.est.salvar_cfg();
                }
            }
            Acao::ToggleBool { chave } => {
                toggle_bool(&mut self.est.cfg, chave);
                self.est.salvar_cfg();
            }
            Acao::ResetarExtrasJogo => {
                self.est.cfg.game_extras.clear();
                self.est.salvar_cfg();
                self.est.avisar(true, "Opções de qualidade do jogo restauradas para o padrão.");
            }
            Acao::CriarControlsIni => {
                match larp_cfg::gravar_controls_bind(&self.est.cfg, "sensitivity", &format!("{:.2}", self.est.cfg.mouse_sens)) {
                    Ok(()) => self.est.avisar(true, format!("controls.ini salvo em {}", larp_cfg::controls_ini_path(&self.est.cfg).display())),
                    Err(e) => self.est.avisar(false, e),
                }
            }
            Acao::AbrirControlsIni => {
                let p = larp_cfg::controls_ini_path(&self.est.cfg);
                if !p.is_file() {
                    let _ = larp_cfg::gravar_controls_bind(&self.est.cfg, "sensitivity", "1.0");
                }
                abrir_externo(&p.to_string_lossy());
            }
            Acao::AlternarMod(idx) => {
                if let Some(item) = self.est.foto.mods.get(idx).cloned() {
                    match mods::alternar(&item) {
                        Ok(()) => {
                            self.est.s.refresh_foto.store(true, Ordering::Relaxed);
                            self.est.avisar(true, format!("Mod {} atualizado.", item.nome));
                        }
                        Err(e) => self.est.avisar(false, e),
                    }
                }
            }
            Acao::RecarregarMods => {
                self.est.s.refresh_foto.store(true, Ordering::Relaxed);
                self.est.avisar(true, "Lista de mods atualizada.");
            }
            Acao::TrocarFundo => {
                if !self.gfx.proximo_fundo() {
                    self.est.avisar(false, "Só há uma imagem de fundo. Coloque mais na pasta fundos\\ para alternar.");
                }
            }
            Acao::UsarArteDoJogo => {
                self.est.cfg.capa.clear();
                self.est.salvar_cfg();
                self.est.avisar(true, "Fundo de volta para a arte do jogo.");
            }
            Acao::VerificarDeNovo => {
                self.est.s.refresh_foto.store(true, Ordering::Relaxed);
                self.est.avisar(true, "Verificando tudo de novo…");
            }
            Acao::AbrirPasta(p) => {
                let _ = std::fs::create_dir_all(&p);
                abrir_externo(&p);
            }
            Acao::CopiarMultiAi => {
                let txt = self.est.tel.resumo_multi_ia();
                if copiar_clipboard(self.est.hwnd, &txt) {
                    self.est.avisar(true, "Resumo Multi-IA copiado para a área de transferência!");
                } else {
                    self.est.avisar(false, "Não consegui copiar para a área de transferência.");
                }
            }
            Acao::ExportarZipLogs => iniciar_zip_logs(self.est.s.clone(), self.est.cfg.clone()),
            Acao::AbrirPlayLog => {
                let p = self.est.cfg.logs_path().join("play.log");
                if p.is_file() {
                    abrir_externo(&p.to_string_lossy());
                } else {
                    abrir_externo(&self.est.cfg.logs_path().to_string_lossy());
                }
            }
            Acao::ProcurarAtualizacao => {
                procurar_atualizacao_bg(self.est.s.clone());
                self.est.avisar(true, "Consultando Releases no GitHub…");
            }
            Acao::InstalarAtualizacao => {
                if let Some(v) = self.est.foto.nova_versao.clone() {
                    iniciar_instalar_atualizacao(self.est.s.clone(), v, self.est.cfg.engine_path());
                }
            }
            Acao::CriarAtalhos => {
                let exe = std::env::current_exe().unwrap_or_else(|_| config::exe_dir().join("AconteseNvidia.exe"));
                let _ = &self.est.foto.icone;
                match icone::criar_atalhos(&exe, None) {
                    Ok(_) => self.est.avisar(true, "Atalhos criados na Área de Trabalho e Menu Iniciar!"),
                    Err(e) => self.est.avisar(false, e),
                }
            }
            Acao::AbrirGuia => {
                let guia = config::exe_dir().join("docs").join("primeiros-passos.md");
                if guia.is_file() {
                    abrir_externo(&guia.to_string_lossy());
                } else {
                    self.est.wizard_ativo = true;
                    self.est.wizard_etapa = 1;
                }
            }
        }
        None
    }

    fn pintar(&mut self) {
        if !self.gfx.comecar(theme::FUNDO) {
            return;
        }
        let (w, h) = self.gfx.tamanho();
        let janela = Ret::new(0.0, 0.0, w, h);
        self.est.alvos.clear();
        let heroi = !self.est.wizard_ativo && self.est.pagina == Pagina::Inicio;
        let enq = if heroi { Enquadra::Heroi } else { Enquadra::Centro };

        // Fundo: a arte nítida na tela inicial; desfocada e escurecida nas outras.
        if heroi {
            self.gfx.fundo(janela, janela, enq, false, 1.0);
            self.gfx.degrade(
                "veu_esquerda",
                &[(0.0, theme::FUNDO.a(0.97)), (0.3, theme::FUNDO.a(0.84)), (0.56, theme::FUNDO.a(0.3)), (0.78, theme::FUNDO.a(0.06)), (1.0, theme::FUNDO.a(0.0))],
                janela,
                0.0,
                (0.0, 0.0),
                (w, 0.0),
            );
            let baixo = Ret::new(0.0, h * 0.5, w, h * 0.5);
            self.gfx.degrade(
                "veu_baixo",
                &[(0.0, theme::FUNDO.a(0.0)), (0.45, theme::FUNDO.a(0.6)), (1.0, theme::FUNDO.a(0.97))],
                baixo,
                0.0,
                (0.0, baixo.y),
                (0.0, h),
            );
            // Uma sombra no alto, para os botões da janela aparecerem sobre a arte clara.
            let topo = Ret::new(SIDEBAR_W, 0.0, w - SIDEBAR_W, 84.0);
            self.gfx.degrade("veu_topo", &[(0.0, theme::FUNDO.a(0.62)), (1.0, theme::FUNDO.a(0.0))], topo, 0.0, (0.0, 0.0), (0.0, topo.baixo()));
        } else {
            self.gfx.fundo(janela, janela, enq, true, 1.0);
            self.gfx.degrade(
                "veu_paginas",
                &[(0.0, theme::FUNDO.a(0.5)), (1.0, theme::FUNDO.a(0.82))],
                janela,
                0.0,
                (0.0, 0.0),
                (0.0, h),
            );
        }

        // Botões da janela (os primeiros alvos: continuam valendo por cima de uma tarefa em andamento).
        // SAFETY: só consulta se a janela está maximizada.
        let maxi = unsafe { IsZoomed(self.est.hwnd) }.as_bool();
        let botoes = [
            (ic::MIN, Acao::Minimizar),
            (if maxi { ic::RESTAURAR } else { ic::MAX }, Acao::Maximizar),
            (ic::FECHAR, Acao::Fechar),
        ];
        let mut bx = w - 4.0 - 46.0 * 3.0;
        if heroi {
            // Na arte nítida os botões ganham uma base escura, para não sumirem em cima de partes claras.
            self.gfx.arredondado(Ret::new(bx - 6.0, -12.0, 46.0 * 3.0 + 10.0, 46.0), 12.0, theme::FUNDO.a(0.55));
        }
        for (icone, acao) in botoes {
            let r = Ret::new(bx, 0.0, 46.0, 34.0);
            let hover = self.est.hover_em(&r);
            let fechar = acao == Acao::Fechar;
            if hover {
                self.gfx.retangulo(r, if fechar { Cor::hex(0xE81123) } else { Cor(1.0, 1.0, 1.0, 0.09) });
            }
            self.gfx.texto_meio(icone, Estilo::IconeP, r, Alinha::Centro, if hover { theme::TEXTO } else { theme::TEXTO_DIM });
            self.est.alvos.push(Alvo { r, acao, focavel: false });
            bx += 46.0;
        }
        let n_janela = self.est.alvos.len();

        // Barra lateral de vidro.
        let sb = Ret::new(0.0, 0.0, SIDEBAR_W, h);
        if heroi {
            self.gfx.vidro(janela, sb, 0.0, enq);
        }
        self.gfx.retangulo(sb, theme::LATERAL);
        self.gfx.linha(SIDEBAR_W - 0.5, 0.0, SIDEBAR_W - 0.5, h, theme::BORDA, 1.0);

        self.gfx.logo_marca(Ret::new(14.0, 14.0, 50.0, 48.0));
        self.gfx.texto("ACONTESE", Estilo::Marca, Ret::new(70.0, 20.0, SIDEBAR_W - 80.0, 22.0), Alinha::Esq, theme::TEXTO);
        self.gfx.texto(
            &format!("NVIDIA · v{}", atualizar::versao_atual()),
            Estilo::Pequeno,
            Ret::new(70.0, 43.0, SIDEBAR_W - 80.0, 18.0),
            Alinha::Esq,
            Cor::hex(0x76B900),
        );

        let mut ny = 88.0;
        for (pag, nome, icone) in Pagina::ALL {
            let r = Ret::new(14.0, ny, SIDEBAR_W - 28.0, 42.0);
            let ativa = !self.est.wizard_ativo && self.est.pagina == pag;
            let hover = self.est.hover_em(&r);
            if ativa {
                self.gfx.degrade(
                    "nav_ativa",
                    &[(0.0, theme::ROSA.a(0.26)), (1.0, theme::LARANJA.a(0.05))],
                    r,
                    10.0,
                    (r.x, r.y),
                    (r.direita(), r.y),
                );
                let barra = Ret::new(r.x, r.y + 10.0, 3.0, r.h - 20.0);
                self.gfx.degrade("nav_barra", &[(0.0, theme::ROSA), (1.0, theme::LARANJA)], barra, 1.5, (0.0, barra.y), (0.0, barra.baixo()));
            } else if hover {
                self.gfx.arredondado(r, 10.0, theme::REALCE);
            }
            if self.est.focado_em(&r) {
                theme::foco(&self.gfx, r, 10.0);
            }
            let cor_ic = if ativa { theme::ROSA } else if hover { theme::TEXTO } else { theme::TEXTO_DIM };
            self.gfx.texto_meio(icone, Estilo::Icone, Ret::new(r.x + 12.0, r.y, 24.0, r.h), Alinha::Centro, cor_ic);
            self.gfx.texto_meio(
                nome,
                Estilo::Aba,
                Ret::new(r.x + 46.0, r.y, r.w - 52.0, r.h),
                Alinha::Esq,
                if ativa || hover { theme::TEXTO } else { theme::TEXTO_DIM },
            );
            self.est.alvos.push(Alvo { r, acao: Acao::Aba(pag), focavel: true });
            ny += 46.0;
        }

        // Pé da barra: o horizonte de Leonida (desenhado, não vem do jogo), o atalho para os
        // primeiros passos e a versão alinhada com a barra inferior. A placa foi para a barra inferior.
        let pe = Ret::new(0.0, h - 150.0, SIDEBAR_W - 1.0, 150.0);
        self.gfx.horizonte(pe, 0.6);
        let r_wiz = Ret::new(14.0, pe.y - 42.0, SIDEBAR_W - 28.0, 34.0);
        theme::botao(
            &self.gfx,
            r_wiz,
            ic::AJUDA,
            "Primeiros passos",
            if self.est.wizard_ativo { EstiloBotao::Destaque } else { EstiloBotao::Fantasma },
            self.est.hover_em(&r_wiz),
            false,
        );
        if self.est.focado_em(&r_wiz) {
            theme::foco(&self.gfx, r_wiz, 8.0);
        }
        self.est.alvos.push(Alvo { r: r_wiz, acao: Acao::AbrirWizard(1), focavel: true });

        let ver = format!("v{}", atualizar::versao_atual());
        let (st_txt, st_cor) = if self.est.foto.nova_versao.is_some() {
            ("atualização disponível", theme::AMARELO)
        } else if self.est.foto.upd_conferida && self.est.foto.erro_upd.is_none() {
            ("atualizado", theme::VERDE)
        } else {
            ("", theme::TEXTO_SUAVE)
        };
        let linha_ver = Ret::new(18.0, h - 35.0, SIDEBAR_W - 36.0, 18.0);
        let (vw, _) = self.gfx.texto(&ver, Estilo::FortePequeno, linha_ver, Alinha::Esq, theme::TEXTO_DIM);
        if !st_txt.is_empty() {
            let pr = Ret::new(linha_ver.x + vw + 10.0, linha_ver.y + 6.0, 6.0, 6.0);
            self.gfx.arredondado(pr, 3.0, st_cor);
            self.gfx.texto(st_txt, Estilo::Pequeno, Ret::new(pr.direita() + 6.0, linha_ver.y + 1.0, linha_ver.direita() - pr.direita() - 6.0, 18.0), Alinha::Esq, st_cor);
        }

        // Conteúdo (com um fade curto ao trocar de tela). Fora do assistente, o pé da janela é da
        // barra inferior fixa: ela fica fora do fade e os alvos dela vêm depois dos da tela (foco).
        let main_area = Ret::new(SIDEBAR_W, 0.0, w - SIDEBAR_W, h);
        let barra_h = if self.est.wizard_ativo { 0.0 } else { telas::ALTURA_BARRA };
        let conteudo = Ret::new(main_area.x, 0.0, main_area.w, h - barra_h);
        let t = (self.est.aba_desde.elapsed().as_secs_f32() / 0.22).clamp(0.0, 1.0);
        let fade = 1.0 - (1.0 - t) * (1.0 - t);
        let em_camada = fade < 0.999 && self.gfx.camada(main_area, fade);
        let mut alvos_conteudo = Vec::new();
        if self.est.wizard_ativo {
            wizard::desenhar(&self.gfx, janela, main_area, &self.est, &mut alvos_conteudo);
        } else {
            telas::desenhar(&self.gfx, janela, conteudo, &mut self.est, &mut alvos_conteudo);
        }
        if em_camada {
            self.gfx.fim_camada();
        }
        if !self.est.wizard_ativo {
            let barra = Ret::new(main_area.x, h - barra_h, main_area.w, barra_h);
            telas::barra_inferior(&self.gfx, janela, barra, &self.est, &mut alvos_conteudo, heroi);
        }
        self.est.alvos.extend(alvos_conteudo);

        // Aviso no canto inferior direito (acima da barra inferior), com fade na entrada e na saída.
        if let Some((ok, ref msg, quando)) = self.est.aviso {
            let el = quando.elapsed().as_secs_f32();
            let alfa = (el / 0.18).min(1.0).min(((5.0 - el) / 0.45).max(0.0));
            let tw = (w - SIDEBAR_W - 48.0).clamp(240.0, 440.0);
            let th = (self.gfx.altura_paragrafo(msg, Estilo::FortePequeno, tw - 70.0) + 30.0).max(58.0);
            let r = Ret::new(w - 24.0 - tw, h - 24.0 - th - barra_h, tw, th);
            if self.gfx.camada(janela, alfa) {
                theme::aviso(&self.gfx, r, ok, msg);
                self.gfx.fim_camada();
            }
        }

        // Tarefa em andamento: o fundo desfocado por cima de tudo e o progresso no meio.
        if let Some(ref tar) = self.est.tarefa {
            self.gfx.fundo(janela, janela, Enquadra::Centro, true, 0.94);
            self.gfx.retangulo(janela, theme::FUNDO.a(0.6));
            let mw = 560.0f32.min(w - 40.0);
            let mh = 214.0;
            let mr = Ret::new((w - mw) * 0.5, (h - mh) * 0.5, mw, mh);
            theme::painel(&self.gfx, mr, 18.0);
            self.gfx.arredondado(mr, 18.0, theme::FUNDO.a(0.35));
            let ic_r = Ret::new(mr.x + 28.0, mr.y + 26.0, 40.0, 40.0);
            self.gfx.degrade("tarefa_icone", &theme::POR_DO_SOL, ic_r, 12.0, (ic_r.x, ic_r.y), (ic_r.direita(), ic_r.baixo()));
            self.gfx.texto_meio(ic::SYNC, Estilo::Icone, ic_r, Alinha::Centro, theme::ESCURO);
            self.gfx.texto(&tar.titulo, Estilo::Forte, Ret::new(mr.x + 84.0, mr.y + 26.0, mr.w - 112.0, 22.0), Alinha::Esq, theme::TEXTO);
            self.gfx.paragrafo(&tar.texto, Estilo::Corpo, Ret::new(mr.x + 84.0, mr.y + 50.0, mr.w - 112.0, 40.0), theme::TEXTO_DIM);
            let barra = Ret::new(mr.x + 28.0, mr.y + 116.0, mr.w - 56.0, 10.0);
            theme::barra_progresso(&self.gfx, barra, tar.fracao, self.est.relogio.elapsed().as_secs_f32());
            if let Some(f) = tar.fracao {
                self.gfx.texto(
                    &format!("{:.0}%", f.clamp(0.0, 1.0) * 100.0),
                    Estilo::FortePequeno,
                    Ret::new(barra.direita() - 60.0, barra.y - 22.0, 60.0, 18.0),
                    Alinha::Dir,
                    theme::TEXTO_DIM,
                );
            }
            self.est.alvos.truncate(n_janela);
            if tar.cancelavel {
                let rc = Ret::new(mr.direita() - 160.0, mr.baixo() - 56.0, 132.0, 36.0);
                theme::botao(&self.gfx, rc, ic::CANCELAR, "Cancelar", EstiloBotao::Secundario, self.est.hover_em(&rc), false);
                if self.est.focado_em(&rc) {
                    theme::foco(&self.gfx, rc, 9.0);
                }
                self.est.alvos.push(Alvo { r: rc, acao: Acao::CancelarTarefa, focavel: true });
            } else {
                self.gfx.texto(
                    "Pode deixar a janela aberta: o launcher avisa quando terminar.",
                    Estilo::Pequeno,
                    Ret::new(mr.x + 28.0, mr.baixo() - 46.0, mr.w - 56.0, 18.0),
                    Alinha::Esq,
                    theme::TEXTO_SUAVE,
                );
            }
        }

        self.gfx.terminar();
    }
}

fn toggle_bool(cfg: &mut Launcher, chave: &str) {
    match chave {
        "stretch" => cfg.stretch = !cfg.stretch,
        "fg_hudless" => cfg.fg_hudless = !cfg.fg_hudless,
        "nvapi_cvv" => cfg.nvapi_cvv = !cfg.nvapi_cvv,
        "hdr" => cfg.hdr = !cfg.hdr,
        "perf_overlay" => cfg.perf_overlay = !cfg.perf_overlay,
        "advisor" => cfg.advisor = !cfg.advisor,
        "mfg_unlocker" => cfg.mfg_unlocker = !cfg.mfg_unlocker,
        "mouse_invert_y" => cfg.mouse_invert_y = !cfg.mouse_invert_y,
        "wheel_invert" => cfg.wheel_invert = !cfg.wheel_invert,
        "map_mouse" => cfg.map_mouse = !cfg.map_mouse,
        "keyboard_driving" => cfg.keyboard_driving = !cfg.keyboard_driving,
        "first_person" => cfg.first_person = !cfg.first_person,
        "ds_triggers" => cfg.ds_triggers = !cfg.ds_triggers,
        "ds_trigger_rumble" => cfg.ds_trigger_rumble = !cfg.ds_trigger_rumble,
        "indiano_mod" => cfg.indiano_mod = !cfg.indiano_mod,
        "trainer" => cfg.trainer = !cfg.trainer,
        "skip_intro" => cfg.skip_intro = !cfg.skip_intro,
        "no_mods" => cfg.no_mods = !cfg.no_mods,
        "dred_enabled" => cfg.dred_enabled = !cfg.dred_enabled,
        "disable_watchdog" => cfg.disable_watchdog = !cfg.disable_watchdog,
        "modo_avancado" => cfg.modo_avancado = !cfg.modo_avancado,
        _ => {}
    }
}

fn fotografar(cfg: &Launcher, com_hw: bool, hw_prev: Option<&HardwareInfo>) -> Foto {
    let engine = cfg.engine_path();
    let engine_dir = cfg.engine_dir();
    let logs = cfg.logs_path();
    let pasta_st = setup::validar_pasta_jogo(&cfg.game_dir);
    let hw = if com_hw || hw_prev.is_none() {
        crate::hardware::detectar(&engine, &logs)
    } else {
        hw_prev.cloned().unwrap()
    };
    let fundos = listar_fundos(cfg);
    Foto {
        hw,
        pasta_ok: pasta_st.ok(),
        pasta_msg: pasta_st.mensagem(),
        motor_ok: engine.is_file(),
        dlss_msg: nvidia::check_dlss_any(&engine_dir.join("dlss")).map(str::to_owned),
        agility_msg: nvidia::check_d3d12(&engine_dir.join("D3D12")),
        cache: setup::status_cache_shaders(&cfg.cache_path()),
        saves_legados: saves::detectar_saves_legados(&cfg.data_path(), &cfg.game_dir),
        mods: mods::listar(&engine_dir),
        rodando: launch::game_running(),
        fundos,
        icone: icone::do_jogo(&cfg.game_dir).map(|p| p.to_string_lossy().into_owned()),
        procurando_upd: false,
        upd_conferida: false,
        nova_versao: None,
        erro_upd: None,
    }
}

/// A pasta onde o usuário pode colocar wallpapers e prints para o fundo do launcher.
pub fn pasta_fundos() -> PathBuf {
    config::exe_dir().join("fundos")
}

/// As imagens do fundo: a escolhida pelo usuário (fica fixa) ou as da pasta `fundos\` seguidas da arte da cópia do
/// jogo (`xbs_splash.png`). Nada disso vem embutido no launcher.
fn listar_fundos(cfg: &Launcher) -> Vec<String> {
    if !cfg.capa.is_empty() && Path::new(&cfg.capa).is_file() {
        return vec![cfg.capa.clone()];
    }
    let mut v: Vec<String> = std::fs::read_dir(pasta_fundos())
        .map(|it| {
            it.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.is_file()
                        && p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
                })
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    let splash = Path::new(&cfg.game_dir).join("xbs_splash.png");
    if !cfg.game_dir.is_empty() && splash.is_file() {
        v.push(splash.to_string_lossy().into_owned());
    }
    v
}

fn vigiar(s: Arc<Comum>) {
    std::thread::spawn(move || {
        // SAFETY: inicializa COM na thread de background (WIC).
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut last = Instant::now() - Duration::from_secs(10);
        let mut last_hw = Instant::now() - Duration::from_secs(60);
        loop {
            let force = s.refresh_foto.swap(false, Ordering::Relaxed);
            if force || last.elapsed() >= Duration::from_secs(3) {
                let cfg = trava(&s.cfg).clone();
                let (prev_hw, prev_upd) = {
                    let g = trava(&s.foto);
                    (
                        g.hw.clone(),
                        (g.procurando_upd, g.upd_conferida, g.nova_versao.clone(), g.erro_upd.clone()),
                    )
                };
                let refresh_hw = force || last_hw.elapsed() >= Duration::from_secs(12);
                let mut foto = fotografar(&cfg, refresh_hw, Some(&prev_hw));
                foto.procurando_upd = prev_upd.0;
                foto.upd_conferida = prev_upd.1;
                foto.nova_versao = prev_upd.2;
                foto.erro_upd = prev_upd.3;
                *trava(&s.foto) = foto;
                s.versao_foto.fetch_add(1, Ordering::Relaxed);
                last = Instant::now();
                if refresh_hw {
                    last_hw = last;
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}

fn set_tarefa(s: &Arc<Comum>, titulo: &str, texto: &str, fracao: Option<f32>, cancelavel: bool) {
    *trava(&s.tarefa) = Some(Tarefa {
        titulo: titulo.to_owned(),
        texto: texto.to_owned(),
        fracao,
        cancelavel,
    });
}

fn fim_tarefa(s: &Arc<Comum>, ok: bool, msg: String) {
    *trava(&s.tarefa) = None;
    trava(&s.avisos).push((ok, msg));
    s.refresh_foto.store(true, Ordering::Relaxed);
}

fn iniciar_corrigir_tudo(s: Arc<Comum>, cfg: Launcher, hw: HardwareInfo) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Corrigindo Tudo Automaticamente…", "Iniciando verificações…", None, false);
    std::thread::spawn(move || {
        let engine = cfg.engine_path();
        let engine_dir = cfg.engine_dir();
        if !engine.is_file() {
            set_tarefa(&s, "Corrigindo Tudo (1/4)", "Baixando motor LARP assinado…", None, false);
            if let Err(e) = atualizar::baixar_motor(&engine, &mut |done, tot, txt| {
                set_tarefa(&s, "Corrigindo Tudo (1/4)", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
            }) {
                fim_tarefa(&s, false, format!("Baixar motor: {e}"));
                return;
            }
        }

        if hw.vendor == GpuVendor::Nvidia && !matches!(hw.shader_heap, ShaderHeapStatus::Configurado(_)) {
            let mb = hw.heap_recomendado_mb();
            set_tarefa(&s, "Corrigindo Tudo (2/4)", &format!("Aplicando NVIDIA Shader Heap {mb} MiB (confirme o UAC)…"), Some(0.35), false);
            if let Err(e) = setup::aplicar_nv_profile_uac(&engine, mb) {
                fim_tarefa(&s, false, format!("NVIDIA Shader Heap: {e}"));
                return;
            }
        }

        let dlss_dir = engine_dir.join("dlss");
        if nvidia::check_dlss_any(&dlss_dir).is_err() {
            set_tarefa(&s, "Corrigindo Tudo (3/4)", "Baixando NVIDIA Streamline/DLSS oficiais…", Some(0.55), false);
            if let Err(e) = setup::nvidia_download(&dlss_dir, &mut |done, tot, txt| {
                set_tarefa(&s, "Corrigindo Tudo (3/4)", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
            }) {
                fim_tarefa(&s, false, format!("DLSS oficial: {e}"));
                return;
            }
        }

        let d3d12_dir = engine_dir.join("D3D12");
        if nvidia::check_d3d12(&d3d12_dir).is_err() {
            set_tarefa(&s, "Corrigindo Tudo (4/4)", "Baixando Microsoft D3D12 Agility SDK…", Some(0.8), false);
            if let Err(e) = setup::d3d12_download(&d3d12_dir, &mut |done, tot, txt| {
                set_tarefa(&s, "Corrigindo Tudo (4/4)", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
            }) {
                fim_tarefa(&s, false, format!("Agility SDK: {e}"));
                return;
            }
        }

        fim_tarefa(&s, true, "Tudo corrigido e verificado com sucesso!".to_owned());
    });
}

fn iniciar_baixar_nvidia(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "NVIDIA Streamline / DLSS", "Conectando ao GitHub oficial da NVIDIA…", None, false);
    std::thread::spawn(move || {
        let dest = cfg.engine_dir().join("dlss");
        match setup::nvidia_download(&dest, &mut |done, tot, txt| {
            set_tarefa(&s, "NVIDIA Streamline / DLSS", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok(m) => fim_tarefa(&s, true, m),
            Err(e) => fim_tarefa(&s, false, format!("DLSS: {e}")),
        }
    });
}

fn iniciar_baixar_agility(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Microsoft D3D12 Agility SDK", "Conectando ao NuGet oficial da Microsoft…", None, false);
    std::thread::spawn(move || {
        let dest = cfg.engine_dir().join("D3D12");
        match setup::d3d12_download(&dest, &mut |done, tot, txt| {
            set_tarefa(&s, "Microsoft D3D12 Agility SDK", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok(m) => fim_tarefa(&s, true, m),
            Err(e) => fim_tarefa(&s, false, format!("Agility SDK: {e}")),
        }
    });
}

fn iniciar_nv_profile(s: Arc<Comum>, cfg: Launcher, mb: u32) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "NVIDIA Shader Heap", &format!("Aplicando {mb} MiB (confirme a janela UAC do Windows)…"), Some(0.5), false);
    std::thread::spawn(move || {
        match setup::aplicar_nv_profile_uac(&cfg.engine_path(), mb) {
            Ok(()) => fim_tarefa(&s, true, format!("NVIDIA Shader Heap configurado para {mb} MiB!")),
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn iniciar_baixar_motor(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Motor LARP", "Procurando última Release assinada…", None, false);
    std::thread::spawn(move || {
        match atualizar::baixar_motor(&cfg.engine_path(), &mut |done, tot, txt| {
            set_tarefa(&s, "Motor LARP", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok(tag) => fim_tarefa(&s, true, format!("Motor LARP ({tag}) instalado e verificado!")),
            Err(e) => fim_tarefa(&s, false, format!("Motor: {e}")),
        }
    });
}

fn iniciar_preload(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    s.cancelar.store(false, Ordering::Relaxed);
    set_tarefa(&s, "Pré-carregando Shaders e Pipelines", "Iniciando LARP_PRELOAD=1…", None, true);
    std::thread::spawn(move || {
        let s_cb = s.clone();
        match setup::executar_preload(&cfg, &s.cancelar, &mut |txt, prog| {
            let frac = prog.map(|(a, b)| a as f32 / b.max(1) as f32);
            set_tarefa(&s_cb, "Pré-carregando Shaders e Pipelines", txt, frac, true);
        }) {
            Ok(()) => fim_tarefa(&s, true, "Shaders e pipelines pré-carregados com sucesso!".to_owned()),
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn iniciar_migrar_saves(s: Arc<Comum>, origem: PathBuf, data_dir: PathBuf) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Migrando Saves", "Fazendo backup e copiando saves para data\\7952987A…", Some(0.5), false);
    std::thread::spawn(move || {
        match saves::migrar_para_larp(&origem, &data_dir) {
            Ok(msg) => fim_tarefa(&s, true, msg),
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn iniciar_zip_logs(s: Arc<Comum>, cfg: Launcher) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Pacote de Suporte", "Gerando zip sanitizado com larp zip-logs…", Some(0.5), false);
    std::thread::spawn(move || {
        match setup::exportar_zip_logs(&cfg) {
            Ok(p) => {
                abrir_externo(&p.parent().unwrap_or_else(|| Path::new(".")).to_string_lossy());
                fim_tarefa(&s, true, format!("Pacote criado: {}", p.display()));
            }
            Err(e) => fim_tarefa(&s, false, e),
        }
    });
}

fn procurar_atualizacao_bg(s: Arc<Comum>) {
    {
        let mut f = trava(&s.foto);
        f.procurando_upd = true;
        f.erro_upd = None;
        s.versao_foto.fetch_add(1, Ordering::Relaxed);
    }
    std::thread::spawn(move || {
        let res = atualizar::procurar();
        let mut f = trava(&s.foto);
        f.procurando_upd = false;
        f.upd_conferida = true;
        match res {
            Ok(v) => f.nova_versao = v,
            Err(e) => f.erro_upd = Some(e),
        }
        s.versao_foto.fetch_add(1, Ordering::Relaxed);
    });
}

fn iniciar_instalar_atualizacao(s: Arc<Comum>, v: atualizar::Versao, motor: PathBuf) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    let tag = v.tag.clone();
    set_tarefa(&s, &format!("Atualizando para {tag}"), "Baixando e validando assinatura…", None, false);
    std::thread::spawn(move || {
        match atualizar::instalar(&v, &motor, &mut |done, tot, txt| {
            set_tarefa(&s, &format!("Atualizando para {tag}"), txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok(exe) => {
                *trava(&s.reiniciar) = Some((exe, tag));
                *trava(&s.tarefa) = None;
            }
            Err(e) => fim_tarefa(&s, false, format!("Atualização: {e}")),
        }
    });
}

fn iniciar_instalar_arquivo(s: Arc<Comum>, cfg: Launcher, zip: PathBuf) {
    if trava(&s.tarefa).is_some() {
        return;
    }
    set_tarefa(&s, "Instalando pacote .zip local", "Conferindo assinatura ECDSA P-256…", None, false);
    std::thread::spawn(move || {
        match atualizar::instalar_de_arquivo(&zip, &cfg.engine_path(), &mut |done, tot, txt| {
            set_tarefa(&s, "Instalando pacote .zip local", txt, (tot > 0).then(|| done as f32 / tot as f32), false);
        }) {
            Ok((exe, tag)) => {
                *trava(&s.reiniciar) = Some((exe, tag));
                *trava(&s.tarefa) = None;
            }
            Err(e) => fim_tarefa(&s, false, format!("Pacote local: {e}")),
        }
    });
}

fn abrir_externo(alvo: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = alvo.encode_utf16().chain(Some(0)).collect();
    // SAFETY: strings NUL-terminated válidas durante ShellExecuteW.
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

fn copiar_clipboard(hwnd: HWND, text: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;

    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let bytes = wide.len() * 2;
    // SAFETY: alocação Win32 padrão para CF_UNICODETEXT em área de transferência.
    unsafe {
        if OpenClipboard(hwnd.0) == 0 {
            return false;
        }
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        let _ = CloseClipboard();
        ok
    }
}
