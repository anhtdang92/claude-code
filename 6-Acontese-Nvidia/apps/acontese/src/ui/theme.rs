//! A identidade visual "Leonida" (roxo da noite, pôr do sol rosa→laranja) e os componentes da tela em Direct2D:
//! painéis de vidro, botões, seletores, chaves, avisos, os gráficos e as peças do Início (pílulas, selos, caixas de
//! números, barras de uso e o indicador ao vivo).

use super::gfx::{Alinha, Cor, Enquadra, Estilo, Gfx, PaletaGrafico, Ret};

pub const FUNDO: Cor = Cor::hex(0x0D0816);
pub const PAINEL: Cor = Cor::hex(0x170E28).a(0.70);
pub const PAINEL_FORTE: Cor = Cor::hex(0x1A1030).a(0.90);
pub const LATERAL: Cor = Cor::hex(0x100A1C).a(0.68);
pub const LINHA: Cor = Cor(1.0, 1.0, 1.0, 0.055);
pub const BORDA: Cor = Cor(1.0, 1.0, 1.0, 0.09);
pub const BORDA_FORTE: Cor = Cor(1.0, 1.0, 1.0, 0.16);
pub const REALCE: Cor = Cor(1.0, 1.0, 1.0, 0.05);
pub const TEXTO: Cor = Cor::hex(0xF6F1FF);
pub const TEXTO_DIM: Cor = Cor::hex(0xC3B6DC);
pub const TEXTO_SUAVE: Cor = Cor::hex(0x8C7FA8);
pub const ESCURO: Cor = Cor::hex(0x1C0A12);

pub const ROSA: Cor = Cor::hex(0xFF4D8D);
pub const CORAL: Cor = Cor::hex(0xFF6F6A);
pub const LARANJA: Cor = Cor::hex(0xFF9A3C);
pub const CIANO: Cor = Cor::hex(0x3FD0F0);
pub const VERDE: Cor = Cor::hex(0x4ADE80);
pub const AMARELO: Cor = Cor::hex(0xFBBF24);
pub const VERMELHO: Cor = Cor::hex(0xF87171);

pub const AZUL: Cor = Cor::hex(0x4F8BFF);
pub const ROXO: Cor = Cor::hex(0xA66BFF);
/// O verde da NVIDIA (o "NVIDIA" do nome e o selo do Performance Center).
pub const VERDE_NVIDIA: Cor = Cor::hex(0x76B900);

/// O degradê do pôr do sol, da esquerda para a direita.
pub const POR_DO_SOL: [(f32, Cor); 3] = [(0.0, ROSA), (0.55, CORAL), (1.0, LARANJA)];
/// Os degradês das barras de uso (`Gfx::barra_gradiente`).
pub const DEGRADE_AZUL_ROXO: [(f32, Cor); 2] = [(0.0, AZUL), (1.0, ROXO)];
pub const DEGRADE_VERDE: [(f32, Cor); 2] = [(0.0, Cor::hex(0x2FBF71)), (1.0, Cor::hex(0xA3E635))];
/// O "NVIDIA" do título, do verde da marca a um verde-limão.
pub const DEGRADE_NVIDIA: [(f32, Cor); 2] = [(0.0, VERDE_NVIDIA), (1.0, Cor::hex(0xB6F04A))];

/// A linha do FPS no Performance Center: rosa → ciano.
pub const GRAFICO_FPS: PaletaGrafico = PaletaGrafico {
    linha: "fps_linha",
    brilho: "fps_linha_brilho",
    area: "fps_area",
    ponto: "fps_ponto",
    inicio: ROSA,
    fim: CIANO,
};

/// Os ícones (Segoe Fluent Icons / Segoe MDL2 Assets).
pub mod ic {
    pub const CASA: &str = "\u{E80F}";
    pub const MONITOR: &str = "\u{E7F4}";
    pub const CONTROLE: &str = "\u{E7FC}";
    pub const PECA: &str = "\u{EA86}";
    pub const PULSO: &str = "\u{E9D9}";
    pub const ENGRENAGEM: &str = "\u{E713}";
    pub const PLAY: &str = "\u{E768}";
    pub const OK: &str = "\u{E73E}";
    pub const AVISO: &str = "\u{E7BA}";
    pub const ERRO: &str = "\u{E783}";
    pub const INFO: &str = "\u{E946}";
    pub const BAIXAR: &str = "\u{E896}";
    pub const PASTA: &str = "\u{E8B7}";
    pub const SYNC: &str = "\u{E895}";
    pub const ESQ: &str = "\u{E76B}";
    pub const DIR: &str = "\u{E76C}";
    pub const MIN: &str = "\u{E921}";
    pub const MAX: &str = "\u{E922}";
    pub const RESTAURAR: &str = "\u{E923}";
    pub const FECHAR: &str = "\u{E8BB}";
    pub const VELOCIDADE: &str = "\u{EC4A}";
    pub const GRAFICO: &str = "\u{E9D2}";
    pub const RAIO: &str = "\u{E945}";
    pub const FOTO: &str = "\u{E91B}";
    pub const AJUDA: &str = "\u{E897}";
    pub const ESCUDO: &str = "\u{EA18}";
    pub const COPIAR: &str = "\u{E8C8}";
    pub const PACOTE: &str = "\u{E7B8}";
    pub const TECLADO: &str = "\u{E765}";
    pub const MOUSE: &str = "\u{E962}";
    pub const BRILHO: &str = "\u{E706}";
    pub const ATUALIZAR: &str = "\u{E72C}";
    pub const CANCELAR: &str = "\u{E711}";
    pub const VOLTAR: &str = "\u{E72B}";
    pub const AVANCAR: &str = "\u{E72A}";
    pub const ESTRELA: &str = "\u{E734}";
    pub const ESTRELA_CHEIA: &str = "\u{E735}";
    pub const FOLHA: &str = "\u{EC0A}";
    /// O velocímetro no meio (Segoe "SpeedMedium").
    pub const VELOCIMETRO: &str = "\u{EC49}";
    pub const ABRIR: &str = "\u{E8A7}";
    pub const ARQUIVO: &str = "\u{E8E5}";
    pub const SALVAR: &str = "\u{E74E}";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NivelSaude {
    Ok,
    Aviso,
    Erro,
}

impl NivelSaude {
    pub fn cor(self) -> Cor {
        match self {
            NivelSaude::Ok => VERDE,
            NivelSaude::Aviso => AMARELO,
            NivelSaude::Erro => VERMELHO,
        }
    }
    pub fn icone(self) -> &'static str {
        match self {
            NivelSaude::Ok => ic::OK,
            NivelSaude::Aviso => ic::AVISO,
            NivelSaude::Erro => ic::ERRO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstiloBotao {
    /// O degradê do pôr do sol: a ação principal da tela.
    Principal,
    /// Vidro claro: ações comuns.
    Secundario,
    /// Ciano: ações de destaque que não são a principal.
    Destaque,
    Aviso,
    /// Só o texto: ações discretas (pular, voltar).
    Fantasma,
}

/// Um painel de vidro com sombra (o fundo de trás aparece escurecido).
pub fn painel(gfx: &Gfx, r: Ret, raio: f32) {
    gfx.sombra(r, raio, Cor(0.0, 0.0, 0.0, 0.5), 16.0, 6.0);
    gfx.arredondado(r, raio, PAINEL);
    gfx.contorno(r, raio, BORDA, 1.0);
    gfx.linha(r.x + raio, r.y + 1.0, r.direita() - raio, r.y + 1.0, Cor(1.0, 1.0, 1.0, 0.07), 1.0);
}

/// Um painel de vidro de verdade: dentro dele, o fundo da janela desfocado (para quando a arte atrás está nítida).
pub fn painel_vidro(gfx: &Gfx, janela: Ret, r: Ret, raio: f32, enq: Enquadra) {
    gfx.sombra(r, raio, Cor(0.0, 0.0, 0.0, 0.5), 16.0, 6.0);
    gfx.vidro(janela, r, raio, enq);
    gfx.arredondado(r, raio, Cor::hex(0x140C22).a(0.62));
    gfx.contorno(r, raio, BORDA, 1.0);
    gfx.linha(r.x + raio, r.y + 1.0, r.direita() - raio, r.y + 1.0, Cor(1.0, 1.0, 1.0, 0.08), 1.0);
}

/// O título de uma seção: ícone rosa e texto em caixa alta.
pub fn titulo_secao(gfx: &Gfx, x: f32, y: f32, w: f32, icone: &str, titulo: &str) {
    let mut tx = x;
    if !icone.is_empty() {
        gfx.texto_meio(icone, Estilo::IconeP, Ret::new(x, y, 16.0, 18.0), Alinha::Esq, ROSA);
        tx += 22.0;
    }
    gfx.texto_meio(&titulo.to_uppercase(), Estilo::Secao, Ret::new(tx, y, w - (tx - x), 18.0), Alinha::Esq, TEXTO_SUAVE);
}

fn cores_botao(estilo: EstiloBotao, hover: bool) -> (Cor, Cor, Cor) {
    match estilo {
        EstiloBotao::Principal => (CORAL, Cor(1.0, 1.0, 1.0, 0.0), ESCURO),
        EstiloBotao::Secundario => (
            Cor(1.0, 1.0, 1.0, if hover { 0.12 } else { 0.065 }),
            if hover { Cor(1.0, 1.0, 1.0, 0.26) } else { BORDA_FORTE },
            TEXTO,
        ),
        EstiloBotao::Destaque => (CIANO.a(if hover { 0.26 } else { 0.14 }), CIANO.a(if hover { 0.9 } else { 0.5 }), CIANO),
        EstiloBotao::Aviso => (AMARELO.a(if hover { 0.24 } else { 0.13 }), AMARELO.a(if hover { 0.9 } else { 0.5 }), AMARELO),
        EstiloBotao::Fantasma => (
            Cor(1.0, 1.0, 1.0, if hover { 0.07 } else { 0.0 }),
            Cor(1.0, 1.0, 1.0, 0.0),
            if hover { TEXTO } else { TEXTO_DIM },
        ),
    }
}

/// Um botão com ícone opcional (pode ser "") e texto, centrados.
pub fn botao(gfx: &Gfx, r: Ret, icone: &str, texto: &str, estilo: EstiloBotao, hover: bool, desabilitado: bool) {
    let raio = (r.h * 0.28).min(10.0);
    let cor_txt = if desabilitado {
        gfx.arredondado(r, raio, Cor(1.0, 1.0, 1.0, 0.04));
        gfx.contorno(r, raio, BORDA, 1.0);
        TEXTO_SUAVE
    } else if estilo == EstiloBotao::Principal {
        if hover {
            gfx.sombra(r, raio, ROSA.a(0.55), 12.0, 3.0);
        }
        gfx.degrade("botao_principal", &POR_DO_SOL, r, raio, (r.x, r.y), (r.direita(), r.baixo()));
        if hover {
            gfx.arredondado(r, raio, Cor(1.0, 1.0, 1.0, 0.12));
        }
        gfx.linha(r.x + raio, r.y + 1.0, r.direita() - raio, r.y + 1.0, Cor(1.0, 1.0, 1.0, 0.35), 1.0);
        ESCURO
    } else {
        let (fundo, borda, txt) = cores_botao(estilo, hover);
        gfx.arredondado(r, raio, fundo);
        if borda.3 > 0.0 {
            gfx.contorno(r, raio, borda, 1.0);
        }
        txt
    };
    conteudo_centrado(gfx, r, icone, texto, Estilo::IconeP, Estilo::Botao, cor_txt);
}

fn conteudo_centrado(gfx: &Gfx, r: Ret, icone: &str, texto: &str, e_ic: Estilo, e_tx: Estilo, cor: Cor) {
    let (tw, _) = gfx.medir(texto, e_tx);
    let (iw, _) = if icone.is_empty() { (0.0, 0.0) } else { gfx.medir(icone, e_ic) };
    let gap = if icone.is_empty() || texto.is_empty() { 0.0 } else { 8.0 };
    let total = (iw + gap + tw).min(r.w - 16.0);
    let mut x = r.x + (r.w - total) * 0.5;
    if !icone.is_empty() {
        gfx.texto_meio(icone, e_ic, Ret::new(x, r.y, iw + 2.0, r.h), Alinha::Esq, cor);
        x += iw + gap;
    }
    if !texto.is_empty() {
        gfx.texto_meio(texto, e_tx, Ret::new(x, r.y, (r.direita() - 8.0 - x).max(1.0), r.h), Alinha::Esq, cor);
    }
}

/// O botão JOGAR: grande, com o degradê do pôr do sol e brilho.
pub fn botao_jogar(gfx: &Gfx, r: Ret, icone: &str, texto: &str, dica: &str, hover: bool, desabilitado: bool) {
    let raio = 14.0;
    if desabilitado {
        gfx.arredondado(r, raio, Cor(1.0, 1.0, 1.0, 0.07));
        gfx.contorno(r, raio, BORDA_FORTE, 1.0);
    } else {
        gfx.sombra(r, raio, ROSA.a(if hover { 0.85 } else { 0.55 }), if hover { 26.0 } else { 18.0 }, 8.0);
        gfx.degrade("botao_jogar", &POR_DO_SOL, r, raio, (r.x, r.y), (r.direita(), r.baixo()));
        if hover {
            gfx.arredondado(r, raio, Cor(1.0, 1.0, 1.0, 0.1));
        }
        gfx.linha(r.x + raio, r.y + 1.2, r.direita() - raio, r.y + 1.2, Cor(1.0, 1.0, 1.0, 0.4), 1.2);
    }
    let cor = if desabilitado { TEXTO_DIM } else { ESCURO };
    let (tw, _) = gfx.medir(texto, Estilo::Jogar);
    let (dw, _) = if dica.is_empty() { (0.0, 0.0) } else { gfx.medir(dica, Estilo::Mini) };
    let total = 20.0 + 14.0 + tw + if dica.is_empty() { 0.0 } else { 10.0 + dw };
    let mut x = r.x + (r.w - total).max(0.0) * 0.5;
    gfx.texto_meio(icone, Estilo::IconeG, Ret::new(x, r.y, 24.0, r.h), Alinha::Esq, cor);
    x += 34.0;
    gfx.texto_meio(texto, Estilo::Jogar, Ret::new(x, r.y + 1.0, tw + 6.0, r.h), Alinha::Esq, cor);
    if !dica.is_empty() {
        gfx.texto_meio(dica, Estilo::Mini, Ret::new(x + tw + 10.0, r.y + 2.0, dw + 4.0, r.h), Alinha::Esq, cor.a(0.62));
    }
}

/// Um aviso de situação em pílula ("Tudo pronto para jogar"); volta o retângulo usado.
pub fn chip_status(gfx: &Gfx, x: f32, y: f32, nivel: NivelSaude, texto: &str) -> Ret {
    let (tw, _) = gfx.medir(texto, Estilo::FortePequeno);
    let r = Ret::new(x, y, tw + 46.0, 30.0);
    let c = nivel.cor();
    gfx.arredondado(r, 15.0, FUNDO.a(0.55));
    gfx.arredondado(r, 15.0, c.a(0.14));
    gfx.contorno(r, 15.0, c.a(0.45), 1.0);
    gfx.texto_meio(nivel.icone(), Estilo::IconeP, Ret::new(r.x + 12.0, r.y, 16.0, r.h), Alinha::Esq, c);
    gfx.texto_meio(texto, Estilo::FortePequeno, Ret::new(r.x + 32.0, r.y, tw + 8.0, r.h), Alinha::Esq, c);
    r
}

/// Uma etiqueta pequena com contorno ("NVIDIA", "IDEAL"); volta a largura.
pub fn etiqueta(gfx: &Gfx, x: f32, cy: f32, texto: &str, cor: Cor) -> f32 {
    let (tw, th) = gfx.medir(texto, Estilo::Mini);
    let r = Ret::new(x, cy - (th + 4.0) * 0.5, tw + 10.0, th + 4.0);
    gfx.contorno(r, 4.0, cor.a(0.6), 1.0);
    gfx.texto_meio(texto, Estilo::Mini, Ret::new(r.x + 5.0, r.y, tw + 2.0, r.h), Alinha::Esq, cor);
    r.w
}

/// A borda de foco (navegação por teclado ou controle).
pub fn foco(gfx: &Gfx, r: Ret, raio: f32) {
    gfx.contorno(r.expandir(2.0), raio + 2.0, ROSA.a(0.9), 2.0);
}

/// O fundo de uma linha de configuração (título, descrição e uma etiqueta opcional); o controle fica à direita,
/// em `largura_controle`.
#[allow(clippy::too_many_arguments)]
pub fn linha_config(gfx: &Gfx, r: Ret, titulo: &str, descricao: &str, etiq: Option<(&str, Cor)>, largura_controle: f32, hover: bool, focada: bool, primeira: bool) {
    if !primeira {
        gfx.linha(r.x + 18.0, r.y, r.direita() - 18.0, r.y, LINHA, 1.0);
    }
    if hover {
        gfx.arredondado(Ret::new(r.x + 6.0, r.y + 3.0, r.w - 12.0, r.h - 6.0), 10.0, Cor(1.0, 1.0, 1.0, 0.04));
    }
    if focada {
        foco(gfx, Ret::new(r.x + 4.0, r.y + 3.0, r.w - 8.0, r.h - 6.0), 8.0);
    }
    let lw = (r.w - largura_controle - 54.0).max(120.0);
    let (tw, th) = gfx.texto(titulo, Estilo::Forte, Ret::new(r.x + 18.0, r.y + 11.0, lw, 20.0), Alinha::Esq, TEXTO);
    if let Some((t, c)) = etiq
        && tw + 80.0 < lw
    {
        etiqueta(gfx, r.x + 18.0 + tw + 8.0, r.y + 11.0 + th * 0.5, t, c);
    }
    gfx.texto(descricao, Estilo::Pequeno, Ret::new(r.x + 18.0, r.y + 33.0, lw, 18.0), Alinha::Esq, TEXTO_SUAVE);
}

/// Botões lado a lado com as opções, alinhados à direita em `direita` e centrados em `cy`. Volta o retângulo de cada
/// opção (para os cliques).
pub fn segmentado(gfx: &Gfx, direita: f32, cy: f32, opcoes: &[String], ativo: Option<usize>, mouse: Option<(f32, f32)>) -> Vec<Ret> {
    let larguras: Vec<f32> = opcoes.iter().map(|o| gfx.medir(o, Estilo::FortePequeno).0 + 26.0).collect();
    let total: f32 = larguras.iter().sum::<f32>() + 6.0 + 2.0 * (opcoes.len().saturating_sub(1)) as f32;
    let caixa = Ret::new(direita - total, cy - 18.0, total, 36.0);
    gfx.arredondado(caixa, 10.0, Cor(0.0, 0.0, 0.0, 0.3));
    gfx.contorno(caixa, 10.0, BORDA, 1.0);
    let mut x = caixa.x + 3.0;
    let mut out = Vec::with_capacity(opcoes.len());
    for (i, (o, w)) in opcoes.iter().zip(&larguras).enumerate() {
        let r = Ret::new(x, caixa.y + 3.0, *w, caixa.h - 6.0);
        let on = ativo == Some(i);
        let hover = mouse.is_some_and(|(mx, my)| r.contem(mx, my));
        if on {
            gfx.degrade("segmento_ativo", &POR_DO_SOL, r, 7.0, (r.x, r.y), (r.direita(), r.baixo()));
        } else if hover {
            gfx.arredondado(r, 7.0, Cor(1.0, 1.0, 1.0, 0.08));
        }
        gfx.texto_meio(o, Estilo::FortePequeno, r, Alinha::Centro, if on { ESCURO } else if hover { TEXTO } else { TEXTO_DIM });
        out.push(r);
        x += w + 2.0;
    }
    out
}

/// A largura que `segmentado` vai ocupar.
pub fn largura_segmentado(gfx: &Gfx, opcoes: &[String]) -> f32 {
    opcoes.iter().map(|o| gfx.medir(o, Estilo::FortePequeno).0 + 26.0).sum::<f32>() + 6.0 + 2.0 * (opcoes.len().saturating_sub(1)) as f32
}

pub const LARGURA_SELETOR: f32 = 230.0;

/// O seletor ‹ valor ›, alinhado à direita em `direita`. Volta as setas (esquerda, direita).
pub fn seletor(gfx: &Gfx, direita: f32, cy: f32, valor: &str, mouse: Option<(f32, f32)>) -> (Ret, Ret) {
    let caixa = Ret::new(direita - LARGURA_SELETOR, cy - 18.0, LARGURA_SELETOR, 36.0);
    gfx.arredondado(caixa, 10.0, Cor(0.0, 0.0, 0.0, 0.3));
    gfx.contorno(caixa, 10.0, BORDA, 1.0);
    let esq = Ret::new(caixa.x + 3.0, caixa.y + 3.0, 32.0, caixa.h - 6.0);
    let dir = Ret::new(caixa.direita() - 35.0, caixa.y + 3.0, 32.0, caixa.h - 6.0);
    for (r, icone) in [(esq, ic::ESQ), (dir, ic::DIR)] {
        let hover = mouse.is_some_and(|(mx, my)| r.contem(mx, my));
        if hover {
            gfx.arredondado(r, 7.0, Cor(1.0, 1.0, 1.0, 0.09));
        }
        gfx.texto_meio(icone, Estilo::IconeP, r, Alinha::Centro, if hover { ROSA } else { TEXTO_DIM });
    }
    gfx.texto_meio(valor, Estilo::FortePequeno, Ret::new(esq.direita(), caixa.y, dir.x - esq.direita(), caixa.h), Alinha::Centro, TEXTO);
    (esq, dir)
}

pub const LARGURA_CHAVE: f32 = 46.0;

/// A chave liga/desliga, alinhada à direita em `direita`.
pub fn chave(gfx: &Gfx, direita: f32, cy: f32, ativo: bool, hover: bool) {
    let r = Ret::new(direita - LARGURA_CHAVE, cy - 12.0, LARGURA_CHAVE, 24.0);
    if ativo {
        gfx.degrade("chave_ligada", &POR_DO_SOL, r, 12.0, (r.x, r.y), (r.direita(), r.baixo()));
        gfx.circulo(r.direita() - 12.0, cy, 9.0, Cor(1.0, 1.0, 1.0, 1.0));
    } else {
        gfx.arredondado(r, 12.0, Cor(1.0, 1.0, 1.0, if hover { 0.18 } else { 0.12 }));
        gfx.contorno(r, 12.0, BORDA, 1.0);
        gfx.circulo(r.x + 12.0, cy, 9.0, Cor::hex(0xB9ADD0));
    }
}

/// Uma linha da lista de verificação: círculo com ícone e o texto.
pub fn item_check(gfx: &Gfx, x: f32, y: f32, w: f32, nivel: NivelSaude, texto: &str) {
    let c = nivel.cor();
    gfx.circulo(x + 10.0, y + 10.0, 10.0, c.a(0.16));
    gfx.texto_meio(nivel.icone(), Estilo::IconeP, Ret::new(x, y, 20.0, 20.0), Alinha::Centro, c);
    gfx.texto_meio(texto, Estilo::Corpo, Ret::new(x + 30.0, y, w - 30.0, 20.0), Alinha::Esq, if nivel == NivelSaude::Ok { TEXTO_DIM } else { TEXTO });
}

/// A barra de progresso; sem fração conhecida, um trecho corre de um lado para o outro (`t` em segundos).
pub fn barra_progresso(gfx: &Gfx, r: Ret, frac: Option<f32>, t: f32) {
    gfx.arredondado(r, r.h * 0.5, Cor(0.0, 0.0, 0.0, 0.4));
    gfx.contorno(r, r.h * 0.5, BORDA, 1.0);
    match frac {
        Some(f) if f > 0.005 => {
            let w = (r.w * f.clamp(0.0, 1.0)).max(r.h);
            gfx.degrade("barra_progresso", &POR_DO_SOL, Ret::new(r.x, r.y, w, r.h), r.h * 0.5, (r.x, r.y), (r.direita(), r.y));
        }
        _ => {
            let w = r.w * 0.3;
            let pos = ((t * 0.7).fract() * 1.3 - 0.3) * r.w;
            gfx.recortar(r);
            gfx.degrade("barra_progresso", &POR_DO_SOL, Ret::new(r.x + pos, r.y, w, r.h), r.h * 0.5, (r.x, r.y), (r.direita(), r.y));
            gfx.soltar();
        }
    }
}

/// A barra de rolagem fina à direita de `area`.
pub fn barra_rolagem(gfx: &Gfx, area: Ret, rolado: f32, maximo: f32) {
    if maximo <= 1.0 {
        return;
    }
    let trilho = Ret::new(area.direita() - 8.0, area.y + 6.0, 4.0, area.h - 12.0);
    let prop = (area.h / (area.h + maximo)).clamp(0.08, 1.0);
    let h = trilho.h * prop;
    let y = trilho.y + (trilho.h - h) * (rolado / maximo).clamp(0.0, 1.0);
    gfx.arredondado(Ret::new(trilho.x, y, trilho.w, h), 2.0, Cor(1.0, 1.0, 1.0, 0.22));
}

/// O aviso que aparece no canto (sucesso ou erro).
pub fn aviso(gfx: &Gfx, r: Ret, ok: bool, msg: &str) {
    let c = if ok { VERDE } else { VERMELHO };
    gfx.sombra(r, 12.0, Cor(0.0, 0.0, 0.0, 0.6), 14.0, 6.0);
    gfx.arredondado(r, 12.0, PAINEL_FORTE);
    gfx.contorno(r, 12.0, c.a(0.5), 1.0);
    gfx.arredondado(Ret::new(r.x + 8.0, r.y + 12.0, 3.0, r.h - 24.0), 1.5, c);
    gfx.circulo(r.x + 34.0, r.centro_y(), 13.0, c.a(0.16));
    gfx.texto_meio(if ok { ic::OK } else { ic::ERRO }, Estilo::IconeP, Ret::new(r.x + 21.0, r.y, 26.0, r.h), Alinha::Centro, c);
    let tw = r.w - 70.0;
    let altura = gfx.altura_paragrafo(msg, Estilo::FortePequeno, tw);
    gfx.paragrafo(msg, Estilo::FortePequeno, Ret::new(r.x + 58.0, r.y + ((r.h - altura) * 0.5).max(6.0), tw, r.h), TEXTO);
}

/// `cor` misturada com branco (para texto sobre um fundo da própria cor).
pub fn clarear(cor: Cor, quanto: f32) -> Cor {
    Cor(cor.0 + (1.0 - cor.0) * quanto, cor.1 + (1.0 - cor.1) * quanto, cor.2 + (1.0 - cor.2) * quanto, cor.3)
}

/// Uma pílula colorida pequena ("8 GB VRAM", "Sem Frame Gen"); com `halo`, ganha um brilho da própria cor. Com
/// `Alinha::Centro`, `x` é o centro. Volta o retângulo usado.
#[allow(clippy::too_many_arguments)]
pub fn pilula_cor(gfx: &Gfx, x: f32, y: f32, al: Alinha, texto: &str, cor: Cor, halo: bool) -> Ret {
    let (tw, th) = gfx.medir(texto, Estilo::Mini);
    let (w, h) = (tw + 16.0, (th + 7.0).max(18.0));
    let x0 = match al {
        Alinha::Esq => x,
        Alinha::Centro => x - w * 0.5,
        Alinha::Dir => x - w,
    };
    let r = Ret::new(x0, y, w, h);
    if halo {
        gfx.sombra(r, h * 0.5, cor.a(0.6), 9.0, 0.0);
    }
    gfx.arredondado(r, h * 0.5, FUNDO.a(0.5));
    gfx.arredondado(r, h * 0.5, cor.a(if halo { 0.28 } else { 0.17 }));
    gfx.contorno(r, h * 0.5, cor.a(0.62), 1.0);
    gfx.texto_meio(texto, Estilo::Mini, Ret::new(r.x + 8.0, r.y, tw + 2.0, r.h), Alinha::Esq, clarear(cor, 0.4));
    r
}

/// Um selo de changelog ("NOVO", "MELHORIA", "CORREÇÃO") com o canto em `(x, y)`; volta o retângulo usado.
pub fn selo(gfx: &Gfx, x: f32, y: f32, texto: &str, cor: Cor) -> Ret {
    let (tw, th) = gfx.medir(texto, Estilo::Mini);
    let r = Ret::new(x, y, tw + 12.0, th + 5.0);
    gfx.arredondado(r, 4.0, cor.a(0.2));
    gfx.contorno(r, 4.0, cor.a(0.55), 1.0);
    gfx.texto_meio(texto, Estilo::Mini, Ret::new(r.x + 6.0, r.y, tw + 2.0, r.h), Alinha::Esq, clarear(cor, 0.35));
    r
}

/// Uma caixa de número do Performance Center: o rótulo em cima, o valor grande na cor `cor` e a unidade discreta.
pub fn caixa_kpi(gfx: &Gfx, r: Ret, rotulo: &str, valor: &str, unidade: &str, cor: Cor) {
    gfx.arredondado(r, 12.0, Cor(0.0, 0.0, 0.0, 0.3));
    gfx.contorno(r, 12.0, BORDA, 1.0);
    gfx.arredondado(Ret::new(r.x + 14.0, r.y, (r.w - 28.0).max(4.0), 2.0), 1.0, cor.a(0.85));
    gfx.texto(&rotulo.to_uppercase(), Estilo::Mini, Ret::new(r.x + 12.0, r.y + 10.0, r.w - 24.0, 14.0), Alinha::Esq, TEXTO_SUAVE);
    let (vw, _) = gfx.medir(valor, Estilo::Kpi);
    let vw = vw.min(r.w - 24.0);
    gfx.texto(valor, Estilo::Kpi, Ret::new(r.x + 12.0, r.y + 24.0, vw + 4.0, 34.0), Alinha::Esq, clarear(cor, 0.2));
    if !unidade.is_empty() {
        let ux = r.x + 12.0 + vw + 5.0;
        if ux + 12.0 < r.direita() {
            gfx.texto(unidade, Estilo::Pequeno, Ret::new(ux, r.y + 37.0, r.direita() - ux - 6.0, 16.0), Alinha::Esq, TEXTO_SUAVE);
        }
    }
}

/// Uma linha da lista de status: o ícone colorido num círculo, o texto e, à direita, um valor discreto (pode ser "").
#[allow(clippy::too_many_arguments)]
pub fn item_status(gfx: &Gfx, x: f32, y: f32, w: f32, cor: Cor, icone: &str, texto: &str, valor: &str) {
    gfx.circulo(x + 9.0, y + 9.0, 9.0, cor.a(0.16));
    gfx.texto_meio(icone, Estilo::IconeP, Ret::new(x, y, 18.0, 18.0), Alinha::Centro, cor);
    let vw = if valor.is_empty() { 0.0 } else { gfx.medir(valor, Estilo::Pequeno).0.min(w * 0.42) };
    let tw = (w - 26.0 - if vw > 0.0 { vw + 8.0 } else { 0.0 }).max(20.0);
    gfx.texto_meio(texto, Estilo::Corpo, Ret::new(x + 26.0, y, tw, 18.0), Alinha::Esq, TEXTO);
    if vw > 0.0 {
        gfx.texto_meio(valor, Estilo::Pequeno, Ret::new(x + w - vw - 2.0, y, vw + 2.0, 18.0), Alinha::Dir, TEXTO_SUAVE);
    }
}

/// O botão quadrado só com ícone (a engrenagem ao lado do JOGAR).
pub fn botao_icone(gfx: &Gfx, r: Ret, raio: f32, icone: &str, hover: bool) {
    gfx.arredondado(r, raio, FUNDO.a(0.45));
    gfx.arredondado(r, raio, Cor(1.0, 1.0, 1.0, if hover { 0.14 } else { 0.07 }));
    gfx.contorno(r, raio, if hover { Cor(1.0, 1.0, 1.0, 0.34) } else { BORDA_FORTE }, 1.0);
    gfx.linha(r.x + raio, r.y + 1.0, r.direita() - raio, r.y + 1.0, Cor(1.0, 1.0, 1.0, 0.12), 1.0);
    gfx.texto_meio(icone, Estilo::IconeG, r, Alinha::Centro, if hover { TEXTO } else { TEXTO_DIM });
}

/// Um link discreto ("Ver changelog ›") alinhado à direita em `direita` e centrado em `cy`; volta a área clicável.
pub fn link(gfx: &Gfx, direita: f32, cy: f32, texto: &str, mouse: Option<(f32, f32)>) -> Ret {
    let (tw, _) = gfx.medir(texto, Estilo::FortePequeno);
    let r = Ret::new(direita - tw - 20.0, cy - 11.0, tw + 20.0, 22.0);
    let hover = mouse.is_some_and(|(mx, my)| r.contem(mx, my));
    let cor = if hover { TEXTO } else { ROSA };
    gfx.texto_meio(texto, Estilo::FortePequeno, Ret::new(r.x, r.y, tw + 4.0, r.h), Alinha::Esq, cor);
    gfx.texto_meio(ic::DIR, Estilo::IconeP, Ret::new(r.direita() - 14.0, r.y, 14.0, r.h), Alinha::Centro, cor);
    if hover {
        gfx.linha(r.x, r.baixo() - 2.0, r.x + tw, r.baixo() - 2.0, cor.a(0.6), 1.0);
    }
    r
}

/// O indicador de situação do Performance Center ("AO VIVO"), alinhado à direita em `direita`: um ponto (com halo
/// verde quando `aceso`) e o texto na cor `cor`. Volta a largura usada.
pub fn indicador(gfx: &Gfx, direita: f32, cy: f32, texto: &str, cor: Cor, aceso: bool) -> f32 {
    let (tw, _) = gfx.medir(texto, Estilo::Mini);
    let x = direita - tw - 16.0;
    if aceso {
        gfx.brilho("indicador_ao_vivo", VERDE, x + 4.0, cy, 12.0, 0.6);
    }
    gfx.circulo(x + 4.0, cy, 3.6, cor);
    gfx.texto_meio(texto, Estilo::Mini, Ret::new(x + 14.0, cy - 8.0, tw + 4.0, 16.0), Alinha::Esq, cor);
    tw + 16.0
}

/// Uma barra de uso: o rótulo à esquerda e o valor à direita, em cima da barra em degradê. Sem `frac`, só a trilha
/// (o estado "aguardando partida").
#[allow(clippy::too_many_arguments)]
pub fn barra_uso(gfx: &Gfx, r: Ret, rotulo: &str, valor: &str, frac: Option<f32>, nome: &'static str, paradas: &[(f32, Cor)]) {
    let (rw, _) = gfx.texto(rotulo, Estilo::FortePequeno, Ret::new(r.x, r.y, r.w * 0.4, 18.0), Alinha::Esq, TEXTO);
    let vx = r.x + rw + 12.0;
    gfx.texto(valor, Estilo::Pequeno, Ret::new(vx, r.y + 1.0, (r.direita() - vx).max(10.0), 18.0), Alinha::Dir, TEXTO_DIM);
    gfx.barra_gradiente(Ret::new(r.x, r.y + 22.0, r.w, 7.0), frac.unwrap_or(0.0), nome, paradas);
}

/// O gráfico de barras do tempo de cada quadro (ms), com a linha dos 30 FPS.
pub fn grafico_barras(gfx: &Gfx, r: Ret, valores_ms: &[f32], max_ms: f32, limiar_aviso: f32, limiar_crit: f32) {
    gfx.arredondado(r, 12.0, Cor(0.0, 0.0, 0.0, 0.28));
    gfx.contorno(r, 12.0, BORDA, 1.0);
    let pad = 12.0;
    let area = Ret::new(r.x + pad, r.y + pad, (r.w - 2.0 * pad).max(10.0), (r.h - 2.0 * pad).max(10.0));
    let topo = max_ms.max(40.0);
    let y30 = area.baixo() - (33.3 / topo).clamp(0.0, 1.0) * area.h;
    gfx.linha(area.x, y30, area.direita(), y30, AMARELO.a(0.35), 1.0);
    gfx.texto("30 FPS", Estilo::Mini, Ret::new(area.direita() - 50.0, y30 - 14.0, 50.0, 12.0), Alinha::Dir, AMARELO.a(0.6));
    if valores_ms.is_empty() {
        gfx.texto_meio(
            "Abra o jogo para ver aqui o tempo de cada quadro",
            Estilo::Pequeno,
            area,
            Alinha::Centro,
            TEXTO_SUAVE,
        );
        return;
    }
    let n = valores_ms.len().max(1);
    let passo = area.w / n as f32;
    let bw = (passo - 1.5).max(1.5);
    for (i, &v) in valores_ms.iter().enumerate() {
        let h = (v / topo).clamp(0.03, 1.0) * area.h;
        let cor = if v >= limiar_crit {
            VERMELHO
        } else if v >= limiar_aviso {
            AMARELO
        } else {
            VERDE
        };
        gfx.arredondado(Ret::new(area.x + i as f32 * passo, area.baixo() - h, bw, h), 1.5, cor.a(0.85));
    }
}
