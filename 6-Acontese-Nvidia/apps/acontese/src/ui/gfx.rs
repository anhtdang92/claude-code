//! O desenho da janela: Direct2D (formas, degradês, camadas e as imagens de fundo), DirectWrite (texto e ícones) e
//! WIC (o fundo em PNG ou JPG, decodificado numa thread à parte). As medidas são DIPs, pixels a 96 DPI: o Direct2D
//! escala para a tela.
//!
//! O fundo vem sempre de uma imagem do próprio usuário (a arte da cópia do jogo ou uma escolhida por ele): nada de
//! arte de terceiros é embutido no executável. Sem imagem, o launcher desenha um pôr do sol próprio.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::mem::ManuallyDrop;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{GENERIC_READ, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_WINDING, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES, D2D1_CAP_STYLE_FLAT,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_DASH, D2D1_DASH_STYLE_SOLID, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE,
    D2D1_EXTEND_MODE_CLAMP, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap, ID2D1Brush,
    ID2D1Factory, ID2D1Geometry, ID2D1HwndRenderTarget, ID2D1Layer, ID2D1LinearGradientBrush, ID2D1PathGeometry,
    ID2D1RadialGradientBrush, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory,
    IDWriteFactory, IDWriteFontCollection, IDWriteInlineObject, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICFormatConverter, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeMedianCut,
    WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
use windows::core::{BOOL, HRESULT, HSTRING, Interface, w};
use windows_numerics::{Matrix3x2, Vector2};

/// `D2DERR_RECREATE_TARGET`: a placa foi trocada ou o driver reiniciou; tudo que é da placa é refeito.
const RECRIAR: HRESULT = HRESULT(0x8899_000C_u32 as i32);

/// Quanto dura a troca suave entre duas imagens de fundo.
const TROCA: Duration = Duration::from_millis(900);
/// De quanto em quanto tempo o fundo muda sozinho quando há mais de uma imagem.
const RODIZIO: Duration = Duration::from_secs(30);
/// Ícone multi-resolução da marca AconteseNvidia embutido no próprio executável.
const LOGO_ICO: &[u8] = include_bytes!("../../assets/acontese.ico");

/// Uma cor RGBA, de 0 a 1 (alfa direto, não pré-multiplicado).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cor(pub f32, pub f32, pub f32, pub f32);

impl Cor {
    pub const fn hex(rgb: u32) -> Self {
        Cor(((rgb >> 16) & 0xff) as f32 / 255.0, ((rgb >> 8) & 0xff) as f32 / 255.0, (rgb & 0xff) as f32 / 255.0, 1.0)
    }
    pub const fn a(self, alfa: f32) -> Self {
        Cor(self.0, self.1, self.2, alfa)
    }
    fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.0, g: self.1, b: self.2, a: self.3 }
    }
}

/// Um retângulo em DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ret {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Ret {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Ret { x, y, w, h }
    }
    pub fn contem(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn direita(&self) -> f32 {
        self.x + self.w
    }
    pub fn baixo(&self) -> f32 {
        self.y + self.h
    }
    pub fn expandir(&self, d: f32) -> Ret {
        Ret::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn centro_y(&self) -> f32 {
        self.y + self.h * 0.5
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

/// As famílias de letra que a tela usa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Familia {
    /// Bahnschrift: títulos, números e o botão JOGAR.
    Titulos,
    /// Segoe UI Variable (Windows 11) ou Segoe UI: o texto corrido.
    Texto,
    /// Segoe Fluent Icons (Windows 11) ou Segoe MDL2 Assets (Windows 10): os ícones.
    Icones,
    Mono,
}

/// Os tipos de letra da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Estilo {
    Heroi,
    Titulo,
    Marca,
    Jogar,
    Secao,
    /// Os números grandes das caixas do Performance Center.
    Kpi,
    Aba,
    Botao,
    Sub,
    Corpo,
    Forte,
    FortePequeno,
    Pequeno,
    Mini,
    Mono,
    IconeP,
    Icone,
    IconeG,
}

impl Estilo {
    /// Família, tamanho, peso, largura (4 semicondensada, 5 normal) e espaço entre as letras.
    fn spec(self) -> (Familia, f32, i32, i32, f32) {
        match self {
            Estilo::Heroi => (Familia::Titulos, 60.0, 700, 4, 3.0),
            Estilo::Titulo => (Familia::Titulos, 30.0, 700, 4, 1.5),
            Estilo::Marca => (Familia::Titulos, 17.0, 700, 5, 2.5),
            Estilo::Jogar => (Familia::Titulos, 21.0, 700, 5, 3.0),
            Estilo::Secao => (Familia::Titulos, 12.0, 600, 5, 1.6),
            Estilo::Kpi => (Familia::Titulos, 26.0, 700, 4, 0.4),
            Estilo::Aba => (Familia::Texto, 13.5, 600, 5, 0.0),
            Estilo::Botao => (Familia::Texto, 12.5, 600, 5, 0.0),
            Estilo::Sub => (Familia::Texto, 15.0, 400, 5, 0.0),
            Estilo::Corpo => (Familia::Texto, 13.0, 400, 5, 0.0),
            Estilo::Forte => (Familia::Texto, 13.5, 600, 5, 0.0),
            Estilo::FortePequeno => (Familia::Texto, 12.0, 600, 5, 0.0),
            Estilo::Pequeno => (Familia::Texto, 11.5, 400, 5, 0.0),
            Estilo::Mini => (Familia::Texto, 9.5, 700, 5, 0.6),
            Estilo::Mono => (Familia::Mono, 11.5, 400, 5, 0.0),
            Estilo::IconeP => (Familia::Icones, 12.0, 400, 5, 0.0),
            Estilo::Icone => (Familia::Icones, 16.0, 400, 5, 0.0),
            Estilo::IconeG => (Familia::Icones, 20.0, 400, 5, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alinha {
    Esq,
    Centro,
    Dir,
}

/// Como a imagem de fundo é enquadrada na janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enquadra {
    /// A tela inicial: a arte do jogo maior, com o logo à direita e espaço livre à esquerda para o título.
    Heroi,
    /// As outras telas: a imagem cobrindo tudo, centrada.
    Centro,
}

/// As cores de um gráfico de linha (`Gfx::grafico_linha_area`): a linha vai de `inicio` (à esquerda) a `fim` (à direita)
/// e a área embaixo nasce forte em cima e some embaixo. Cada paleta tem os próprios nomes de pincel no cache: um nome,
/// uma paleta (como em `Gfx::degrade`).
#[derive(Clone, Copy, Debug)]
pub struct PaletaGrafico {
    pub linha: &'static str,
    pub brilho: &'static str,
    pub area: &'static str,
    pub ponto: &'static str,
    pub inicio: Cor,
    pub fim: Cor,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Chave {
    texto: String,
    estilo: Estilo,
    largura: u32,
    alinha: Alinha,
    quebra: bool,
}

/// Pixels BGRA pré-multiplicados, prontos para virar imagem do Direct2D.
struct Pixels {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
}

/// Uma imagem de fundo decodificada: a nítida e a desfocada (para o efeito de vidro).
struct Imagem {
    caminho: String,
    nitida: Pixels,
    borrada: Pixels,
}

/// O rodízio das imagens de fundo.
struct Fundos {
    lista: Vec<String>,
    idx: usize,
    atual: Option<Arc<Imagem>>,
    anterior: Option<Arc<Imagem>>,
    troca: Option<Instant>,
    trocou: Instant,
    pedido: Option<String>,
    caixa: Arc<Mutex<Vec<(String, Result<Imagem, String>)>>>,
    falhas: HashSet<String>,
}

pub struct Gfx {
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    hwnd: HWND,
    dpi: f32,
    familia_texto: &'static str,
    familia_icones: &'static str,
    alvo: Option<ID2D1HwndRenderTarget>,
    solido: Option<ID2D1SolidColorBrush>,
    /// Uma camada do Direct2D por nível de empilhamento (a mesma camada não pode estar empilhada duas vezes).
    camadas: RefCell<Vec<ID2D1Layer>>,
    profundidade: std::cell::Cell<usize>,
    gradientes: RefCell<HashMap<&'static str, ID2D1LinearGradientBrush>>,
    brilhos: RefCell<HashMap<&'static str, ID2D1RadialGradientBrush>>,
    formatos: RefCell<HashMap<Estilo, IDWriteTextFormat>>,
    reticencias: RefCell<HashMap<Estilo, IDWriteInlineObject>>,
    layouts: RefCell<HashMap<Chave, (IDWriteTextLayout, u64)>>,
    bitmaps: RefCell<HashMap<String, (ID2D1Bitmap, ID2D1Bitmap)>>,
    logo_an: RefCell<Option<ID2D1Bitmap>>,
    palmeira: Option<ID2D1PathGeometry>,
    /// Traço com pontas e juntas redondas (a linha dos gráficos).
    traco_redondo: Option<ID2D1StrokeStyle>,
    /// Traço tracejado (as linhas-guia dos gráficos).
    traco_guia: Option<ID2D1StrokeStyle>,
    quadro: u64,
    fundos: Fundos,
}

fn medidas(l: &IDWriteTextLayout) -> (f32, f32) {
    let mut m = DWRITE_TEXT_METRICS::default();
    // SAFETY: estrutura nossa, preenchida pelo layout.
    let _ = unsafe { l.GetMetrics(&mut m) };
    (m.width, m.height)
}

/// `true` se a família `nome` está instalada no Windows.
fn tem_fonte(dw: &IDWriteFactory, nome: &str) -> bool {
    let mut col: Option<IDWriteFontCollection> = None;
    // SAFETY: consultas de leitura na coleção de fontes do sistema.
    unsafe {
        if dw.GetSystemFontCollection(&mut col, false).is_err() {
            return false;
        }
        let Some(col) = col else { return false };
        let (mut idx, mut existe) = (0u32, BOOL(0));
        col.FindFamilyName(&HSTRING::from(nome), &mut idx, &mut existe).is_ok() && existe.as_bool()
    }
}

/// O desenho de uma palmeira em unidades: base em (0, 0), altura 1 para cima (y negativo).
fn criar_palmeira(d2d: &ID2D1Factory) -> Option<ID2D1PathGeometry> {
    let v = Vector2::new;
    let bez = |a: Vector2, b: Vector2, c: Vector2| D2D1_BEZIER_SEGMENT { point1: a, point2: b, point3: c };
    // SAFETY: geometria do Direct2D montada e fechada aqui.
    unsafe {
        let geo = d2d.CreatePathGeometry().ok()?;
        let sink = geo.Open().ok()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        // Tronco levemente curvo.
        sink.BeginFigure(v(-0.03, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddBezier(&bez(v(-0.02, -0.4), v(0.0, -0.75), v(0.055, -0.98)));
        sink.AddLine(v(0.085, -0.98));
        sink.AddBezier(&bez(v(0.03, -0.75), v(0.012, -0.4), v(0.03, 0.0)));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        // Folhas saindo da copa.
        let c = v(0.07, -0.98);
        let folhas: [(f32, f32, f32); 7] = [
            (-0.55, 0.02, 0.16),
            (-0.47, -0.2, 0.08),
            (-0.18, -0.33, 0.02),
            (0.12, -0.34, 0.02),
            (0.42, -0.2, 0.08),
            (0.56, 0.04, 0.16),
            (0.3, 0.18, 0.1),
        ];
        for (dx, dy, queda) in folhas {
            let ponta = v(c.X + dx, c.Y + dy + queda);
            sink.BeginFigure(c, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddBezier(&bez(
                v(c.X + dx * 0.3, c.Y + dy * 0.3 - 0.09),
                v(c.X + dx * 0.72, c.Y + dy * 0.72 - 0.05 + queda * 0.4),
                ponta,
            ));
            sink.AddBezier(&bez(
                v(c.X + dx * 0.66, c.Y + dy * 0.66 + 0.02 + queda * 0.5),
                v(c.X + dx * 0.3, c.Y + dy * 0.3 + 0.03),
                c,
            ));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        sink.Close().ok()?;
        Some(geo)
    }
}

/// Os dois traços dos gráficos: o redondo (a linha) e o tracejado (as guias). São da fábrica, não da placa: valem
/// mesmo depois de o alvo ser refeito.
fn criar_tracos(d2d: &ID2D1Factory) -> (Option<ID2D1StrokeStyle>, Option<ID2D1StrokeStyle>) {
    let redondo = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        dashCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 10.0,
        dashStyle: D2D1_DASH_STYLE_SOLID,
        dashOffset: 0.0,
    };
    let guia = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_FLAT,
        endCap: D2D1_CAP_STYLE_FLAT,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        miterLimit: 10.0,
        dashStyle: D2D1_DASH_STYLE_DASH,
        dashOffset: 0.0,
    };
    // SAFETY: as propriedades são nossas e vivem durante a chamada.
    unsafe { (d2d.CreateStrokeStyle(&redondo, None).ok(), d2d.CreateStrokeStyle(&guia, None).ok()) }
}

/// Os segmentos de Bézier (controle 1, controle 2, ponto final) de uma curva suave que passa por todos os `pts`
/// (Catmull-Rom uniforme). Os controles ficam presos entre `min_y` e `max_y`: como a curva fica dentro do contorno dos
/// seus pontos de controle, ela nunca sai da área do gráfico.
pub(crate) fn curva_suave(pts: &[(f32, f32)], min_y: f32, max_y: f32) -> Vec<[(f32, f32); 3]> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n.saturating_sub(1));
    for i in 0..n.saturating_sub(1) {
        let p0 = pts[i.saturating_sub(1)];
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = pts[(i + 2).min(n - 1)];
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, (p1.1 + (p2.1 - p0.1) / 6.0).clamp(min_y, max_y));
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, (p2.1 - (p3.1 - p1.1) / 6.0).clamp(min_y, max_y));
        out.push([c1, c2, p2]);
    }
    out
}

/// A cor do degradê `paradas` na posição `t` (de 0 a 1), misturando as duas paradas vizinhas.
pub(crate) fn cor_no_degrade(paradas: &[(f32, Cor)], t: f32) -> Cor {
    let Some(&(p0, c0)) = paradas.first() else { return Cor(1.0, 1.0, 1.0, 1.0) };
    if t <= p0 {
        return c0;
    }
    for par in paradas.windows(2) {
        let ((pa, a), (pb, b)) = (par[0], par[1]);
        if t <= pb {
            let f = if pb > pa { (t - pa) / (pb - pa) } else { 1.0 };
            return Cor(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f, a.3 + (b.3 - a.3) * f);
        }
    }
    paradas.last().map_or(c0, |p| p.1)
}

impl Gfx {
    pub fn new(hwnd: HWND) -> windows::core::Result<Self> {
        // SAFETY: as fábricas do Direct2D e do DirectWrite.
        let (d2d, dw) = unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            (d2d, dw)
        };
        let familia_texto = if tem_fonte(&dw, "Segoe UI Variable Text") { "Segoe UI Variable Text" } else { "Segoe UI" };
        let familia_icones = if tem_fonte(&dw, "Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" };
        let palmeira = criar_palmeira(&d2d);
        let (traco_redondo, traco_guia) = criar_tracos(&d2d);
        Ok(Self {
            d2d,
            dw,
            hwnd,
            dpi: 96.0,
            familia_texto,
            familia_icones,
            alvo: None,
            solido: None,
            camadas: RefCell::default(),
            profundidade: std::cell::Cell::new(0),
            gradientes: RefCell::default(),
            brilhos: RefCell::default(),
            formatos: RefCell::default(),
            reticencias: RefCell::default(),
            layouts: RefCell::default(),
            bitmaps: RefCell::default(),
            logo_an: RefCell::default(),
            palmeira,
            traco_redondo,
            traco_guia,
            quadro: 0,
            fundos: Fundos {
                lista: Vec::new(),
                idx: 0,
                atual: None,
                anterior: None,
                troca: None,
                trocou: Instant::now(),
                pedido: None,
                caixa: Arc::default(),
                falhas: HashSet::new(),
            },
        })
    }

    pub fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi;
        if let Some(a) = &self.alvo {
            // SAFETY: muda só a escala de DIPs para pixels.
            unsafe { a.SetDpi(dpi, dpi) };
        }
    }

    pub fn redimensionar(&mut self, largura: u32, altura: u32) {
        let Some(a) = &self.alvo else { return };
        // SAFETY: o tamanho novo da área da janela, em pixels.
        if unsafe { a.Resize(&D2D_SIZE_U { width: largura.max(1), height: altura.max(1) }) }.is_err() {
            self.descartar();
        }
    }

    fn criar(&mut self) -> bool {
        if self.alvo.is_some() {
            return true;
        }
        let mut rc = RECT::default();
        // SAFETY: a janela é nossa e vive enquanto o Gfx viver; as estruturas são nossas.
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
            let props = D2D1_RENDER_TARGET_PROPERTIES::default();
            let janela = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: D2D_SIZE_U { width: (rc.right - rc.left).max(1) as u32, height: (rc.bottom - rc.top).max(1) as u32 },
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let Ok(alvo) = self.d2d.CreateHwndRenderTarget(&props, &janela) else { return false };
            alvo.SetDpi(self.dpi, self.dpi);
            alvo.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.solido = alvo.CreateSolidColorBrush(&Cor(1.0, 1.0, 1.0, 1.0).d2d(), None).ok();
            self.alvo = Some(alvo);
        }
        true
    }

    /// Larga tudo o que é da placa (o alvo, os pincéis e as imagens); o próximo quadro refaz.
    fn descartar(&mut self) {
        self.alvo = None;
        self.solido = None;
        self.camadas.borrow_mut().clear();
        self.profundidade.set(0);
        self.gradientes.borrow_mut().clear();
        self.brilhos.borrow_mut().clear();
        self.bitmaps.borrow_mut().clear();
        *self.logo_an.borrow_mut() = None;
    }

    /// Começa um quadro; `false` se não há onde desenhar.
    pub fn comecar(&mut self, fundo: Cor) -> bool {
        if !self.criar() {
            return false;
        }
        // Rede de segurança: se algum WM_SIZE se perdeu, o alvo acompanha a janela aqui (senão a imagem sai esticada).
        if let Some(a) = &self.alvo {
            let mut rc = RECT::default();
            // SAFETY: só lê o tamanho da área da janela e do alvo.
            let (cw, ch, atual) = unsafe {
                let _ = GetClientRect(self.hwnd, &mut rc);
                ((rc.right - rc.left).max(1) as u32, (rc.bottom - rc.top).max(1) as u32, a.GetPixelSize())
            };
            if (atual.width, atual.height) != (cw, ch) {
                self.redimensionar(cw, ch);
                if !self.criar() {
                    return false;
                }
            }
        }
        self.quadro += 1;
        self.profundidade.set(0);
        if let Some(a) = &self.alvo {
            // SAFETY: começa o desenho no alvo da janela.
            unsafe {
                a.BeginDraw();
                a.SetTransform(&Matrix3x2::identity());
                a.Clear(Some(&fundo.d2d()));
            }
        }
        true
    }

    pub fn terminar(&mut self) {
        let Some(a) = &self.alvo else { return };
        // SAFETY: fecha o desenho começado em `comecar`.
        if let Err(e) = unsafe { a.EndDraw(None, None) }
            && e.code() == RECRIAR
        {
            self.descartar();
        }
        // Textos sem uso há uns 2 s saem do cache.
        let q = self.quadro;
        self.layouts.borrow_mut().retain(|_, (_, usado)| q.saturating_sub(*usado) < 120);
    }

    /// O tamanho da área de desenho, em DIPs.
    pub fn tamanho(&self) -> (f32, f32) {
        self.alvo.as_ref().map_or((1180.0, 740.0), |a| {
            // SAFETY: só lê o tamanho.
            let s = unsafe { a.GetSize() };
            (s.width, s.height)
        })
    }

    pub fn retangulo(&self, r: Ret, cor: Cor) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return };
        // SAFETY: desenho no alvo aberto, com o pincel dele.
        unsafe {
            b.SetColor(&cor.d2d());
            a.FillRectangle(&r.d2d(), b);
        }
    }

    pub fn arredondado(&self, r: Ret, raio: f32, cor: Cor) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return };
        // SAFETY: idem.
        unsafe {
            b.SetColor(&cor.d2d());
            a.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: raio, radiusY: raio }, b);
        }
    }

    pub fn contorno(&self, r: Ret, raio: f32, cor: Cor, largura: f32) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return };
        let r = Ret::new(r.x + largura / 2.0, r.y + largura / 2.0, r.w - largura, r.h - largura);
        // SAFETY: idem.
        unsafe {
            b.SetColor(&cor.d2d());
            a.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: raio, radiusY: raio }, b, largura, None);
        }
    }

    pub fn linha(&self, x0: f32, y0: f32, x1: f32, y1: f32, cor: Cor, largura: f32) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return };
        // SAFETY: idem.
        unsafe {
            b.SetColor(&cor.d2d());
            a.DrawLine(Vector2::new(x0, y0), Vector2::new(x1, y1), b, largura, None);
        }
    }

    pub fn circulo(&self, x: f32, y: f32, raio: f32, cor: Cor) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return };
        // SAFETY: idem.
        unsafe {
            b.SetColor(&cor.d2d());
            a.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(x, y), radiusX: raio, radiusY: raio }, b);
        }
    }

    pub fn anel(&self, x: f32, y: f32, raio: f32, cor: Cor, largura: f32) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return };
        // SAFETY: idem.
        unsafe {
            b.SetColor(&cor.d2d());
            a.DrawEllipse(&D2D1_ELLIPSE { point: Vector2::new(x, y), radiusX: raio, radiusY: raio }, b, largura, None);
        }
    }

    /// Uma sombra suave em volta de `r`: camadas cada vez maiores e mais transparentes.
    pub fn sombra(&self, r: Ret, raio: f32, cor: Cor, espalhar: f32, desce: f32) {
        let passos = 6;
        for i in (1..=passos).rev() {
            let f = i as f32 / passos as f32;
            let e = espalhar * f;
            let rr = Ret::new(r.x - e, r.y - e + desce * f, r.w + 2.0 * e, r.h + 2.0 * e);
            self.arredondado(rr, raio + e, cor.a(cor.3 * (1.0 - f) * 0.45 + cor.3 * 0.04));
        }
    }

    fn gradiente(&self, nome: &'static str, paradas: &[(f32, Cor)]) -> Option<ID2D1LinearGradientBrush> {
        if let Some(g) = self.gradientes.borrow().get(nome) {
            return Some(g.clone());
        }
        let a = self.alvo.as_ref()?;
        let stops: Vec<D2D1_GRADIENT_STOP> =
            paradas.iter().map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: c.d2d() }).collect();
        // SAFETY: pincel do alvo aberto; as paradas são nossas.
        let g = unsafe {
            let col = a.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2::new(0.0, 0.0), endPoint: Vector2::new(1.0, 1.0) };
            a.CreateLinearGradientBrush(&props, None, &col).ok()?
        };
        self.gradientes.borrow_mut().insert(nome, g.clone());
        Some(g)
    }

    /// Um retângulo (com cantos de `raio`) pintado com o degradê `nome`, de `de` até `ate`. Cada nome tem paradas fixas.
    pub fn degrade(&self, nome: &'static str, paradas: &[(f32, Cor)], r: Ret, raio: f32, de: (f32, f32), ate: (f32, f32)) {
        let Some(a) = &self.alvo else { return };
        let Some(g) = self.gradiente(nome, paradas) else { return };
        // SAFETY: idem.
        unsafe {
            g.SetStartPoint(Vector2::new(de.0, de.1));
            g.SetEndPoint(Vector2::new(ate.0, ate.1));
            if raio > 0.0 {
                a.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: raio, radiusY: raio }, &g);
            } else {
                a.FillRectangle(&r.d2d(), &g);
            }
        }
    }

    /// Um ponto de luz que some para as bordas, com a opacidade `alfa`.
    pub fn brilho(&self, nome: &'static str, cor: Cor, x: f32, y: f32, raio: f32, alfa: f32) {
        let Some(a) = &self.alvo else { return };
        let pincel = self.brilhos.borrow().get(nome).cloned();
        let pincel = match pincel {
            Some(p) => p,
            None => {
                let stops = [
                    D2D1_GRADIENT_STOP { position: 0.0, color: cor.a(1.0).d2d() },
                    D2D1_GRADIENT_STOP { position: 0.35, color: cor.a(0.4).d2d() },
                    D2D1_GRADIENT_STOP { position: 1.0, color: cor.a(0.0).d2d() },
                ];
                // SAFETY: pincel do alvo aberto.
                let Some(p) = (unsafe {
                    let Ok(col) = a.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
                    let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: Vector2::new(0.0, 0.0),
                        gradientOriginOffset: Vector2::new(0.0, 0.0),
                        radiusX: 1.0,
                        radiusY: 1.0,
                    };
                    a.CreateRadialGradientBrush(&props, None, &col).ok()
                }) else {
                    return;
                };
                self.brilhos.borrow_mut().insert(nome, p.clone());
                p
            }
        };
        // SAFETY: idem.
        unsafe {
            pincel.SetCenter(Vector2::new(x, y));
            pincel.SetRadiusX(raio);
            pincel.SetRadiusY(raio);
            pincel.SetOpacity(alfa.clamp(0.0, 1.0));
            a.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(x, y), radiusX: raio, radiusY: raio }, &pincel);
        }
    }

    /// Uma barra de progresso arredondada: a trilha escura e, por cima, `frac` (de 0 a 1) preenchido com o degradê
    /// `nome`. O degradê ocupa a trilha inteira (a cor da ponta mostra o quanto encheu) e o preenchimento ganha um brilho
    /// suave em volta.
    pub fn barra_gradiente(&self, r: Ret, frac: f32, nome: &'static str, paradas: &[(f32, Cor)]) {
        let raio = r.h * 0.5;
        self.arredondado(r, raio, Cor(0.0, 0.0, 0.0, 0.38));
        self.contorno(r, raio, Cor(1.0, 1.0, 1.0, 0.07), 1.0);
        let f = frac.clamp(0.0, 1.0);
        if f <= 0.002 {
            return;
        }
        let cheio = Ret::new(r.x, r.y, (r.w * f).max(r.h), r.h);
        self.sombra(cheio, raio, cor_no_degrade(paradas, f).a(0.5), r.h * 0.9, 0.0);
        self.degrade(nome, paradas, cheio, raio, (r.x, r.y), (r.direita(), r.y));
        if r.h >= 6.0 {
            let reflexo = Ret::new(cheio.x + 1.0, cheio.y + 1.0, (cheio.w - 2.0).max(1.0), cheio.h * 0.4);
            self.arredondado(reflexo, raio * 0.6, Cor(1.0, 1.0, 1.0, 0.16));
        }
    }

    /// Um gráfico de linha suave (Bézier pela `curva_suave`) com a área embaixo em degradê vertical semitransparente e
    /// linhas-guia horizontais tracejadas, rotuladas numa calha de 28 DIPs à esquerda de `r`. `valores` vão do mais
    /// antigo (esquerda) ao mais novo (direita) numa escala de 0 a `teto`; o ponto mais novo ganha um ponto de luz. Com
    /// menos de 2 valores só as guias aparecem (quem chama desenha o estado vazio por cima).
    pub fn grafico_linha_area(&self, r: Ret, valores: &[f32], teto: f32, guias: &[f32], p: &PaletaGrafico) {
        let calha = 28.0;
        let area = Ret::new(r.x + calha, r.y + 7.0, (r.w - calha).max(10.0), (r.h - 14.0).max(10.0));
        let teto = teto.max(1.0);
        let y_de = |v: f32| area.baixo() - (v / teto).clamp(0.0, 1.0) * area.h;
        for &g in guias {
            let gy = y_de(g);
            if let (Some(a), Some(b)) = (&self.alvo, &self.solido) {
                let cor = Cor(1.0, 1.0, 1.0, if g <= 0.0 { 0.13 } else { 0.075 });
                // SAFETY: desenho no alvo aberto, com o pincel dele.
                unsafe {
                    b.SetColor(&cor.d2d());
                    a.DrawLine(Vector2::new(area.x, gy), Vector2::new(area.direita(), gy), b, 1.0, self.traco_guia.as_ref());
                }
            }
            self.texto(&format!("{g:.0}"), Estilo::Mini, Ret::new(r.x, gy - 7.0, calha - 7.0, 14.0), Alinha::Dir, Cor(1.0, 1.0, 1.0, 0.4));
        }
        let n = valores.len();
        if n < 2 {
            return;
        }
        let Some(a) = &self.alvo else { return };
        let passo = area.w / (n - 1) as f32;
        let pts: Vec<(f32, f32)> = valores.iter().enumerate().map(|(i, &v)| (area.x + i as f32 * passo, y_de(v))).collect();
        let v = Vector2::new;
        let beziers: Vec<D2D1_BEZIER_SEGMENT> = curva_suave(&pts, area.y, area.baixo())
            .iter()
            .map(|s| D2D1_BEZIER_SEGMENT { point1: v(s[0].0, s[0].1), point2: v(s[1].0, s[1].1), point3: v(s[2].0, s[2].1) })
            .collect();
        let ((x0, y0), (xn, yn)) = (pts[0], pts[n - 1]);
        let paradas_linha = [(0.0, p.inicio), (1.0, p.fim)];
        let paradas_area = [(0.0, p.inicio.a(0.34)), (0.55, p.fim.a(0.1)), (1.0, p.fim.a(0.0))];
        // SAFETY: as duas geometrias são da fábrica, montadas e fechadas aqui; o desenho é no alvo aberto.
        unsafe {
            let (Ok(linha), Ok(cheia)) = (self.d2d.CreatePathGeometry(), self.d2d.CreatePathGeometry()) else { return };
            let Ok(s) = linha.Open() else { return };
            s.BeginFigure(v(x0, y0), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddBeziers(&beziers);
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            if s.Close().is_err() {
                return;
            }
            let Ok(s) = cheia.Open() else { return };
            s.BeginFigure(v(x0, area.baixo()), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(v(x0, y0));
            s.AddBeziers(&beziers);
            s.AddLine(v(xn, area.baixo()));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
            if s.Close().is_err() {
                return;
            }
            // A área: forte em cima, sumindo embaixo.
            if let Some(g) = self.gradiente(p.area, &paradas_area) {
                g.SetStartPoint(v(area.x, area.y));
                g.SetEndPoint(v(area.x, area.baixo()));
                a.FillGeometry(&cheia, &g, None::<&ID2D1Brush>);
            }
            // Um brilho largo e fraco por baixo e a linha nítida por cima, os dois de `inicio` a `fim`.
            if let Some(g) = self.gradiente(p.brilho, &paradas_linha) {
                g.SetStartPoint(v(area.x, 0.0));
                g.SetEndPoint(v(area.direita(), 0.0));
                g.SetOpacity(0.22);
                a.DrawGeometry(&linha, &g, 7.0, self.traco_redondo.as_ref());
            }
            if let Some(g) = self.gradiente(p.linha, &paradas_linha) {
                g.SetStartPoint(v(area.x, 0.0));
                g.SetEndPoint(v(area.direita(), 0.0));
                a.DrawGeometry(&linha, &g, 2.2, self.traco_redondo.as_ref());
            }
        }
        self.brilho(p.ponto, p.fim, xn, yn, 15.0, 0.6);
        self.circulo(xn, yn, 4.2, Cor(1.0, 1.0, 1.0, 1.0));
        self.circulo(xn, yn, 2.4, p.fim);
    }

    /// O pôr do sol de Leonida (o mesmo do fundo sem imagem) dentro de um retângulo arredondado: a miniatura das
    /// novidades. É desenho nosso, nada da arte do jogo.
    pub fn cena_miniatura(&self, r: Ret, raio: f32) {
        // SAFETY: geometria do Direct2D usada só como máscara da camada.
        let geo = unsafe { self.d2d.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: raio, radiusY: raio }) };
        let Ok(geo) = geo else { return };
        let Ok(mascara) = geo.cast::<ID2D1Geometry>() else { return };
        if self.empilhar_camada(r, 1.0, Some(mascara)) {
            self.cenario(r, true, 1.0);
            self.fim_camada();
        }
    }

    /// O horizonte de Leonida bem discreto para o pé da barra lateral: o brilho do pôr do sol subindo do horizonte, o sol
    /// listrado, o mar com o reflexo e as palmeiras em silhueta (as mesmas formas do `cenario`), tudo com `opacidade`.
    pub fn horizonte(&self, r: Ret, opacidade: f32) {
        let ok = self.camada(r, opacidade);
        self.recortar(r);
        let horiz = r.y + r.h * 0.6;
        let ceu = Ret::new(r.x, r.y, r.w, horiz - r.y);
        let ceu_p = [
            (0.0, Cor::hex(0x8A2A73).a(0.0)),
            (0.55, Cor::hex(0x8A2A73).a(0.3)),
            (0.85, Cor::hex(0xE0487A).a(0.55)),
            (1.0, Cor::hex(0xFF8A4C).a(0.72)),
        ];
        self.degrade("horizonte_ceu", &ceu_p, ceu, 0.0, (r.x, r.y), (r.x, horiz));
        let raio = r.h * 0.21;
        let (cx, cy) = (r.x + r.w * 0.62, horiz - raio * 0.35);
        self.brilho("horizonte_halo", Cor::hex(0xFF7A6A), cx, cy, raio * 2.6, 0.45);
        self.recortar(ceu);
        if let Some(a) = &self.alvo
            && let Some(g) = self.gradiente("horizonte_sol", &[(0.0, Cor::hex(0xFFD36E)), (1.0, Cor::hex(0xFF4D8D))])
        {
            // SAFETY: desenho no alvo aberto.
            unsafe {
                g.SetStartPoint(Vector2::new(cx, cy - raio));
                g.SetEndPoint(Vector2::new(cx, cy + raio));
                a.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(cx, cy), radiusX: raio, radiusY: raio }, &g);
            }
        }
        let (mut y, mut faixa) = (cy, raio * 0.07);
        while y < horiz {
            self.retangulo(Ret::new(cx - raio - 1.0, y, raio * 2.0 + 2.0, faixa), Cor::hex(0x1A0B26).a(0.85));
            y += faixa + raio * 0.15;
            faixa *= 1.35;
        }
        self.soltar();
        self.retangulo(Ret::new(r.x, horiz - 0.5, r.w, 1.0), Cor::hex(0xFFB08A).a(0.5));
        let mar = Ret::new(r.x, horiz, r.w, r.baixo() - horiz);
        self.degrade("horizonte_mar", &[(0.0, Cor::hex(0x6A2366).a(0.6)), (1.0, Cor::hex(0x0D0816).a(0.0))], mar, 0.0, (r.x, horiz), (r.x, r.baixo()));
        for i in 0..4 {
            let f = i as f32 / 4.0;
            let largura = raio * (1.5 - f);
            let ry = horiz + 5.0 + f * f * mar.h * 0.7;
            self.retangulo(Ret::new(cx - largura * 0.5, ry, largura, 1.5 + f * 2.0), Cor::hex(0xFF7A8A).a(0.3 * (1.0 - f)));
        }
        let silhueta = Cor::hex(0x0B0614);
        self.palmeira(r.x + r.w * 0.15, horiz + 10.0, r.h * 0.66, false, silhueta);
        self.palmeira(r.x + r.w * 0.3, horiz + 8.0, r.h * 0.42, true, silhueta.a(0.9));
        self.palmeira(r.x + r.w * 0.92, horiz + 9.0, r.h * 0.5, true, silhueta);
        self.soltar();
        if ok {
            self.fim_camada();
        }
    }

    pub fn recortar(&self, r: Ret) {
        if let Some(a) = &self.alvo {
            // SAFETY: recorte empilhado; `soltar` desempilha.
            unsafe { a.PushAxisAlignedClip(&r.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        }
    }

    pub fn soltar(&self) {
        if let Some(a) = &self.alvo {
            // SAFETY: desempilha o recorte de `recortar`.
            unsafe { a.PopAxisAlignedClip() };
        }
    }

    fn empilhar_camada(&self, r: Ret, opacidade: f32, mascara: Option<ID2D1Geometry>) -> bool {
        let Some(a) = &self.alvo else { return false };
        let nivel = self.profundidade.get();
        let mut c = self.camadas.borrow_mut();
        while c.len() <= nivel {
            // SAFETY: camada do alvo aberto, do tamanho que precisar.
            let Ok(nova) = (unsafe { a.CreateLayer(None) }) else { return false };
            c.push(nova);
        }
        let camada = &c[nivel];
        let mut p = D2D1_LAYER_PARAMETERS {
            contentBounds: r.d2d(),
            geometricMask: ManuallyDrop::new(mascara),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: opacidade.clamp(0.0, 1.0),
            opacityBrush: ManuallyDrop::new(None::<ID2D1Brush>),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        // SAFETY: os parâmetros vivem até o fim da chamada; o Direct2D guarda a própria referência da máscara.
        unsafe {
            a.PushLayer(&p, camada);
            ManuallyDrop::drop(&mut p.geometricMask);
            ManuallyDrop::drop(&mut p.opacityBrush);
        }
        self.profundidade.set(nivel + 1);
        true
    }

    /// Tudo o que for desenhado até `fim_camada` sai com a opacidade `opacidade` (as transições e os avisos).
    pub fn camada(&self, r: Ret, opacidade: f32) -> bool {
        self.empilhar_camada(r, opacidade, None)
    }

    pub fn fim_camada(&self) {
        if let Some(a) = &self.alvo {
            // SAFETY: desempilha a camada de `camada` / `vidro`.
            unsafe { a.PopLayer() };
            self.profundidade.set(self.profundidade.get().saturating_sub(1));
        }
    }

    /// O efeito de vidro: dentro do retângulo arredondado `r`, o fundo da janela desfocado (com o mesmo enquadramento
    /// da imagem nítida que está atrás).
    pub fn vidro(&self, janela: Ret, r: Ret, raio: f32, enq: Enquadra) {
        // SAFETY: geometria do Direct2D usada só como máscara da camada.
        let geo = unsafe {
            self.d2d.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: raio, radiusY: raio })
        };
        let Ok(geo) = geo else { return };
        let Ok(mascara) = geo.cast::<ID2D1Geometry>() else { return };
        if self.empilhar_camada(r, 1.0, Some(mascara)) {
            self.fundo(janela, r, enq, true, 1.0);
            self.fim_camada();
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // Imagens de fundo
    // ---------------------------------------------------------------------------------------------------------

    /// As imagens que podem ir no fundo, na ordem do rodízio. Uma lista vazia mostra o pôr do sol desenhado.
    pub fn definir_fundos(&mut self, lista: &[String]) {
        if self.fundos.lista == lista {
            return;
        }
        self.fundos.lista = lista.to_vec();
        self.fundos.falhas.retain(|f| lista.contains(f));
        if let Some(a) = &self.fundos.atual
            && let Some(i) = lista.iter().position(|p| *p == a.caminho)
        {
            self.fundos.idx = i;
            return;
        }
        self.fundos.idx = 0;
        if lista.is_empty() {
            self.fundos.pedido = None;
            self.fundos.anterior = self.fundos.atual.take();
            self.fundos.troca = Some(Instant::now());
            return;
        }
        self.pedir_fundo();
    }

    /// Vai para a próxima imagem do rodízio; `false` se só há uma.
    pub fn proximo_fundo(&mut self) -> bool {
        let n = self.fundos.lista.len();
        if n < 2 || self.fundos.pedido.is_some() {
            return false;
        }
        self.fundos.idx = (self.fundos.idx + 1) % n;
        self.pedir_fundo();
        true
    }

    /// O nome do arquivo da imagem que está no fundo agora.
    pub fn fundo_atual(&self) -> Option<&str> {
        self.fundos.atual.as_ref().map(|i| i.caminho.as_str())
    }

    pub fn qtd_fundos(&self) -> usize {
        self.fundos.lista.len()
    }

    fn pedir_fundo(&mut self) {
        let n = self.fundos.lista.len();
        // Pula as que não abriram.
        for _ in 0..n {
            if !self.fundos.falhas.contains(&self.fundos.lista[self.fundos.idx]) {
                break;
            }
            self.fundos.idx = (self.fundos.idx + 1) % n;
        }
        let Some(caminho) = self.fundos.lista.get(self.fundos.idx).cloned() else { return };
        if self.fundos.falhas.contains(&caminho) || self.fundos.pedido.as_ref() == Some(&caminho) {
            return;
        }
        if self.fundos.atual.as_ref().is_some_and(|a| a.caminho == caminho) {
            return;
        }
        self.fundos.pedido = Some(caminho.clone());
        let caixa = self.fundos.caixa.clone();
        std::thread::spawn(move || {
            // SAFETY: COM nesta thread só para o WIC.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let r = decodificar(&caminho);
            caixa.lock().unwrap_or_else(|e| e.into_inner()).push((caminho, r));
        });
    }

    /// Recebe as imagens decodificadas, cuida do rodízio e da troca suave; `true` se a tela precisa ser redesenhada.
    pub fn tick_fundos(&mut self) -> bool {
        let entregues: Vec<_> = std::mem::take(&mut *self.fundos.caixa.lock().unwrap_or_else(|e| e.into_inner()));
        let mut sujo = false;
        for (caminho, r) in entregues {
            if self.fundos.pedido.as_ref() != Some(&caminho) {
                continue;
            }
            self.fundos.pedido = None;
            match r {
                Ok(img) => {
                    self.fundos.anterior = self.fundos.atual.take();
                    self.fundos.atual = Some(Arc::new(img));
                    self.fundos.troca = Some(Instant::now());
                    self.fundos.trocou = Instant::now();
                    sujo = true;
                }
                Err(_) => {
                    self.fundos.falhas.insert(caminho);
                    if self.fundos.lista.len() > 1 {
                        self.fundos.idx = (self.fundos.idx + 1) % self.fundos.lista.len();
                        self.pedir_fundo();
                    }
                }
            }
        }
        if self.fundos.lista.len() > 1 && self.fundos.pedido.is_none() && self.fundos.trocou.elapsed() >= RODIZIO {
            self.fundos.trocou = Instant::now();
            self.proximo_fundo();
        }
        if let Some(t) = self.fundos.troca {
            sujo = true;
            if t.elapsed() >= TROCA {
                self.fundos.troca = None;
                self.fundos.anterior = None;
                let vivos: Vec<String> = self.fundos.atual.iter().map(|i| i.caminho.clone()).collect();
                self.bitmaps.borrow_mut().retain(|k, _| vivos.contains(k));
            }
        }
        sujo
    }

    /// As duas imagens (nítida e desfocada) de `img` no formato do Direct2D, criadas na primeira vez que aparecem.
    fn bitmaps_de(&self, img: &Imagem) -> Option<(ID2D1Bitmap, ID2D1Bitmap)> {
        if let Some(b) = self.bitmaps.borrow().get(&img.caminho) {
            return Some(b.clone());
        }
        let a = self.alvo.as_ref()?;
        let criar = |p: &Pixels| -> Option<ID2D1Bitmap> {
            let props = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            // SAFETY: os pixels são nossos e têm w*h*4 bytes; o Direct2D copia na criação.
            unsafe {
                a.CreateBitmap(D2D_SIZE_U { width: p.w, height: p.h }, Some(p.bgra.as_ptr().cast()), p.w * 4, &props).ok()
            }
        };
        let par = (criar(&img.nitida)?, criar(&img.borrada)?);
        self.bitmaps.borrow_mut().insert(img.caminho.clone(), par.clone());
        Some(par)
    }

    /// Desenha a logo oficial "AN" (embutida em `assets/acontese.ico`) centralizada dentro de `r`.
    pub fn logo_marca(&self, r: Ret) {
        let bmp = {
            let mut cache = self.logo_an.borrow_mut();
            if cache.is_none()
                && let Some(a) = &self.alvo
                && let Some(png) = extrair_png_maior_do_ico(LOGO_ICO)
                && let Some(px) = decodificar_png_memoria(png)
            {
                let props = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                };
                // SAFETY: `px.bgra` tem exatamente `w * h * 4` bytes em PBGRA e é copiado pelo Direct2D.
                if let Ok(b) = unsafe {
                    a.CreateBitmap(D2D_SIZE_U { width: px.w, height: px.h }, Some(px.bgra.as_ptr().cast()), px.w * 4, &props)
                } {
                    *cache = Some(b);
                }
            }
            cache.clone()
        };
        let Some(bmp) = bmp else { return };
        // SAFETY: `bmp` pertence ao render target atual.
        let size = unsafe { bmp.GetSize() };
        if size.width <= 0.0 || size.height <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let s = (r.w / size.width).min(r.h / size.height);
        let dw = size.width * s;
        let dh = size.height * s;
        let dest = Ret::new(r.x + (r.w - dw) / 2.0, r.y + (r.h - dh) / 2.0, dw, dh);
        // SAFETY: desenho do bitmap em alvo aberto.
        unsafe {
            if let Some(a) = &self.alvo {
                a.DrawBitmap(&bmp, Some(&dest.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    }

    /// Desenha a parte `parte` do fundo da janela `janela` (a imagem atual, com a troca suave da anterior, ou o pôr do
    /// sol desenhado quando não há imagem).
    pub fn fundo(&self, janela: Ret, parte: Ret, enq: Enquadra, borrada: bool, opacidade: f32) {
        let t = self.fundos.troca.map_or(1.0, |t| (t.elapsed().as_secs_f32() / TROCA.as_secs_f32()).clamp(0.0, 1.0));
        let t = t * t * (3.0 - 2.0 * t);
        let atual = self.fundos.atual.as_deref();
        let anterior = self.fundos.anterior.as_deref();
        match (anterior, atual) {
            (_, None) => {
                // Sem imagem: o pôr do sol, e por cima o que ainda está sumindo.
                self.recortar(parte);
                self.cenario(janela, !borrada, opacidade);
                self.soltar();
                if let Some(ant) = anterior {
                    self.imagem(ant, janela, parte, enq, borrada, opacidade * (1.0 - t));
                }
            }
            (ant, Some(at)) => {
                if t < 1.0 {
                    match ant {
                        Some(ant) => self.imagem(ant, janela, parte, enq, borrada, opacidade),
                        None => {
                            self.recortar(parte);
                            self.cenario(janela, !borrada, opacidade);
                            self.soltar();
                        }
                    }
                }
                self.imagem(at, janela, parte, enq, borrada, opacidade * t);
            }
        }
    }

    fn imagem(&self, img: &Imagem, janela: Ret, parte: Ret, enq: Enquadra, borrada: bool, opacidade: f32) {
        if opacidade <= 0.002 {
            return;
        }
        let Some((nitida, borr)) = self.bitmaps_de(img) else { return };
        let Some(a) = &self.alvo else { return };
        let (iw, ih) = (img.nitida.w as f32, img.nitida.h as f32);
        let (ox, oy, s, solta) = enquadrar(&img.caminho, iw, ih, janela, enq);
        let (dw, dh) = (iw * s, ih * s);
        // Só o pedaço de `parte` que a imagem cobre (um recorte de origem fora do bitmap faria o Direct2D esticá-lo).
        let (x0, y0) = (parte.x.max(ox), parte.y.max(oy));
        let (x1, y1) = (parte.direita().min(ox + dw), parte.baixo().min(oy + dh));
        if x1 > x0 && y1 > y0 {
            let destino = Ret::new(x0, y0, x1 - x0, y1 - y0);
            let (bmp, escala) = if borrada { (&borr, img.borrada.w as f32 / iw) } else { (&nitida, 1.0) };
            // O trecho da imagem que cai em `destino`, em pixels do bitmap usado.
            let origem = D2D_RECT_F {
                left: ((destino.x - ox) / s) * escala,
                top: ((destino.y - oy) / s) * escala,
                right: ((destino.direita() - ox) / s) * escala,
                bottom: ((destino.baixo() - oy) / s) * escala,
            };
            // SAFETY: desenho da imagem no alvo aberto.
            unsafe {
                a.DrawBitmap(bmp, Some(&destino.d2d()), opacidade, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&origem));
            }
        }
        // A imagem que não cobre a janela some suavemente no escuro em vez de terminar numa borda reta.
        if solta {
            let img_r = Ret::new(ox, oy, dw, dh);
            self.recortar(parte);
            if ox > janela.x {
                let faixa = (dw * 0.34).min(420.0);
                self.esmaecer("arte_borda_esq", Ret::new(ox - 1.0, oy, faixa + 1.0, dh), (ox, 0.0), (ox + faixa, 0.0), opacidade);
            }
            if img_r.baixo() < janela.baixo() {
                let faixa = (dh * 0.3).min(260.0);
                let y0 = img_r.baixo() - faixa;
                self.esmaecer("arte_borda_baixo", Ret::new(ox, y0, dw, faixa + 1.0), (0.0, img_r.baixo()), (0.0, y0), opacidade);
            }
            self.soltar();
        }
    }

    /// Um degradê do fundo opaco (em `de`) ao transparente (em `ate`), com a opacidade `alfa`.
    fn esmaecer(&self, nome: &'static str, r: Ret, de: (f32, f32), ate: (f32, f32), alfa: f32) {
        let Some(a) = &self.alvo else { return };
        let paradas = [(0.0, Cor::hex(0x0D0816)), (0.4, Cor::hex(0x0D0816).a(0.8)), (1.0, Cor::hex(0x0D0816).a(0.0))];
        let Some(g) = self.gradiente(nome, &paradas) else { return };
        // SAFETY: pincel e alvo abertos.
        unsafe {
            g.SetOpacity(alfa);
            g.SetStartPoint(Vector2::new(de.0, de.1));
            g.SetEndPoint(Vector2::new(ate.0, ate.1));
            a.FillRectangle(&r.d2d(), &g);
        }
    }

    /// O pôr do sol de Leonida desenhado em código (céu, sol listrado, mar e palmeiras): o fundo quando não há imagem.
    /// A versão de trás do vidro (`nitido` falso) leva só as formas grandes, sem linhas finas que vazariam no desfoque.
    fn cenario(&self, r: Ret, nitido: bool, opacidade: f32) {
        let ceu: [(f32, Cor); 5] = [
            (0.0, Cor::hex(0x120726)),
            (0.42, Cor::hex(0x3B1252)),
            (0.62, Cor::hex(0x8A2A73)),
            (0.8, Cor::hex(0xE0487A)),
            (1.0, Cor::hex(0xFF8A4C)),
        ];
        let sol: [(f32, Cor); 2] = [(0.0, Cor::hex(0xFFD36E)), (1.0, Cor::hex(0xFF4D8D))];
        let mar: [(f32, Cor); 3] = [(0.0, Cor::hex(0x6A2366)), (0.2, Cor::hex(0x2A0F3E)), (1.0, Cor::hex(0x0D0816))];
        let horiz = r.y + r.h * 0.64;
        let ceu_r = Ret::new(r.x, r.y, r.w, horiz - r.y);
        let ok = self.camada(r, opacidade);
        self.degrade("cenario_ceu", &ceu, ceu_r, 0.0, (r.x, r.y), (r.x, horiz));
        // Sol listrado, cortado no horizonte.
        let (cx, cy, raio) = (r.x + r.w * 0.72, horiz - r.h * 0.06, r.h * 0.2);
        self.brilho("cenario_halo", Cor::hex(0xFF7A6A), cx, cy, raio * 2.1, 0.35);
        self.recortar(ceu_r);
        if let Some(a) = &self.alvo
            && let Some(g) = self.gradiente("cenario_sol", &sol)
        {
            // SAFETY: desenho no alvo aberto.
            unsafe {
                g.SetStartPoint(Vector2::new(cx, cy - raio));
                g.SetEndPoint(Vector2::new(cx, cy + raio));
                a.FillEllipse(&D2D1_ELLIPSE { point: Vector2::new(cx, cy), radiusX: raio, radiusY: raio }, &g);
            }
        }
        let mut y = if nitido { cy - raio * 0.05 } else { horiz };
        let mut faixa = raio * 0.035;
        while y < horiz {
            let fr = Ret::new(cx - raio - 2.0, y, raio * 2.0 + 4.0, faixa);
            self.degrade("cenario_ceu", &ceu, fr, 0.0, (r.x, r.y), (r.x, horiz));
            y += faixa + raio * 0.11;
            faixa *= 1.32;
        }
        self.soltar();
        // Mar com o reflexo do sol.
        let mar_r = Ret::new(r.x, horiz, r.w, r.baixo() - horiz);
        self.degrade("cenario_mar", &mar, mar_r, 0.0, (r.x, horiz), (r.x, r.baixo()));
        if !nitido {
            if ok {
                self.fim_camada();
            }
            return;
        }
        self.retangulo(Ret::new(r.x, horiz - 0.5, r.w, 1.5), Cor::hex(0xFFB08A).a(0.35));
        for i in 0..7 {
            let f = i as f32 / 7.0;
            let ry = horiz + 6.0 + f * f * (r.baixo() - horiz) * 0.8;
            let largura = raio * (1.4 - f * 0.9);
            self.retangulo(Ret::new(cx - largura * 0.5, ry, largura, 2.0 + f * 3.0), Cor::hex(0xFF7A8A).a(0.32 * (1.0 - f)));
        }
        {
            let cor = Cor::hex(0x0B0614);
            self.palmeira(r.x + r.w * 0.93, horiz + r.h * 0.12, r.h * 0.78, false, cor);
            self.palmeira(r.x + r.w * 0.83, horiz + r.h * 0.06, r.h * 0.52, true, cor);
            self.palmeira(r.x + r.w * 0.36, horiz + r.h * 0.1, r.h * 0.46, true, cor.a(0.92));
        }
        if ok {
            self.fim_camada();
        }
    }

    fn palmeira(&self, x: f32, y: f32, altura: f32, espelhar: bool, cor: Cor) {
        let (Some(a), Some(b), Some(geo)) = (&self.alvo, &self.solido, &self.palmeira) else { return };
        let m = Matrix3x2 { M11: if espelhar { -altura } else { altura }, M12: 0.0, M21: 0.0, M22: altura, M31: x, M32: y };
        // SAFETY: desenho no alvo aberto; a transformação volta à identidade em seguida.
        unsafe {
            b.SetColor(&cor.d2d());
            a.SetTransform(&m);
            a.FillGeometry(geo, b, None::<&ID2D1Brush>);
            a.SetTransform(&Matrix3x2::identity());
        }
    }

    // ---------------------------------------------------------------------------------------------------------
    // Texto
    // ---------------------------------------------------------------------------------------------------------

    fn formato(&self, e: Estilo) -> Option<IDWriteTextFormat> {
        if let Some(f) = self.formatos.borrow().get(&e) {
            return Some(f.clone());
        }
        let (familia, tamanho, peso, largura, _) = e.spec();
        let nome = match familia {
            Familia::Titulos => "Bahnschrift",
            Familia::Texto => self.familia_texto,
            Familia::Icones => self.familia_icones,
            Familia::Mono => "Consolas",
        };
        // SAFETY: formato de texto do DirectWrite; uma família que falta cai na do sistema.
        let f = unsafe {
            let f = self
                .dw
                .CreateTextFormat(
                    &HSTRING::from(nome),
                    None,
                    DWRITE_FONT_WEIGHT(peso),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH(largura),
                    tamanho,
                    w!("pt-BR"),
                )
                .ok()?;
            let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            f
        };
        self.formatos.borrow_mut().insert(e, f.clone());
        Some(f)
    }

    fn reticencia(&self, e: Estilo, f: &IDWriteTextFormat) -> Option<IDWriteInlineObject> {
        if let Some(r) = self.reticencias.borrow().get(&e) {
            return Some(r.clone());
        }
        // SAFETY: o "…" do DirectWrite para cortar texto longo.
        let r = unsafe { self.dw.CreateEllipsisTrimmingSign(f) }.ok()?;
        self.reticencias.borrow_mut().insert(e, r.clone());
        Some(r)
    }

    fn layout(&self, texto: &str, e: Estilo, largura: f32, alinha: Alinha, quebra: bool) -> Option<IDWriteTextLayout> {
        let chave = Chave { texto: texto.to_owned(), estilo: e, largura: (largura * 4.0) as u32, alinha, quebra };
        if let Some((l, usado)) = self.layouts.borrow_mut().get_mut(&chave) {
            *usado = self.quadro;
            return Some(l.clone());
        }
        let f = self.formato(e)?;
        let wide: Vec<u16> = texto.encode_utf16().collect();
        // SAFETY: layout do DirectWrite sobre o texto nosso.
        let l = unsafe {
            let l = self.dw.CreateTextLayout(&wide, &f, largura.max(1.0), 4096.0).ok()?;
            let _ = l.SetTextAlignment(match alinha {
                Alinha::Esq => DWRITE_TEXT_ALIGNMENT_LEADING,
                Alinha::Centro => DWRITE_TEXT_ALIGNMENT_CENTER,
                Alinha::Dir => DWRITE_TEXT_ALIGNMENT_TRAILING,
            });
            let _ = l.SetWordWrapping(if quebra { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if !quebra && let Some(sinal) = self.reticencia(e, &f) {
                let corte = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                let _ = l.SetTrimming(&corte, &sinal);
            }
            let espaco = e.spec().4;
            if espaco > 0.0
                && let Ok(l1) = l.cast::<IDWriteTextLayout1>()
            {
                let faixa = DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 };
                let _ = l1.SetCharacterSpacing(espaco / 2.0, espaco / 2.0, 0.0, faixa);
            }
            l
        };
        self.layouts.borrow_mut().insert(chave, (l.clone(), self.quadro));
        Some(l)
    }

    /// Uma linha de texto em `r` (cortada com "…" se não couber); volta a largura e a altura do texto.
    pub fn texto(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> (f32, f32) {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return (0.0, 0.0) };
        let Some(l) = self.layout(s, e, r.w, al, false) else { return (0.0, 0.0) };
        // SAFETY: desenho no alvo aberto.
        unsafe {
            b.SetColor(&cor.d2d());
            a.DrawTextLayout(Vector2::new(r.x, r.y), &l, b, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        medidas(&l)
    }

    /// Uma linha de texto centrada na vertical em `r`.
    pub fn texto_meio(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> (f32, f32) {
        let (_, th) = self.medir(s, e);
        self.texto(s, e, Ret::new(r.x, r.y + ((r.h - th) * 0.5).max(0.0), r.w, th.max(1.0)), al, cor)
    }

    /// Uma linha de texto pintada com o degradê `nome` na direção de `de` para `ate` (coordenadas da janela).
    #[allow(clippy::too_many_arguments)]
    pub fn texto_degrade(&self, s: &str, e: Estilo, r: Ret, al: Alinha, nome: &'static str, paradas: &[(f32, Cor)], de: (f32, f32), ate: (f32, f32)) {
        let Some(a) = &self.alvo else { return };
        let (Some(l), Some(g)) = (self.layout(s, e, r.w, al, false), self.gradiente(nome, paradas)) else { return };
        // SAFETY: idem.
        unsafe {
            g.SetStartPoint(Vector2::new(de.0, de.1));
            g.SetEndPoint(Vector2::new(ate.0, ate.1));
            a.DrawTextLayout(Vector2::new(r.x, r.y), &l, &g, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
    }

    /// Texto em várias linhas na largura de `r`; volta a altura usada.
    pub fn paragrafo(&self, s: &str, e: Estilo, r: Ret, cor: Cor) -> f32 {
        let (Some(a), Some(b)) = (&self.alvo, &self.solido) else { return 0.0 };
        let Some(l) = self.layout(s, e, r.w, Alinha::Esq, true) else { return 0.0 };
        // SAFETY: idem.
        unsafe {
            b.SetColor(&cor.d2d());
            a.DrawTextLayout(Vector2::new(r.x, r.y), &l, b, D2D1_DRAW_TEXT_OPTIONS_NONE);
        }
        medidas(&l).1
    }

    /// A altura que `s` ocupa em várias linhas na largura `largura`.
    pub fn altura_paragrafo(&self, s: &str, e: Estilo, largura: f32) -> f32 {
        self.layout(s, e, largura, Alinha::Esq, true).map_or(0.0, |l| medidas(&l).1)
    }

    /// A largura e a altura de `s` numa linha.
    pub fn medir(&self, s: &str, e: Estilo) -> (f32, f32) {
        self.layout(s, e, 4096.0, Alinha::Esq, false).map_or((0.0, 0.0), |l| medidas(&l))
    }
}

/// A faixa do título no Início (`telas::inicio`): o centro e a altura máxima do logo da arte do jogo, em DIPs a partir
/// do topo da janela. A grade de painéis começa logo abaixo (em ~260).
const LOGO_HEROI: (f32, f32) = (142.0, 184.0);

/// Até onde vai o "ACONTESE NVIDIA" do herói, em DIPs a partir da borda esquerda da janela (216 da barra lateral +
/// 32 de margem + ~462 do título): em janelas estreitas o logo encolhe para ficar à direita daqui (com folga), em vez
/// de passar por cima do título.
const FIM_TITULO_HEROI: f32 = 712.0;

/// Onde a imagem `iw` x `ih` vai na janela: origem, escala e se ela deixa parte da janela descoberta.
///
/// A arte oficial do jogo no Início fica no alto à direita, com o logo inteiro na faixa do título (ao lado do nome e
/// do JOGAR, acima da grade de painéis), e some no escuro à esquerda e embaixo; as outras imagens (e as telas com
/// fundo desfocado) cobrem a janela inteira.
fn enquadrar(caminho: &str, iw: f32, ih: f32, janela: Ret, enq: Enquadra) -> (f32, f32, f32, bool) {
    let arte_do_jogo = caminho.to_ascii_lowercase().ends_with("xbs_splash.png");
    if matches!(enq, Enquadra::Heroi) && arte_do_jogo {
        // No xbs_splash.png o logo ocupa 33% x 46% da imagem, com o centro em (50,5%, 54%).
        let (logo_w, logo_h, logo_cx, logo_cy) = (0.333, 0.463, 0.505, 0.54);
        let (centro_y, altura) = LOGO_HEROI;
        let livre = (janela.w - 216.0).max(janela.w * 0.5);
        let ao_lado_do_titulo = (janela.direita() - 48.0 - (janela.x + FIM_TITULO_HEROI + 28.0)).max(120.0);
        let s = (altura / (ih * logo_h)).min((livre * 0.3).min(ao_lado_do_titulo) / (iw * logo_w));
        let (dw, dh) = (iw * s, ih * s);
        let cx = janela.direita() - 48.0 - iw * logo_w * s / 2.0;
        let cy = janela.y + centro_y;
        let ox = (cx - logo_cx * dw).max(janela.direita() - dw);
        let oy = (cy - logo_cy * dh).min(janela.y);
        let solta = ox > janela.x + 0.5 || oy + dh < janela.baixo() - 0.5;
        return (ox, oy, s, solta);
    }
    let capa = (janela.w / iw).max(janela.h / ih);
    let zoom = if matches!(enq, Enquadra::Centro) { 1.08 } else { 1.0 };
    let s = capa * zoom;
    let (dw, dh) = (iw * s, ih * s);
    let ox = (janela.x + (janela.w - dw) / 2.0).clamp(janela.direita() - dw, janela.x);
    let oy = (janela.y + (janela.h - dh) / 2.0).clamp(janela.baixo() - dh, janela.y);
    (ox, oy, s, false)
}

// -------------------------------------------------------------------------------------------------------------
// Decodificação das imagens (thread à parte)
// -------------------------------------------------------------------------------------------------------------

fn extrair_png_maior_do_ico(ico: &[u8]) -> Option<&[u8]> {
    if ico.len() < 6 || ico[0..4] != [0, 0, 1, 0] {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut best: Option<&[u8]> = None;
    for i in 0..count {
        let base = 6 + i * 16;
        if base + 16 > ico.len() {
            break;
        }
        let size = u32::from_le_bytes([ico[base + 8], ico[base + 9], ico[base + 10], ico[base + 11]]) as usize;
        let off = u32::from_le_bytes([ico[base + 12], ico[base + 13], ico[base + 14], ico[base + 15]]) as usize;
        if let Some(slice) = off.checked_add(size).and_then(|end| ico.get(off..end))
            && slice.starts_with(b"\x89PNG\r\n\x1a\n")
            && best.is_none_or(|b| slice.len() > b.len())
        {
            best = Some(slice);
        }
    }
    best
}

fn decodificar_png_memoria(png: &[u8]) -> Option<Pixels> {
    // SAFETY: WIC na thread da UI (COM já inicializado) lendo slice em memória durante esta chamada.
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(png).ok()?;
        let dec = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let quadro = dec.GetFrame(0).ok()?;
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(&quadro, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let mut bgra = vec![0u8; w as usize * h as usize * 4];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut bgra).ok()?;
        Some(Pixels { w, h, bgra })
    }
}

fn decodificar(caminho: &str) -> Result<Imagem, String> {
    let txt = |e: windows::core::Error| e.message();
    // SAFETY: WIC na thread que chamou (COM já iniciado); tudo aqui é nosso.
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(txt)?;
        let dec = wic
            .CreateDecoderFromFilename(&HSTRING::from(caminho), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
            .map_err(txt)?;
        let quadro = dec.GetFrame(0).map_err(txt)?;
        let conv = wic.CreateFormatConverter().map_err(txt)?;
        conv.Initialize(&quadro, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeMedianCut)
            .map_err(txt)?;
        let (mut w, mut h) = (0u32, 0u32);
        conv.GetSize(&mut w, &mut h).map_err(txt)?;
        if w < 8 || h < 8 {
            return Err("imagem pequena demais".to_owned());
        }
        // Imagens enormes (fotos em 4K ou mais) são reduzidas: a janela nunca precisa de mais que isso.
        let escala = (2560.0 / w as f32).min(1600.0 / h as f32).min(1.0);
        let (nw, nh) = (((w as f32 * escala).round() as u32).max(8), ((h as f32 * escala).round() as u32).max(8));
        let nitida = ler_pixels(&wic, &conv, (w, h), (nw, nh)).map_err(txt)?;
        let mut borrada = ler_pixels(&wic, &conv, (w, h), ((nw / 4).max(8), (nh / 4).max(8))).map_err(txt)?;
        desfocar(&mut borrada, 6, 3);
        Ok(Imagem { caminho: caminho.to_owned(), nitida, borrada })
    }
}

/// Os pixels de `fonte` no tamanho `novo` (reduzidos pelo WIC quando diferente do original).
unsafe fn ler_pixels(wic: &IWICImagingFactory, fonte: &IWICFormatConverter, orig: (u32, u32), novo: (u32, u32)) -> windows::core::Result<Pixels> {
    let (nw, nh) = novo;
    let mut bgra = vec![0u8; nw as usize * nh as usize * 4];
    // SAFETY: o buffer tem exatamente nw*nh*4 bytes e o passo é nw*4.
    unsafe {
        if orig == novo {
            fonte.CopyPixels(std::ptr::null(), nw * 4, &mut bgra)?;
        } else {
            let sc = wic.CreateBitmapScaler()?;
            sc.Initialize(fonte, nw, nh, WICBitmapInterpolationModeFant)?;
            sc.CopyPixels(std::ptr::null(), nw * 4, &mut bgra)?;
        }
    }
    Ok(Pixels { w: nw, h: nh, bgra })
}

/// Desfoque por caixas (`passes` vezes na horizontal e na vertical): com 3 passes fica bem perto do gaussiano.
fn desfocar(img: &mut Pixels, raio: usize, passes: usize) {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut tmp = vec![0u8; img.bgra.len()];
    for _ in 0..passes {
        caixa(&img.bgra, &mut tmp, w, h, raio, true);
        caixa(&tmp, &mut img.bgra, w, h, raio, false);
    }
}

fn caixa(src: &[u8], dst: &mut [u8], w: usize, h: usize, raio: usize, horizontal: bool) {
    let (linhas, compr) = if horizontal { (h, w) } else { (w, h) };
    let div = (2 * raio + 1) as u32;
    let idx = |l: usize, i: usize| if horizontal { (l * w + i) * 4 } else { (i * w + l) * 4 };
    for l in 0..linhas {
        for c in 0..4 {
            let px = |i: isize| src[idx(l, i.clamp(0, compr as isize - 1) as usize) + c] as u32;
            let mut soma: u32 = (-(raio as isize)..=raio as isize).map(px).sum();
            for i in 0..compr {
                dst[idx(l, i) + c] = ((soma + div / 2) / div) as u8;
                soma += px(i as isize + raio as isize + 1);
                soma -= px(i as isize - raio as isize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desfoque_mantem_imagem_lisa() {
        let mut p = Pixels { w: 16, h: 9, bgra: vec![200; 16 * 9 * 4] };
        desfocar(&mut p, 3, 3);
        assert!(p.bgra.iter().all(|&v| v == 200));
    }

    #[test]
    fn desfoque_espalha_um_ponto() {
        let mut p = Pixels { w: 21, h: 21, bgra: vec![0; 21 * 21 * 4] };
        let centro = (10 * 21 + 10) * 4;
        p.bgra[centro..centro + 4].copy_from_slice(&[255, 255, 255, 255]);
        desfocar(&mut p, 2, 1);
        assert!(p.bgra[centro] < 255);
        assert!(p.bgra[(10 * 21 + 12) * 4] > 0);
        assert_eq!(p.bgra[0], 0);
    }

    #[test]
    fn arte_do_jogo_deixa_o_logo_inteiro_na_faixa_do_titulo() {
        for (w, h) in [(960.0, 620.0), (1180.0, 740.0), (1366.0, 728.0), (1920.0, 1040.0), (2560.0, 1400.0)] {
            let janela = Ret::new(0.0, 0.0, w, h);
            let (ox, oy, s, _) = enquadrar("G:\\Jogo\\xbs_splash.png", 1920.0, 1080.0, janela, Enquadra::Heroi);
            let (dw, dh) = (1920.0 * s, 1080.0 * s);
            // Logo (em pixels da imagem: x 600..1240, y 335..835) na metade direita da área ao lado do menu, abaixo dos
            // botões da janela e acima da grade de painéis (que começa em ~260).
            let (l, r) = (ox + 600.0 / 1920.0 * dw, ox + 1240.0 / 1920.0 * dw);
            let (t, b) = (oy + 335.0 / 1080.0 * dh, oy + 835.0 / 1080.0 * dh);
            assert!(l > 216.0 + (w - 216.0) * 0.45 && r < w - 40.0, "{w}x{h}: logo em x {l}..{r}");
            // Nunca por cima do "ACONTESE NVIDIA", nem na janela mínima.
            assert!(l >= FIM_TITULO_HEROI + 8.0, "{w}x{h}: logo começa em {l}, em cima do título");
            assert!(t > 40.0 && b < 252.0, "{w}x{h}: logo em y {t}..{b}");
            // Sem faixa vazia em cima nem à direita.
            assert!(oy <= 0.0 && ox + dw >= w);
        }
        // As outras imagens cobrem a janela.
        let (ox, oy, s, solta) = enquadrar("C:\\fundos\\a.jpg", 1920.0, 1080.0, Ret::new(0.0, 0.0, 1180.0, 740.0), Enquadra::Heroi);
        assert!(!solta && ox <= 0.0 && oy <= 0.0 && 1920.0 * s >= 1180.0 && 1080.0 * s >= 740.0);
    }

    #[test]
    fn curva_suave_passa_pelos_pontos_e_nao_sai_da_area() {
        let pts = [(0.0, 50.0), (10.0, 0.0), (20.0, 100.0), (30.0, 0.0), (40.0, 60.0)];
        let segs = curva_suave(&pts, 0.0, 100.0);
        assert_eq!(segs.len(), pts.len() - 1);
        for (i, s) in segs.iter().enumerate() {
            // Cada segmento termina no ponto seguinte e os controles ficam entre os dois pontos e dentro da área.
            assert_eq!(s[2], pts[i + 1]);
            for c in [s[0], s[1]] {
                assert!(c.0 >= pts[i].0 && c.0 <= pts[i + 1].0, "controle fora do intervalo: {c:?}");
                assert!((0.0..=100.0).contains(&c.1), "controle fora da área: {c:?}");
            }
        }
        assert!(curva_suave(&pts[..1], 0.0, 100.0).is_empty());
    }

    #[test]
    fn cor_no_degrade_mistura_as_paradas() {
        let p = [(0.0, Cor(0.0, 0.0, 0.0, 1.0)), (0.5, Cor(1.0, 0.0, 0.0, 1.0)), (1.0, Cor(1.0, 1.0, 0.0, 1.0))];
        assert_eq!(cor_no_degrade(&p, -1.0), p[0].1);
        assert_eq!(cor_no_degrade(&p, 0.25), Cor(0.5, 0.0, 0.0, 1.0));
        assert_eq!(cor_no_degrade(&p, 0.75), Cor(1.0, 0.5, 0.0, 1.0));
        assert_eq!(cor_no_degrade(&p, 2.0), p[2].1);
    }

    #[test]
    fn ret_centro_e_bordas() {
        let r = Ret::new(10.0, 20.0, 100.0, 40.0);
        assert_eq!(r.direita(), 110.0);
        assert_eq!(r.baixo(), 60.0);
        assert_eq!(r.centro_y(), 40.0);
        assert!(r.contem(10.0, 20.0) && !r.contem(110.0, 20.0));
    }

    #[test]
    fn logo_ico_embutido_contem_png_256() {
        let png = extrair_png_maior_do_ico(LOGO_ICO).expect("PNG dentro de acontese.ico");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(png.len() >= 24 && &png[12..16] == b"IHDR");
        let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
        let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
        assert_eq!((w, h), (256, 256));
    }
}
