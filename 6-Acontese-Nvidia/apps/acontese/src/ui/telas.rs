//! As 6 telas principais do AconteseNvidia com o visual "Leonida": Início (o título com o JOGAR, os perfis, o status
//! do jogo, as novidades e o Acontese Performance Center ao vivo), Perfis e Gráficos, Controles, Desempenho, Mods e
//! Configurações (opções agrupadas, com as alternativas à vista, mais o Changelog e o Sobre). E a barra fixa no pé da
//! janela, com a placa de vídeo e os atalhos.

use crate::changelog::{self, TagMudanca};
use crate::hardware::{GpuVendor, ShaderHeapStatus};
use crate::profiles::Perfil;

use super::gfx::{Alinha, Cor, Enquadra, Estilo, Gfx, Ret};
use super::theme::{self, EstiloBotao, NivelSaude, ic};
use super::{Acao, Alvo, Campo, Estado, Pagina, opcoes};

/// Onde começa o título das telas (abaixo dos botões da janela).
const TOPO_PAGINA: f32 = 52.0;
const LINHA_H: f32 = 62.0;
const CAB_SECAO: f32 = 46.0;
/// A altura da barra fixa no pé da janela (a placa de vídeo e os atalhos), fora do assistente.
pub const ALTURA_BARRA: f32 = 52.0;

pub fn desenhar(gfx: &Gfx, janela: Ret, area: Ret, est: &mut Estado, alvos: &mut Vec<Alvo>) {
    if est.pagina == Pagina::Inicio {
        inicio(gfx, janela, area, est, alvos);
        return;
    }
    let x = area.x + 36.0;
    let w = (area.w - 72.0).clamp(320.0, 1100.0);
    let (titulo, descricao, subs): (&str, &str, &[&str]) = match est.pagina {
        Pagina::Graficos => (
            "PERFIS E GRÁFICOS",
            "Perfis prontos, imagem, upscaling, qualidade do jogo e geração de quadros.",
            &["Essenciais", "Upscaling e Frame Gen", "Imagem e HUD", "Qualidade (Jogo)", "Avançado"],
        ),
        Pagina::Controles => ("CONTROLES", "Teclado e mouse, controle e DualSense.", &["Geral", "Teclado e mouse", "DualSense"]),
        Pagina::Mods => ("MODS", "Extras do jogo e os arquivos da pasta mods\\.", &[]),
        Pagina::Telemetria => ("DESEMPENHO", "FPS, memória e avisos da partida, em tempo real.", &[]),
        Pagina::Sistema => (
            "CONFIGURAÇÕES",
            "Pastas, atualizações, aparência, opções avançadas, novidades e créditos.",
            &["Pastas", "Atualizações", "Aparência", "Avançado", "Changelog", "Sobre"],
        ),
        Pagina::Inicio => ("", "", &[]),
    };

    let mut y = area.y + TOPO_PAGINA;
    let (tw, _) = gfx.texto(titulo, Estilo::Titulo, Ret::new(x, y, w * 0.7, 40.0), Alinha::Esq, theme::TEXTO);
    gfx.texto(descricao, Estilo::Corpo, Ret::new(x, y + 42.0, w * 0.7, 20.0), Alinha::Esq, theme::TEXTO_DIM);
    if matches!(est.pagina, Pagina::Graficos | Pagina::Controles | Pagina::Mods) {
        dica(gfx, x + w, y + 8.0, x + tw + 24.0, "Sincronizado com o menu F10 (tudo continua editável no jogo)");
    }
    y += 76.0;
    if !subs.is_empty() {
        y = subabas(gfx, x, y, subs, est, alvos) + 16.0;
    } else {
        y += 4.0;
    }

    // A parte de baixo rola.
    let visivel = Ret::new(area.x, y, area.w, (area.baixo() - y).max(40.0));
    gfx.recortar(visivel);
    let y0 = y + 2.0 - est.scroll;
    let n0 = alvos.len();
    let fim = {
        let mut l = L { gfx, est, alvos, x, w, y: y0, primeira: true };
        match est.pagina {
            Pagina::Graficos => graficos(&mut l),
            Pagina::Controles => controles(&mut l),
            Pagina::Mods => mods(&mut l),
            Pagina::Telemetria => desempenho(&mut l),
            Pagina::Sistema => configuracoes(&mut l),
            Pagina::Inicio => {}
        }
        l.y
    };
    gfx.soltar();
    // O que rolou para fora da área visível não recebe clique.
    let mut conteudo = alvos.split_off(n0);
    conteudo.retain(|a| a.r.baixo() > visivel.y && a.r.y < visivel.baixo());
    alvos.extend(conteudo);

    let altura = fim - y0 + 24.0;
    est.scroll_max = (altura - visivel.h).max(0.0);
    est.scroll = est.scroll.min(est.scroll_max);
    theme::barra_rolagem(gfx, visivel, est.scroll, est.scroll_max);
}

/// A dica discreta no canto direito do cabeçalho (some se não couber).
fn dica(gfx: &Gfx, direita: f32, y: f32, limite_esq: f32, texto: &str) {
    let (tw, _) = gfx.medir(texto, Estilo::Pequeno);
    let r = Ret::new(direita - tw - 44.0, y, tw + 44.0, 30.0);
    if r.x < limite_esq {
        return;
    }
    gfx.arredondado(r, 10.0, theme::FUNDO.a(0.6));
    gfx.contorno(r, 10.0, theme::BORDA, 1.0);
    gfx.texto_meio(ic::INFO, Estilo::IconeP, Ret::new(r.x + 12.0, r.y, 16.0, r.h), Alinha::Esq, theme::CIANO);
    gfx.texto_meio(texto, Estilo::Pequeno, Ret::new(r.x + 34.0, r.y, tw + 4.0, r.h), Alinha::Esq, theme::TEXTO_DIM);
}

fn subabas(gfx: &Gfx, x: f32, y: f32, nomes: &[&str], est: &Estado, alvos: &mut Vec<Alvo>) -> f32 {
    let mut px = x;
    for (i, nome) in nomes.iter().enumerate() {
        let (tw, _) = gfx.medir(nome, Estilo::FortePequeno);
        let r = Ret::new(px, y, tw + 32.0, 32.0);
        let on = est.subaba as usize == i;
        let hover = est.hover_em(&r);
        if on {
            gfx.arredondado(r, 16.0, theme::ROSA.a(0.2));
            gfx.contorno(r, 16.0, theme::ROSA.a(0.6), 1.0);
        } else {
            gfx.arredondado(r, 16.0, Cor(1.0, 1.0, 1.0, if hover { 0.09 } else { 0.045 }));
            gfx.contorno(r, 16.0, theme::BORDA, 1.0);
        }
        if est.focado_em(&r) {
            theme::foco(gfx, r, 16.0);
        }
        gfx.texto_meio(nome, Estilo::FortePequeno, r, Alinha::Centro, if on || hover { theme::TEXTO } else { theme::TEXTO_DIM });
        alvos.push(Alvo { r, acao: Acao::SubAba(i as u8), focavel: true });
        px += r.w + 8.0;
    }
    y + 32.0
}

/// Monta as seções de opções, uma linha embaixo da outra.
struct L<'a> {
    gfx: &'a Gfx,
    est: &'a Estado,
    alvos: &'a mut Vec<Alvo>,
    x: f32,
    w: f32,
    y: f32,
    primeira: bool,
}

impl L<'_> {
    fn secao(&mut self, icone: &str, titulo: &str, linhas: usize) {
        let h = CAB_SECAO + linhas as f32 * LINHA_H + 6.0;
        theme::painel(self.gfx, Ret::new(self.x, self.y, self.w, h), 16.0);
        theme::titulo_secao(self.gfx, self.x + 18.0, self.y + 16.0, self.w - 36.0, icone, titulo);
        self.y += CAB_SECAO;
        self.primeira = true;
    }

    fn fim_secao(&mut self) {
        self.y += 6.0 + 16.0;
    }

    fn linha(&mut self, titulo: &str, descricao: &str, etiq: Option<(&str, Cor)>, largura_controle: f32) -> Ret {
        let r = Ret::new(self.x, self.y, self.w, LINHA_H);
        let est = self.est;
        theme::linha_config(self.gfx, r, titulo, descricao, etiq, largura_controle, est.hover_em(&r), est.focado_em(&r), self.primeira);
        self.primeira = false;
        self.y += LINHA_H;
        r
    }

    /// Opção com poucas alternativas: botões lado a lado (vira seletor se não couber).
    fn seg(&mut self, titulo: &str, descricao: &str, chave: &'static str, etiq: Option<(&str, Cor)>) {
        let lista = opcoes::lista(chave);
        let rotulos: Vec<String> = lista.iter().map(|v| opcoes::rotulo(chave, v)).collect();
        let cw = theme::largura_segmentado(self.gfx, &rotulos);
        if cw > self.w * 0.6 {
            return self.sel(titulo, descricao, chave, etiq);
        }
        let r = self.linha(titulo, descricao, etiq, cw);
        self.alvos.push(Alvo { r, acao: Acao::CiclarOpcao { chave, passo: 1 }, focavel: true });
        let atual = opcoes::indice(&self.est.cfg, chave);
        let botoes = theme::segmentado(self.gfx, r.direita() - 18.0, r.centro_y(), &rotulos, atual, self.est.mouse);
        for (rr, valor) in botoes.into_iter().zip(lista.iter()) {
            self.alvos.push(Alvo { r: rr, acao: Acao::DefinirOpcao { chave, valor }, focavel: false });
        }
    }

    /// Opção com muitas alternativas: o seletor ‹ valor ›.
    fn sel(&mut self, titulo: &str, descricao: &str, chave: &'static str, etiq: Option<(&str, Cor)>) {
        let r = self.linha(titulo, descricao, etiq, theme::LARGURA_SELETOR);
        self.alvos.push(Alvo { r, acao: Acao::CiclarOpcao { chave, passo: 1 }, focavel: true });
        let valor = opcoes::rotulo_atual(&self.est.cfg, chave);
        let (esq, dir) = theme::seletor(self.gfx, r.direita() - 18.0, r.centro_y(), &valor, self.est.mouse);
        self.alvos.push(Alvo { r: esq, acao: Acao::CiclarOpcao { chave, passo: -1 }, focavel: false });
        self.alvos.push(Alvo { r: dir, acao: Acao::CiclarOpcao { chave, passo: 1 }, focavel: false });
    }

    /// Opção liga/desliga: a linha inteira é clicável.
    fn tog(&mut self, titulo: &str, descricao: &str, chave: &'static str, ativo: bool, etiq: Option<(&str, Cor)>) {
        let r = self.linha(titulo, descricao, etiq, theme::LARGURA_CHAVE);
        theme::chave(self.gfx, r.direita() - 18.0, r.centro_y(), ativo, self.est.hover_em(&r));
        self.alvos.push(Alvo { r, acao: Acao::ToggleBool { chave }, focavel: true });
    }

    /// Uma linha com um botão de ação à direita.
    #[allow(clippy::too_many_arguments)]
    fn acao(&mut self, titulo: &str, descricao: &str, icone: &str, rotulo: &str, estilo: EstiloBotao, acao: Acao, desab: bool) {
        let bw = (self.gfx.medir(rotulo, Estilo::Botao).0 + if icone.is_empty() { 34.0 } else { 56.0 }).max(112.0);
        let r = Ret::new(self.x, self.y, self.w, LINHA_H);
        theme::linha_config(self.gfx, r, titulo, descricao, None, bw, false, false, self.primeira);
        self.primeira = false;
        self.y += LINHA_H;
        let br = Ret::new(r.direita() - 18.0 - bw, r.centro_y() - 17.0, bw, 34.0);
        botao(self.gfx, self.est, self.alvos, br, icone, rotulo, estilo, acao, desab);
    }

    /// Uma linha só de texto.
    fn info(&mut self, titulo: &str, descricao: &str) {
        self.linha(titulo, descricao, None, 0.0);
    }
}

/// Desenha um botão, registra o clique e mostra o foco do teclado.
#[allow(clippy::too_many_arguments)]
fn botao(gfx: &Gfx, est: &Estado, alvos: &mut Vec<Alvo>, r: Ret, icone: &str, texto: &str, estilo: EstiloBotao, acao: Acao, desab: bool) {
    theme::botao(gfx, r, icone, texto, estilo, est.hover_em(&r), desab);
    if est.focado_em(&r) {
        theme::foco(gfx, r, 9.0);
    }
    if !desab {
        alvos.push(Alvo { r, acao, focavel: true });
    }
}

fn virgula(v: f64, casas: usize) -> String {
    format!("{v:.casas$}").replace('.', ",")
}

// -------------------------------------------------------------------------------------------------------------
// Início
// -------------------------------------------------------------------------------------------------------------

/// A sub-aba de Configurações com o histórico de versões (o link "Ver changelog" leva para ela).
const SUB_CHANGELOG: u8 = 4;
/// A sub-aba de Configurações com a licença e os créditos.
const SUB_SOBRE: u8 = 5;
/// A altura do painel de perfis.
const PERFIL_H: f32 = 200.0;
/// O espaço entre os painéis da grade do Início.
const VAO: f32 = 12.0;
/// Abaixo desta largura útil a grade do Início vira uma coluna só (e a tela rola).
const LARGURA_DUAS_COLUNAS: f32 = 820.0;
/// A altura mínima da grade em duas colunas (abaixo disso a tela rola).
const GRADE_MIN: f32 = 420.0;

/// Os 4 perfis da tela inicial, nesta ordem.
const PERFIS_INICIO: [Perfil; 4] = [Perfil::Vram8, Perfil::Vram12, Perfil::Vram16, Perfil::MaxFps];

/// A identidade visual de um perfil: nome, ícone, cor e a pílula de memória de vídeo (a curta vale nos cartões
/// estreitos; a da Qualidade brilha).
struct VisualPerfil {
    nome: &'static str,
    icone: &'static str,
    cor: Cor,
    pilula: &'static str,
    curta: &'static str,
    halo: bool,
    degrade: &'static str,
}

fn visual_perfil(p: Perfil) -> VisualPerfil {
    match p {
        Perfil::Vram8 => VisualPerfil { nome: "Leve", icone: ic::FOLHA, cor: theme::AZUL, pilula: "8 GB VRAM", curta: "8 GB", halo: false, degrade: "perfil_leve" },
        Perfil::Vram12 => VisualPerfil {
            nome: "Equilibrado",
            icone: ic::VELOCIMETRO,
            cor: theme::ROXO,
            pilula: "12 GB VRAM",
            curta: "12 GB",
            halo: false,
            degrade: "perfil_equilibrado",
        },
        Perfil::Vram16 => VisualPerfil {
            nome: "Qualidade",
            icone: ic::ESTRELA_CHEIA,
            cor: theme::ROSA,
            pilula: "16 GB+ VRAM",
            curta: "16 GB+",
            halo: true,
            degrade: "perfil_qualidade",
        },
        Perfil::MaxFps | Perfil::Custom => VisualPerfil {
            nome: "Máximo FPS",
            icone: ic::RAIO,
            cor: theme::VERDE,
            pilula: "Sem Frame Gen",
            curta: "Sem FG",
            halo: false,
            degrade: "perfil_max_fps",
        },
    }
}

/// A situação geral: nível, título curto e a frase ao lado da pílula.
fn situacao(est: &Estado) -> (NivelSaude, &'static str, &'static str) {
    let f = &est.foto;
    if f.rodando {
        return (NivelSaude::Ok, "Jogo em execução", "Bom jogo! O launcher fica aqui se precisar de algo.");
    }
    if !f.pasta_ok {
        return (NivelSaude::Erro, "Escolha a pasta do jogo", "Aponte onde está o game_scarlett_master.exe para começar.");
    }
    if !f.motor_ok {
        return (NivelSaude::Erro, "Falta o motor do jogo", "Baixe o motor assinado com um clique e pronto.");
    }
    if f.hw.vendor == GpuVendor::Nvidia && !matches!(f.hw.shader_heap, ShaderHeapStatus::Configurado(_)) {
        return (NivelSaude::Aviso, "Falta ajustar a placa de vídeo", "Use Corrigir tudo no Status do jogo: o Windows pede permissão uma vez.");
    }
    if f.hw.is_windows_10() && f.agility_msg.is_err() {
        return (NivelSaude::Aviso, "Falta um componente do Windows 10", "Corrigir tudo baixa o Agility SDK oficial da Microsoft.");
    }
    (NivelSaude::Ok, "Tudo pronto para jogar", "Bem-vindo de volta a Leonida.")
}

/// O Início: o bloco do título com o JOGAR em cima e a grade (perfis, status, novidades e o Performance Center)
/// embaixo. Em janelas baixas ou estreitas a tela rola.
fn inicio(gfx: &Gfx, janela: Ret, area: Ret, est: &mut Estado, alvos: &mut Vec<Alvo>) {
    let x = area.x + 32.0;
    let w = (area.w - 64.0).clamp(300.0, 1480.0);
    // O alto fica livre para os botões da janela.
    let topo = area.y + 34.0;
    let visivel = Ret::new(area.x, topo, area.w, (area.baixo() - topo).max(40.0));
    let rolagem = est.scroll;
    gfx.recortar(visivel);
    let n0 = alvos.len();
    let fim = {
        let est: &Estado = est;
        let y = heroi(gfx, x, w, area.y + 40.0 - rolagem, est, alvos) + 16.0;
        // A altura que a grade tem sem rolar: ela estica até o pé da área.
        let livre = area.baixo() - 12.0 - (y + rolagem);
        grade(gfx, janela, x, w, y, livre, est, alvos)
    };
    gfx.soltar();
    // O que rolou para fora da área visível não recebe clique.
    let mut conteudo = alvos.split_off(n0);
    conteudo.retain(|a| a.r.baixo() > visivel.y && a.r.y < visivel.baixo());
    alvos.extend(conteudo);

    est.scroll_max = (fim + rolagem + 12.0 - visivel.baixo()).max(0.0);
    est.scroll = est.scroll.min(est.scroll_max);
    theme::barra_rolagem(gfx, visivel, est.scroll, est.scroll_max);
}

/// O bloco do título: a situação em pílula, o nome, o subtítulo, o JOGAR com a engrenagem e o resumo da configuração.
/// Volta onde ele termina.
fn heroi(gfx: &Gfx, x: f32, w: f32, y: f32, est: &Estado, alvos: &mut Vec<Alvo>) -> f32 {
    let (nivel, titulo, frase) = situacao(est);
    // A área à direita fica para a arte do jogo (o logo entra na faixa do título).
    let limite = x + (w * 0.62).max(420.0);
    let chip = theme::chip_status(gfx, x, y, nivel, titulo);
    let mut fx = chip.direita() + 12.0;
    if let Some(v) = &est.foto.nova_versao {
        let texto = format!("Atualizar para {}", v.tag);
        let bw = gfx.medir(&texto, Estilo::Botao).0 + 56.0;
        let r = Ret::new(fx - 2.0, y, bw, 30.0);
        botao(gfx, est, alvos, r, ic::BAIXAR, &texto, EstiloBotao::Aviso, Acao::InstalarAtualizacao, est.ocupado());
        fx = r.direita() + 12.0;
    }
    if limite - fx > 80.0 {
        gfx.texto_meio(frase, Estilo::Pequeno, Ret::new(fx, y, limite - fx, 30.0), Alinha::Esq, theme::TEXTO_SUAVE);
    }

    // O nome: ACONTESE em branco e NVIDIA no verde da marca.
    let ty = y + 36.0;
    let (aw, _) = gfx.medir("ACONTESE", Estilo::Heroi);
    let (nw, _) = gfx.medir("NVIDIA", Estilo::Heroi);
    let nx = x + aw + 18.0;
    gfx.texto("ACONTESE", Estilo::Heroi, Ret::new(x, ty, aw + 4.0, 76.0), Alinha::Esq, theme::TEXTO);
    gfx.texto_degrade("NVIDIA", Estilo::Heroi, Ret::new(nx, ty, nw + 8.0, 76.0), Alinha::Esq, "titulo_nvidia_verde", &theme::DEGRADE_NVIDIA, (nx, ty), (nx + nw, ty + 60.0));
    gfx.texto(
        "O launcher definitivo para a melhor experiência no PC.",
        Estilo::Sub,
        Ret::new(x, ty + 64.0, (limite - x).max(200.0), 22.0),
        Alinha::Esq,
        theme::TEXTO_DIM,
    );

    // O botão principal: JOGAR, ou o que falta para poder jogar.
    let by = ty + 98.0;
    let f = &est.foto;
    let (icone, texto, dica_txt, acao, desab) = if f.rodando {
        (ic::PLAY, "EM EXECUÇÃO", "", None, true)
    } else if !f.pasta_ok {
        (ic::PASTA, "ESCOLHER PASTA", "", Some(Acao::EscolherJogo), false)
    } else if !f.motor_ok {
        (ic::BAIXAR, "BAIXAR MOTOR", "", Some(Acao::BaixarMotor), est.ocupado())
    } else {
        (ic::PLAY, "JOGAR", "F5", Some(Acao::Jogar), est.ocupado())
    };
    let jw = (gfx.medir(texto, Estilo::Jogar).0 + if dica_txt.is_empty() { 110.0 } else { 140.0 }).max(236.0);
    let rj = Ret::new(x, by, jw, 52.0);
    theme::botao_jogar(gfx, rj, icone, texto, dica_txt, est.hover_em(&rj) && !desab, desab);
    if est.focado_em(&rj) {
        theme::foco(gfx, rj, 14.0);
    }
    if let Some(a) = acao
        && !desab
    {
        alvos.push(Alvo { r: rj, acao: a, focavel: true });
    }

    // A engrenagem ao lado: atalho para os perfis e gráficos.
    let rg = Ret::new(rj.direita() + 10.0, by, 52.0, 52.0);
    theme::botao_icone(gfx, rg, 14.0, ic::ENGRENAGEM, est.hover_em(&rg));
    if est.focado_em(&rg) {
        theme::foco(gfx, rg, 14.0);
    }
    alvos.push(Alvo { r: rg, acao: Acao::Aba(Pagina::Graficos), focavel: true });

    // O resumo da configuração, em duas linhas ao lado dos botões (some se não couber).
    let rx = rg.direita() + 20.0;
    if limite - rx >= 150.0 {
        let cfg = &est.cfg;
        let rot = |chave: &str, padrao: &str| {
            if opcoes::atual(cfg, chave) == "default" { padrao.to_owned() } else { opcoes::rotulo_atual(cfg, chave) }
        };
        let fg = if cfg.frame_generation == "off" {
            "sem Frame Gen".to_owned()
        } else {
            format!("Frame Gen {}", opcoes::rotulo_atual(cfg, "frame_generation"))
        };
        let up = if cfg.upscaler == "off" { "Sem upscaler".to_owned() } else { rot("upscaler", "Upscaler padrão") };
        let l1 = format!("{} · {}", rot("resolution", "Resolução padrão"), rot("frame_rate", "FPS padrão"));
        let l2 = format!("{up} · {fg}");
        gfx.linha(rx - 10.0, by + 10.0, rx - 10.0, by + 42.0, theme::BORDA_FORTE, 1.0);
        gfx.texto(&l1, Estilo::FortePequeno, Ret::new(rx, by + 7.0, limite - rx, 18.0), Alinha::Esq, theme::TEXTO_DIM);
        gfx.texto(&l2, Estilo::Pequeno, Ret::new(rx, by + 28.0, limite - rx, 18.0), Alinha::Esq, theme::TEXTO_SUAVE);
    }
    by + 52.0
}

/// A grade do Início a partir de `y`: em duas colunas (perfis, status e novidades à esquerda; o Performance Center à
/// direita) esticando até `livre`, ou numa coluna só quando a janela é estreita. Volta onde ela termina.
#[allow(clippy::too_many_arguments)]
fn grade(gfx: &Gfx, janela: Ret, x: f32, w: f32, y: f32, livre: f32, est: &Estado, alvos: &mut Vec<Alvo>) -> f32 {
    if w >= LARGURA_DUAS_COLUNAS {
        let gh = livre.max(GRADE_MIN);
        let lw = ((w - 16.0) * 0.55).floor();
        let rw = w - 16.0 - lw;
        painel_perfil(gfx, janela, Ret::new(x, y, lw, PERFIL_H), est, alvos, true, true);
        let cy = y + PERFIL_H + VAO;
        let ch = gh - PERFIL_H - VAO;
        let sw = ((lw - VAO) * 0.5).floor();
        cartao_status(gfx, janela, Ret::new(x, cy, sw, ch), est, alvos);
        cartao_novidades(gfx, janela, Ret::new(x + sw + VAO, cy, lw - sw - VAO, ch), est, alvos);
        performance_center(gfx, janela, Ret::new(x + lw + 16.0, y, rw, gh), est);
        y + gh
    } else {
        painel_perfil(gfx, janela, Ret::new(x, y, w, PERFIL_H), est, alvos, true, true);
        let cy = y + PERFIL_H + VAO;
        let ch = 222.0;
        let sw = ((w - VAO) * 0.5).floor();
        cartao_status(gfx, janela, Ret::new(x, cy, sw, ch), est, alvos);
        cartao_novidades(gfx, janela, Ret::new(x + sw + VAO, cy, w - sw - VAO, ch), est, alvos);
        let py = cy + ch + VAO;
        let ph = livre.max(GRADE_MIN) - (py - y);
        let ph = ph.max(400.0);
        performance_center(gfx, janela, Ret::new(x, py, w, ph), est);
        py + ph
    }
}

/// O painel "Perfil de desempenho": os 4 cartões, a pílula "Personalizado" no cabeçalho e a descrição do perfil
/// ativo. `vidro`: o fundo desfocado atrás (sobre a arte nítida do Início). `atalho`: a pílula leva à aba Gráficos.
#[allow(clippy::too_many_arguments)]
fn painel_perfil(gfx: &Gfx, janela: Ret, c: Ret, est: &Estado, alvos: &mut Vec<Alvo>, vidro: bool, atalho: bool) {
    if vidro {
        theme::painel_vidro(gfx, janela, c, 18.0, Enquadra::Heroi);
    } else {
        theme::painel(gfx, c, 16.0);
    }
    theme::titulo_secao(gfx, c.x + 18.0, c.y + 16.0, c.w - 36.0, ic::VELOCIDADE, "Perfil de desempenho");
    let ativo = PERFIS_INICIO.into_iter().find(|p| p.id() == est.cfg.perfil);
    let personalizado = ativo.is_none();
    if personalizado || atalho {
        let texto = if personalizado { "Personalizado" } else { "Personalizar" };
        let (tw, _) = gfx.medir(texto, Estilo::FortePequeno);
        let r = Ret::new(c.direita() - 16.0 - tw - 40.0, c.y + 11.0, tw + 40.0, 26.0);
        let hover = atalho && est.hover_em(&r);
        if personalizado {
            gfx.arredondado(r, 13.0, theme::ROSA.a(if hover { 0.3 } else { 0.2 }));
            gfx.contorno(r, 13.0, theme::ROSA.a(0.75), 1.0);
        } else {
            gfx.arredondado(r, 13.0, Cor(1.0, 1.0, 1.0, if hover { 0.1 } else { 0.045 }));
            gfx.contorno(r, 13.0, if hover { theme::BORDA_FORTE } else { theme::BORDA }, 1.0);
        }
        let cor = if personalizado || hover { theme::TEXTO } else { theme::TEXTO_DIM };
        let (icone, cor_ic) = if personalizado { (ic::OK, theme::ROSA) } else { (ic::ENGRENAGEM, cor) };
        gfx.texto_meio(icone, Estilo::IconeP, Ret::new(r.x + 12.0, r.y, 16.0, r.h), Alinha::Esq, cor_ic);
        gfx.texto_meio(texto, Estilo::FortePequeno, Ret::new(r.x + 31.0, r.y, tw + 4.0, r.h), Alinha::Esq, cor);
        if atalho {
            if est.focado_em(&r) {
                theme::foco(gfx, r, 13.0);
            }
            alvos.push(Alvo { r, acao: Acao::Aba(Pagina::Graficos), focavel: true });
        }
    }
    let cartoes = Ret::new(c.x + 16.0, c.y + 46.0, c.w - 32.0, 104.0);
    cartoes_perfil(gfx, est, alvos, cartoes);
    let desc = ativo.map_or(Perfil::Custom.descricao(), Perfil::descricao);
    let dy = cartoes.baixo() + 10.0;
    let caixa = Ret::new(c.x + 18.0, dy, c.w - 36.0, (c.baixo() - dy - 6.0).max(16.0));
    gfx.recortar(caixa);
    gfx.paragrafo(desc, Estilo::Pequeno, caixa, theme::TEXTO_SUAVE);
    gfx.soltar();
}

/// Os 4 cartões de perfil lado a lado em `r`, cada um com a sua cor e ícone, o selo ✓ no ativo e "IDEAL" no
/// recomendado para esta máquina.
fn cartoes_perfil(gfx: &Gfx, est: &Estado, alvos: &mut Vec<Alvo>, r: Ret) {
    let vao = 10.0;
    let cw = (r.w - vao * 3.0) / 4.0;
    let rec = est.foto.hw.perfil_recomendado();
    for (i, p) in PERFIS_INICIO.into_iter().enumerate() {
        let c = Ret::new(r.x + i as f32 * (cw + vao), r.y, cw, r.h);
        let v = visual_perfil(p);
        let ativo = est.cfg.perfil == p.id();
        let hover = est.hover_em(&c);
        if ativo {
            gfx.sombra(c, 14.0, v.cor.a(0.4), 10.0, 2.0);
            gfx.degrade(v.degrade, &[(0.0, v.cor.a(0.32)), (1.0, theme::FUNDO.a(0.4))], c, 14.0, (c.x, c.y), (c.x, c.baixo()));
            gfx.contorno(c, 14.0, v.cor.a(0.9), 1.5);
        } else {
            gfx.arredondado(c, 14.0, theme::FUNDO.a(0.3));
            gfx.arredondado(c, 14.0, Cor(1.0, 1.0, 1.0, if hover { 0.085 } else { 0.04 }));
            gfx.contorno(c, 14.0, if hover { v.cor.a(0.6) } else { theme::BORDA }, 1.0);
        }
        if est.focado_em(&c) {
            theme::foco(gfx, c, 14.0);
        }
        // O ícone num quadrado da cor do perfil.
        let ir = Ret::new(c.x + 12.0, c.y + 12.0, 34.0, 34.0);
        gfx.arredondado(ir, 10.0, v.cor.a(if ativo { 0.34 } else { 0.18 }));
        gfx.contorno(ir, 10.0, v.cor.a(0.55), 1.0);
        gfx.texto_meio(v.icone, Estilo::Icone, ir, Alinha::Centro, theme::clarear(v.cor, 0.3));
        // O selo do ativo (✓ rosa) ou a indicação do ideal para esta máquina.
        if ativo {
            let (bx, by) = (c.direita() - 15.0, c.y + 15.0);
            gfx.brilho("perfil_selo", theme::ROSA, bx, by, 17.0, 0.55);
            gfx.circulo(bx, by, 9.5, theme::ROSA);
            gfx.texto_meio(ic::OK, Estilo::IconeP, Ret::new(bx - 10.0, by - 10.0, 20.0, 20.0), Alinha::Centro, theme::ESCURO);
        } else if p.id() == rec {
            gfx.texto("IDEAL", Estilo::Mini, Ret::new(ir.direita() + 4.0, c.y + 14.0, c.direita() - 10.0 - ir.direita() - 4.0, 14.0), Alinha::Dir, theme::LARANJA);
        }
        let estilo = if cw >= 110.0 { Estilo::Forte } else { Estilo::FortePequeno };
        let cor_nome = if ativo || hover { theme::TEXTO } else { theme::TEXTO_DIM };
        gfx.texto(v.nome, estilo, Ret::new(c.x + 12.0, c.y + 54.0, c.w - 18.0, 20.0), Alinha::Esq, cor_nome);
        let pilula = if gfx.medir(v.pilula, Estilo::Mini).0 + 16.0 <= c.w - 20.0 { v.pilula } else { v.curta };
        theme::pilula_cor(gfx, c.x + 12.0, c.y + 78.0, Alinha::Esq, pilula, v.cor, v.halo);
        alvos.push(Alvo { r: c, acao: Acao::AplicarPerfil(p), focavel: true });
    }
}

/// O tamanho do cache de shaders, em MB ou GB.
fn tamanho_cache(mb: u64) -> String {
    if mb >= 1024 { format!("{} GB", virgula(mb as f64 / 1024.0, 1)) } else if mb > 0 { format!("{mb} MB") } else { String::new() }
}

/// O cartão "Status do jogo": a lista do que está pronto (verde), do que falta (amarelo/vermelho) e do que está
/// desligado de propósito (cinza), com a ação que resolve o primeiro problema.
fn cartao_status(gfx: &Gfx, janela: Ret, c: Ret, est: &Estado, alvos: &mut Vec<Alvo>) {
    theme::painel_vidro(gfx, janela, c, 18.0, Enquadra::Heroi);
    let (f, cfg) = (&est.foto, &est.cfg);
    let nvidia = f.hw.vendor == GpuVendor::Nvidia;
    let heap_ok = !nvidia || matches!(f.hw.shader_heap, ShaderHeapStatus::Configurado(_));
    let shaders_ok = f.cache.shaders_count > 100 || f.cache.pipelines_count > 0;
    let dlss_ok = f.dlss_msg.is_ok();
    let neutro = theme::TEXTO_SUAVE;
    let (ok, aviso, erro) = (theme::VERDE, theme::AMARELO, theme::VERMELHO);

    let upscaler = match cfg.upscaler.as_str() {
        "dlss" if !dlss_ok => (aviso, ic::AVISO, "falta o DLSS".to_owned()),
        "off" | "default" => (neutro, ic::MIN, opcoes::rotulo_atual(cfg, "upscaler")),
        _ => (ok, ic::OK, opcoes::rotulo_atual(cfg, "upscaler")),
    };
    let precisa_dlss = cfg.frame_generator == "dlss" || (cfg.frame_generator == "default" && nvidia);
    let frame_gen = if cfg.frame_generation == "off" {
        (neutro, ic::MIN, "Desligado".to_owned())
    } else if precisa_dlss && !dlss_ok {
        (aviso, ic::AVISO, "falta o DLSS".to_owned())
    } else {
        (ok, ic::OK, opcoes::rotulo_atual(cfg, "frame_generation"))
    };
    let (nivel, titulo, _) = situacao(est);
    let itens: [(Cor, &str, &str, String); 6] = [
        if f.pasta_ok { (ok, ic::OK, "Jogo encontrado", String::new()) } else { (erro, ic::ERRO, "Jogo não encontrado", String::new()) },
        if f.motor_ok { (ok, ic::OK, "Motor LARP ativo", String::new()) } else { (erro, ic::ERRO, "Motor LARP ausente", String::new()) },
        if shaders_ok {
            (ok, ic::OK, "Shaders compilados", tamanho_cache(f.cache.size_mb))
        } else {
            (aviso, ic::AVISO, "Shaders não compilados", String::new())
        },
        (upscaler.0, upscaler.1, "DLSS / FSR", upscaler.2),
        (frame_gen.0, frame_gen.1, "Frame Gen", frame_gen.2),
        if f.rodando {
            (ok, ic::PLAY, "Jogo em execução", String::new())
        } else if nivel == NivelSaude::Ok {
            (ok, ic::OK, "Pronto para jogar", String::new())
        } else {
            (nivel.cor(), nivel.icone(), titulo, String::new())
        },
    ];

    // Uma ação só: a que resolve o primeiro problema.
    let componentes_ok = f.motor_ok && heap_ok && dlss_ok && (!f.hw.is_windows_10() || f.agility_msg.is_ok());
    let acao = if !f.pasta_ok {
        Some((ic::PASTA, "Escolher pasta", EstiloBotao::Principal, Acao::EscolherJogo, false))
    } else if !componentes_ok {
        Some((ic::ESCUDO, "Corrigir tudo", EstiloBotao::Principal, Acao::CorrigirTudo, est.ocupado()))
    } else if !f.saves_legados.is_empty() {
        Some((ic::SALVAR, "Migrar saves da v1.0", EstiloBotao::Aviso, Acao::MigrarSaves(0), est.ocupado()))
    } else if !shaders_ok {
        Some((ic::BAIXAR, "Preparar shaders (~6 min)", EstiloBotao::Destaque, Acao::PreloadShaders, est.ocupado()))
    } else {
        None
    };
    let mut titulo_w = c.w - 32.0;
    if acao.is_none() {
        // Tudo certo: só o "conferir de novo", discreto, no cabeçalho.
        let lk = theme::link(gfx, c.direita() - 16.0, c.y + 23.0, "Verificar", est.mouse);
        if est.focado_em(&lk) {
            theme::foco(gfx, lk, 6.0);
        }
        alvos.push(Alvo { r: lk, acao: Acao::VerificarDeNovo, focavel: true });
        titulo_w = lk.x - 8.0 - (c.x + 16.0);
    }
    theme::titulo_secao(gfx, c.x + 16.0, c.y + 14.0, titulo_w, ic::PULSO, "Status do jogo");

    let topo = c.y + 44.0;
    let fundo = c.baixo() - if acao.is_some() { 54.0 } else { 14.0 };
    let passo = ((fundo - topo) / itens.len() as f32).clamp(19.0, 28.0);
    for (i, (cor, icone, texto, valor)) in itens.iter().enumerate() {
        theme::item_status(gfx, c.x + 16.0, topo + i as f32 * passo, c.w - 32.0, *cor, icone, texto, valor);
    }
    if let Some((icone, texto, estilo, a, desab)) = acao {
        let bw = (gfx.medir(texto, Estilo::Botao).0 + 56.0).min(c.w - 32.0);
        let r = Ret::new(c.x + 16.0, c.baixo() - 44.0, bw, 30.0);
        botao(gfx, est, alvos, r, icone, texto, estilo, a, desab);
    }
}

/// A cor de cada tipo de mudança do changelog.
fn cor_da_tag(tag: TagMudanca) -> Cor {
    match tag {
        TagMudanca::Novo => theme::VERDE,
        TagMudanca::Melhoria => theme::CIANO,
        TagMudanca::Correcao => theme::LARANJA,
    }
}

/// O cartão "Novidades": a miniatura do pôr do sol com a versão, as mudanças com os selos coloridos e o link para o
/// changelog completo.
fn cartao_novidades(gfx: &Gfx, janela: Ret, c: Ret, est: &Estado, alvos: &mut Vec<Alvo>) {
    theme::painel_vidro(gfx, janela, c, 18.0, Enquadra::Heroi);
    let lk = theme::link(gfx, c.direita() - 16.0, c.y + 23.0, "Ver changelog", est.mouse);
    if est.focado_em(&lk) {
        theme::foco(gfx, lk, 6.0);
    }
    alvos.push(Alvo { r: lk, acao: Acao::AbaSub(Pagina::Sistema, SUB_CHANGELOG), focavel: true });
    theme::titulo_secao(gfx, c.x + 16.0, c.y + 14.0, lk.x - 8.0 - (c.x + 16.0), ic::ESTRELA, "Novidades");

    let notas = changelog::novidades_recentes();
    // A miniatura: o pôr do sol desenhado pelo launcher (nada da arte do jogo), com a versão por cima.
    let mh = ((c.h - 170.0) * 0.6).clamp(44.0, 130.0);
    let m = Ret::new(c.x + 16.0, c.y + 42.0, c.w - 32.0, mh);
    gfx.cena_miniatura(m, 10.0);
    gfx.degrade("novidades_veu", &[(0.0, theme::FUNDO.a(0.78)), (0.65, theme::FUNDO.a(0.0))], m, 10.0, (m.x, m.y), (m.direita(), m.y));
    gfx.contorno(m, 10.0, theme::BORDA, 1.0);
    let (vw, _) = gfx.texto(notas.versao, Estilo::Forte, Ret::new(m.x + 12.0, m.y + 5.0, m.w * 0.5, 20.0), Alinha::Esq, theme::TEXTO);
    gfx.texto(notas.data, Estilo::Pequeno, Ret::new(m.x + 20.0 + vw, m.y + 7.0, (m.w - 32.0 - vw).max(10.0), 18.0), Alinha::Esq, theme::TEXTO_DIM);
    gfx.texto(notas.titulo, Estilo::Pequeno, Ret::new(m.x + 12.0, m.y + 24.0, m.w * 0.72, 16.0), Alinha::Esq, Cor::hex(0xF1E6FF));

    // As mudanças, enquanto couberem inteiras.
    let tw = c.w - 32.0;
    let fim = c.baixo() - 10.0;
    let mut y = m.baixo() + 10.0;
    for item in notas.itens {
        let alt = gfx.altura_paragrafo(item.texto, Estilo::Pequeno, tw);
        if y + 19.0 + alt > fim {
            break;
        }
        theme::selo(gfx, c.x + 16.0, y, item.tag.rotulo(), cor_da_tag(item.tag));
        gfx.paragrafo(item.texto, Estilo::Pequeno, Ret::new(c.x + 16.0, y + 19.0, tw, alt + 2.0), theme::TEXTO_DIM);
        y += 19.0 + alt + 9.0;
    }
}

/// O topo do gráfico de FPS e as linhas-guia: 0, 30, 60 e 90 até 90 FPS; acima disso (com 5% de folga), 3 faixas
/// iguais em múltiplos de 10.
fn escala_fps(maior: f32) -> (f32, [f32; 4]) {
    let passo = if maior <= 90.0 { 30.0 } else { (maior * 1.05 / 30.0).ceil() * 10.0 };
    (passo * 3.0, [0.0, passo, passo * 2.0, passo * 3.0])
}

/// O "Acontese Performance Center": o FPS bruto, o 1% low e o frametime em caixas, o gráfico do FPS da sessão e as
/// barras de VRAM, RAM e GPU. Sem partida na sessão, os números esperam ("Aguardando partida") e as barras mostram só
/// a trilha com o total da máquina.
fn performance_center(gfx: &Gfx, janela: Ret, c: Ret, est: &Estado) {
    theme::painel_vidro(gfx, janela, c, 18.0, Enquadra::Heroi);
    let (ix, iw) = (c.x + 16.0, c.w - 32.0);
    let (tel, hw) = (&est.tel, &est.foto.hw);
    let tem_amostras = !tel.samples.is_empty();
    let ao_vivo = est.foto.rodando && tem_amostras;

    // Cabeçalho: o selo NVIDIA, o título e o indicador ao vivo.
    let (sw, _) = gfx.medir("NVIDIA", Estilo::Mini);
    let selo = Ret::new(ix, c.y + 14.0, sw + 14.0, 18.0);
    gfx.arredondado(selo, 5.0, theme::VERDE_NVIDIA);
    gfx.texto_meio("NVIDIA", Estilo::Mini, Ret::new(selo.x + 7.0, selo.y, sw + 2.0, selo.h), Alinha::Esq, theme::ESCURO);
    let (ind_txt, ind_cor) = if ao_vivo {
        ("AO VIVO", theme::VERDE)
    } else if est.foto.rodando {
        ("CONECTANDO", theme::AMARELO)
    } else if tem_amostras {
        ("ÚLTIMA PARTIDA", theme::TEXTO_SUAVE)
    } else {
        ("AGUARDANDO", theme::TEXTO_SUAVE)
    };
    let ind_w = theme::indicador(gfx, c.direita() - 16.0, selo.centro_y(), ind_txt, ind_cor, ao_vivo);
    let tx = selo.direita() + 10.0;
    let tlw = (c.direita() - 16.0 - ind_w - 10.0 - tx).max(10.0);
    let titulo = if gfx.medir("ACONTESE PERFORMANCE CENTER", Estilo::Secao).0 <= tlw { "ACONTESE PERFORMANCE CENTER" } else { "PERFORMANCE CENTER" };
    gfx.texto_meio(titulo, Estilo::Secao, Ret::new(tx, selo.y, tlw, selo.h), Alinha::Esq, theme::TEXTO_DIM);

    // As três caixas de números.
    let resumo = tel.resumo_ao_vivo(hw.ram_total_mb, hw.vram_mb);
    let traco = || "—".to_owned();
    let (rot_fps, fps, low, ms) = match &resumo {
        Some(r) => {
            // Ao vivo vale o instante; depois da partida, a média dela (o último instante costuma ser o fechamento).
            let (rot, v) = if ao_vivo { ("FPS bruto", r.fps_atual) } else { ("FPS médio", r.fps_medio) };
            (
                rot,
                if v > 0.5 { format!("{v:.0}") } else { traco() },
                r.fps_1_low.map_or_else(traco, |v| format!("{v:.0}")),
                if r.frame_ms_atual > 0.0 { virgula(r.frame_ms_atual, 1) } else { traco() },
            )
        }
        None => ("FPS bruto", traco(), traco(), traco()),
    };
    let (ky, kh, kv) = (c.y + 46.0, 64.0, 8.0);
    let kw = (iw - 2.0 * kv) / 3.0;
    theme::caixa_kpi(gfx, Ret::new(ix, ky, kw, kh), rot_fps, &fps, "fps", theme::VERDE);
    theme::caixa_kpi(gfx, Ret::new(ix + kw + kv, ky, kw, kh), "1% low", &low, "fps", theme::CIANO);
    theme::caixa_kpi(gfx, Ret::new(ix + 2.0 * (kw + kv), ky, kw, kh), "Frametime", &ms, "ms", theme::ROSA);

    // O gráfico do FPS da sessão.
    let barras_h = 3.0 * 36.0;
    let barras_y = c.baixo() - 12.0 - barras_h;
    let gy = ky + kh + 12.0;
    let serie = tel.serie_fps(120);
    let legenda = if serie.len() >= 2 { format!("FPS · últimas {} amostras", serie.len()) } else { "FPS da partida".to_owned() };
    gfx.texto(&legenda, Estilo::Mini, Ret::new(ix, gy, iw * 0.6, 14.0), Alinha::Esq, theme::TEXTO_SUAVE);
    if let Some(fg) = tel.latest().and_then(|s| s.fg_fps).filter(|v| *v > 0.5) {
        gfx.texto(&format!("COM FRAME GEN: {fg:.0} FPS"), Estilo::Mini, Ret::new(ix + iw * 0.4, gy, iw * 0.6, 14.0), Alinha::Dir, theme::CIANO);
    }
    let gr = Ret::new(ix, gy + 16.0, iw, (barras_y - 10.0 - gy - 16.0).max(60.0));
    let maior = serie.iter().copied().fold(0.0f32, f32::max);
    let (teto, guias) = escala_fps(maior);
    gfx.grafico_linha_area(gr, &serie, teto, &guias, &theme::GRAFICO_FPS);
    if serie.len() < 2 {
        // O estado de espera: um aviso elegante no meio do gráfico vazio.
        let meio = Ret::new(gr.x + 28.0, gr.y, gr.w - 28.0, gr.h);
        let cy = meio.centro_y();
        let (t1, t2) = if est.foto.rodando {
            ("Conectando à partida…", "Os números aparecem assim que o jogo mandar a primeira amostra.")
        } else {
            ("Aguardando partida", "Abra o jogo para ver FPS, memória e GPU ao vivo.")
        };
        gfx.brilho("pc_espera", theme::ROXO, meio.x + meio.w * 0.5, cy, meio.h.min(meio.w) * 0.42, 0.18);
        gfx.texto(ic::GRAFICO, Estilo::IconeG, Ret::new(meio.x, cy - 40.0, meio.w, 26.0), Alinha::Centro, theme::ROSA.a(0.85));
        gfx.texto(t1, Estilo::Forte, Ret::new(meio.x, cy - 10.0, meio.w, 20.0), Alinha::Centro, theme::TEXTO);
        gfx.texto(t2, Estilo::Pequeno, Ret::new(meio.x + 8.0, cy + 12.0, meio.w - 16.0, 18.0), Alinha::Centro, theme::TEXTO_SUAVE);
    }

    // As barras de uso.
    let ram_total = hw.ram_total_mb as f64 / 1024.0;
    let vram_total = hw.vram_mb as f64 / 1024.0;
    let total = |t: f64| if t > 0.0 { format!("— / {t:.0} GB") } else { "—".to_owned() };
    let (vram, ram, gpu) = match &resumo {
        Some(r) => {
            let vram = match (r.vram_usada_gb, r.vram_total_gb, r.vram_pct) {
                (Some(u), Some(t), Some(p)) => (format!("{} / {t:.0} GB · {:.0}%", virgula(u, 1), p * 100.0), Some(p)),
                (Some(u), _, _) => (format!("{} GB", virgula(u, 1)), None),
                _ => (total(vram_total), None),
            };
            let ram = if ram_total > 0.0 {
                (format!("{} / {ram_total:.0} GB · {:.0}%", virgula(r.ram_usada_gb, 1), r.ram_pct * 100.0), Some(r.ram_pct))
            } else {
                (format!("{} GB", virgula(r.ram_usada_gb, 1)), None)
            };
            let mut g = format!("{:.0}%", r.gpu_busy_pct);
            if let Some(s) = tel.latest() {
                g.push_str(&format!(" · preparo {} ms", virgula(s.prep_ms, 1)));
            }
            if let Some(t) = r.gpu_temp_c {
                g.push_str(&format!(" · {t} °C"));
            }
            (vram, ram, (g, Some((r.gpu_busy_pct / 100.0) as f32)))
        }
        None => (
            (total(vram_total), None),
            (total(ram_total), None),
            (hw.gpu_temp_c.map_or_else(|| "—".to_owned(), |t| format!("— · {t} °C")), None),
        ),
    };
    let linhas = [
        ("VRAM", vram, "barra_vram", &theme::POR_DO_SOL[..]),
        ("RAM", ram, "barra_ram", &theme::DEGRADE_AZUL_ROXO[..]),
        ("GPU", gpu, "barra_gpu", &theme::DEGRADE_VERDE[..]),
    ];
    for (i, (rotulo, (valor, frac), nome, paradas)) in linhas.iter().enumerate() {
        let r = Ret::new(ix, barras_y + i as f32 * 36.0, iw, 30.0);
        theme::barra_uso(gfx, r, rotulo, valor, *frac, nome, paradas);
    }
}

/// A barra fixa no pé da janela (fora do assistente): a placa de vídeo à esquerda e os atalhos à direita.
/// `vidro`: com o fundo desfocado atrás (no Início, onde a arte está nítida).
pub fn barra_inferior(gfx: &Gfx, janela: Ret, r: Ret, est: &Estado, alvos: &mut Vec<Alvo>, vidro: bool) {
    if vidro {
        gfx.vidro(janela, r, 0.0, Enquadra::Heroi);
    }
    gfx.retangulo(r, theme::FUNDO.a(if vidro { 0.66 } else { 0.5 }));
    gfx.linha(r.x, r.y + 0.5, r.direita(), r.y + 0.5, theme::BORDA, 1.0);
    let cy = r.centro_y();

    // Os atalhos, medidos da direita para a esquerda e desenhados da esquerda para a direita (a ordem do foco).
    let logs = est.cfg.logs_path().to_string_lossy().into_owned();
    let botoes = [
        (ic::PASTA, "Abrir pasta do jogo", Acao::AbrirPasta(est.cfg.game_dir.clone()), !est.foto.pasta_ok),
        (ic::ARQUIVO, "Logs", Acao::AbrirPasta(logs), false),
        (ic::ENGRENAGEM, "Configurações", Acao::Aba(Pagina::Sistema), false),
    ];
    let larguras: Vec<f32> = botoes.iter().map(|b| gfx.medir(b.1, Estilo::Botao).0 + 50.0).collect();
    let total: f32 = larguras.iter().sum::<f32>() + 8.0 * (botoes.len() - 1) as f32;
    let mut bx = r.direita() - 16.0 - total;
    let inicio_botoes = bx;
    for ((icone, texto, acao, desab), bw) in botoes.into_iter().zip(larguras) {
        let br = Ret::new(bx, cy - 16.0, bw, 32.0);
        botao(gfx, est, alvos, br, icone, texto, EstiloBotao::Secundario, acao, desab);
        bx += bw + 8.0;
    }

    // O chip da placa: nome, memória de vídeo, driver e a versão do Windows.
    let hw = &est.foto.hw;
    let nome = hw.gpu_nome.replace("NVIDIA ", "").replace("GeForce ", "").replace("AMD ", "");
    let mut partes = Vec::new();
    if hw.vram_mb > 0 {
        partes.push(format!("{:.0} GB VRAM", (hw.vram_mb as f32 / 1024.0).round()));
    }
    if !hw.driver_version.is_empty() {
        partes.push(format!("driver {}", hw.driver_version));
    }
    partes.push(hw.os_label());
    let detalhe = partes.join(" · ");
    let (nw, _) = gfx.medir(&nome, Estilo::FortePequeno);
    let (dw, _) = gfx.medir(&detalhe, Estilo::Pequeno);
    let maximo = inicio_botoes - 16.0 - (r.x + 16.0);
    if maximo < 90.0 {
        return;
    }
    let chip = Ret::new(r.x + 16.0, cy - 16.0, (nw + dw + 58.0).min(maximo), 32.0);
    gfx.arredondado(chip, 16.0, theme::FUNDO.a(0.55));
    gfx.contorno(chip, 16.0, theme::BORDA_FORTE, 1.0);
    let cor_ic = if hw.vendor == GpuVendor::Nvidia { theme::VERDE_NVIDIA } else { theme::CIANO };
    gfx.texto_meio(ic::MONITOR, Estilo::IconeP, Ret::new(chip.x + 12.0, chip.y, 16.0, chip.h), Alinha::Esq, cor_ic);
    let nx = chip.x + 34.0;
    let (usado, _) = gfx.texto_meio(&nome, Estilo::FortePequeno, Ret::new(nx, chip.y, (chip.direita() - 12.0 - nx).max(10.0), chip.h), Alinha::Esq, theme::TEXTO);
    let dx = nx + usado + 8.0;
    if chip.direita() - 12.0 - dx > 30.0 {
        gfx.texto_meio(&detalhe, Estilo::Pequeno, Ret::new(dx, chip.y, chip.direita() - 12.0 - dx, chip.h), Alinha::Esq, theme::TEXTO_SUAVE);
    }
}

// -------------------------------------------------------------------------------------------------------------
// Gráficos, Controles e Mods
// -------------------------------------------------------------------------------------------------------------

/// O painel de perfis no alto de Perfis e Gráficos (o mesmo do Início, num painel comum e sem o atalho).
fn perfis(l: &mut L) {
    let r = Ret::new(l.x, l.y, l.w, PERFIL_H);
    painel_perfil(l.gfx, r, r, l.est, l.alvos, false, false);
    l.y += PERFIL_H + 16.0;
}

fn graficos(l: &mut L) {
    match l.est.subaba {
        0 => {
            let stretch = l.est.cfg.stretch;
            perfis(l);
            l.secao(ic::MONITOR, "Tela", 6);
            l.seg("Console de referência", "Series S é mais leve; Series X tem qualidade completa e Ray Tracing", "console", None);
            l.sel("Resolução", "Resolução de saída do jogo (inclui ultrawide 21:9)", "resolution", None);
            l.seg("Modo de tela", "Sem bordas é o mais prático; Alt+Enter ou F10 alterna no jogo", "display_mode", None);
            l.tog("Esticar tela (Stretch)", "Preenche toda a tela sem barras laterais (LARP_STRETCH)", "stretch", stretch, None);
            l.seg("Limite de FPS", "Meta de quadros por segundo", "frame_rate", None);
            l.seg("Intervalo de sincronização", "Sincronização vertical quando FPS estiver livre (sync_interval)", "sync_interval", None);
            l.fim_secao();
            l.secao(ic::VELOCIDADE, "Memória de vídeo", 3);
            l.sel("Orçamento de streaming", "Menos memória para placas de 8 a 12 GB (Padrão = o do console)", "stream_budget", None);
            l.sel("Orçamento da placa (VRAM)", "Limite de memória de vídeo visível ao gerenciador do LARP", "card_budget", None);
            l.seg("Detalhe das texturas", "Médio economiza cerca de 75% de memória de vídeo", "texture_detail", None);
            l.fim_secao();
        }
        1 => {
            let (hud, mfg) = (l.est.cfg.fg_hudless, l.est.cfg.mfg_unlocker);
            l.secao(ic::MONITOR, "Upscaling", 5);
            l.seg("Upscaler", "Renderiza menor e reconstrói a imagem: mais FPS", "upscaler", None);
            l.sel("Modo do upscaler", "Qualidade é mais nítido; Desempenho dá mais FPS", "upscaler_mode", None);
            l.sel("Escala interna do jogo", "Resolução de render quando o upscaler estiver Desligado", "scaling_mode", None);
            l.sel("Nitidez", "Realce aplicado depois do upscaling", "upscaler_sharpening", None);
            l.seg("Anti-aliasing temporal (TAA)", "Suavização temporal nativa do título (0 = desligado)", "taa", None);
            l.fim_secao();
            l.secao(ic::RAIO, "Geração de quadros", 5);
            l.seg("Frame Generation", "Multiplica os quadros exibidos; precisa de DLSS, FSR ou DittoSR", "frame_generation", Some(("NVIDIA", theme::LARANJA)));
            l.seg("Gerador de quadros", "MVFG chega a 4x em qualquer placa", "frame_generator", None);
            l.seg("NVIDIA Reflex", "Diminui o atraso entre o comando e a tela", "reflex", None);
            l.tog("Esconder a interface do Frame Gen", "Deixa o HUD mais nítido com a geração de quadros", "fg_hudless", hud, None);
            l.tog("MFG Unlocker (RTX 30)", "Frame Gen em placas RTX 30 (carrega o winmm.dll da pasta mfg\\)", "mfg_unlocker", mfg, Some(("OPCIONAL", theme::AMARELO)));
            l.fim_secao();
        }
        2 => {
            let (hdr, perf, adv) = (l.est.cfg.hdr, l.est.cfg.perf_overlay, l.est.cfg.advisor);
            l.secao(ic::BRILHO, "Cor e brilho", if hdr { 5 } else { 3 });
            l.tog("HDR10", "Precisa do HDR ligado nas configurações do Windows", "hdr", hdr, None);
            if hdr {
                l.sel("Papel branco SDR (HDR)", "Brilho da interface e elementos SDR no modo HDR", "hdr_paper_white", None);
                l.sel("Brilho máximo (nits HDR)", "Pico máximo de luminância informado em HDR10", "hdr_max_nits", None);
            }
            l.sel("Exposição (brilho)", "Ajuste fino do brilho da imagem (-2.0 a +2.0 EV)", "exposure", None);
            l.sel("Gamma", "Curva de luminosidade do jogo (15 = padrão 2.4)", "gamma", None);
            l.fim_secao();

            l.secao(ic::VELOCIDADE, "Desfoque de movimento", 3);
            l.seg("Motion Blur", "Desfoque de movimento em câmera e veículos", "motion_blur", None);
            l.sel("Limite do blur", "Tamanho máximo do rastro de desfoque (padrão = 16)", "motion_blur_limit", None);
            l.sel("Intensidade do blur", "Força multiplicadora do desfoque (padrão = 1)", "motion_blur_scale", None);
            l.fim_secao();

            l.secao(ic::INFO, "Interface e avisos", 4);
            l.seg("Posição do radar ultrawide", "Alinhamento do radar em telas 21:9 (experimental)", "hud_placement", None);
            l.sel("Escala do radar", "Tamanho do minimapa no canto da tela", "hud_scale", None);
            l.tog("Painel de desempenho (F9) ao abrir", "Mostra FPS, GPU e VRAM logo ao iniciar o jogo", "perf_overlay", perf, None);
            l.tog("Avisos do Advisor no jogo", "Exibe alertas de VRAM e dicas do LARP na tela", "advisor", adv, None);
            l.fim_secao();
        }
        3 => {
            let qtd_custom = l.est.cfg.game_extras.len();
            let desc_ext = if qtd_custom == 0 {
                format!("Todas as {} opções internas estão no padrão do jogo", opcoes::GAME_OPTS.len())
            } else {
                format!("{qtd_custom} opção(ões) personalizada(s) — sincronizadas com o menu F10")
            };
            l.secao(ic::ESTRELA, "Ajustes internos do jogo (F10)", 1);
            l.acao(
                "Qualidade interna do motor",
                &desc_ext,
                ic::ATUALIZAR,
                "Restaurar padrões",
                EstiloBotao::Secundario,
                Acao::ResetarExtrasJogo,
                qtd_custom == 0,
            );
            l.fim_secao();

            for (grupo, icone, titulo) in [
                (opcoes::GrupoJogo::SombrasRt, ic::BRILHO, "Iluminação, Sombras e Ray Tracing"),
                (opcoes::GrupoJogo::AguaVol, ic::MONITOR, "Água e Volumétricos"),
                (opcoes::GrupoJogo::Qualidade, ic::VELOCIDADE, "Cenário, Efeitos e Desempenho"),
                (opcoes::GrupoJogo::TexturasLod, ic::PACOTE, "Texturas e Distância (LOD)"),
            ] {
                let itens: Vec<&opcoes::GameOpt> = opcoes::GAME_OPTS.iter().filter(|o| o.grupo == grupo).collect();
                l.secao(icone, titulo, itens.len());
                for opt in itens {
                    if opt.valores.len() <= 5 {
                        l.seg(opt.titulo, opt.descricao, opt.key, None);
                    } else {
                        l.sel(opt.titulo, opt.descricao, opt.key, None);
                    }
                }
                l.fim_secao();
            }
        }
        _ => {
            let (cvv, wd) = (l.est.cfg.nvapi_cvv, l.est.cfg.disable_watchdog);
            let neural = if l.est.cfg.neural_plugin_path.is_empty() {
                "Padrão: engine\\dittosr (LARP_DITTOSR_PATH)".to_owned()
            } else {
                l.est.cfg.neural_plugin_path.clone()
            };
            l.secao(ic::ENGRENAGEM, "Avançado", 5);
            l.seg("Backend do DLSS-G", "NGX é o nativo do LARP; Streamline usa os proxies da NVIDIA", "fg_backend", None);
            l.sel("Espera de pipeline por quadro", "Evita travadas longas enquanto shaders novos compilam (LARP_PIPELINE_WAIT_MS)", "pipeline_wait_ms", None);
            l.tog("Memória de vídeo visível à CPU", "NVIDIA com ReBAR quando o GPU_UPLOAD não está ativo, ex.: Windows 10 (LARP_CVV)", "nvapi_cvv", cvv, None);
            l.acao("Plugin neural externo", &neural, ic::PASTA, "Escolher…", EstiloBotao::Secundario, Acao::EscolherPluginNeural, false);
            l.tog("Desativar watchdog de 30s", "Evita queda em travadas longas ao carregar mundo/shaders (LARP_TITLE_WATCHDOG=0)", "disable_watchdog", wd, None);
            l.fim_secao();
        }
    }
}

fn controles(l: &mut L) {
    match l.est.subaba {
        0 => {
            let fp = l.est.cfg.first_person;
            l.secao(ic::CONTROLE, "Entrada", 4);
            l.seg("Dispositivo", "Automático alterna sozinho entre teclado e controle", "controls", None);
            l.seg("Ícones dos botões", "Quais botões aparecem nas dicas do jogo", "prompts", None);
            l.tog("Começar em primeira pessoa", "Liga a visão em 1ª pessoa do jogo (o F7 alterna)", "first_person", fp, None);
            l.seg("Centralizar a câmera no veículo", "Automático volta ao mover o carro; Desligado deixa livre", "vehicle_auto_center", None);
            l.fim_secao();
        }
        1 => {
            let (inv, wheel, mapa, dirigir) = (
                l.est.cfg.mouse_invert_y,
                l.est.cfg.wheel_invert,
                l.est.cfg.map_mouse,
                l.est.cfg.keyboard_driving,
            );
            l.secao(ic::MOUSE, "Mouse", 5);
            l.seg("Câmera do mouse", "Direta 1:1 tira a zona morta e a suavização", "mouse_camera", None);
            l.sel("Sensibilidade", "Velocidade do giro da câmera", "mouse_sens", None);
            l.tog("Inverter o eixo Y", "Inverte o movimento vertical da câmera", "mouse_invert_y", inv, None);
            l.tog("Inverter rolagem do mouse", "Inverte a roda do mouse em menus, mapa e troca de armas", "wheel_invert", wheel, None);
            l.tog("Mouse no mapa", "Clique marca o destino, arrastar move e a roda dá zoom", "map_mouse", mapa, None);
            l.fim_secao();
            l.secao(ic::TECLADO, "Teclado", 3);
            l.tog("Dirigir pelo teclado", "W/S acelera e freia, Shift/Ctrl inclinam, o mouse faz LB/RB", "keyboard_driving", dirigir, None);
            l.acao("Editar as teclas", "Abre o controls.ini no Bloco de Notas", ic::ARQUIVO, "Editar", EstiloBotao::Destaque, Acao::AbrirControlsIni, false);
            l.acao("Restaurar o controls.ini", "Cria o arquivo de teclas de novo com a sensibilidade atual", ic::ATUALIZAR, "Restaurar", EstiloBotao::Secundario, Acao::CriarControlsIni, false);
            l.fim_secao();

            let binds = crate::larp_cfg::ler_controls_binds(&l.est.cfg);
            let b = |k: &str| binds.get(k).map(String::as_str).unwrap_or("-").to_owned();
            let texto = format!(
                "Andar {}/{}/{}/{}   ·   Correr {}   ·   Pular {}   ·   Interagir {}   ·   Entrar no veículo {}   ·   Armas {}   ·   Mapa {}",
                b("move_up"),
                b("move_left"),
                b("move_down"),
                b("move_right"),
                b("sprint"),
                b("jump"),
                b("interact"),
                b("enter_vehicle"),
                b("weapon_wheel"),
                b("map"),
            );
            let alt = l.gfx.altura_paragrafo(&texto, Estilo::Corpo, l.w - 36.0);
            let r = Ret::new(l.x, l.y, l.w, alt + 62.0);
            theme::painel(l.gfx, r, 16.0);
            theme::titulo_secao(l.gfx, r.x + 18.0, r.y + 16.0, r.w - 36.0, ic::TECLADO, "Teclas atuais");
            l.gfx.paragrafo(&texto, Estilo::Corpo, Ret::new(r.x + 18.0, r.y + 44.0, r.w - 36.0, alt + 4.0), theme::TEXTO_DIM);
            l.y += r.h + 16.0;
        }
        _ => {
            let (gat, vib) = (l.est.cfg.ds_triggers, l.est.cfg.ds_trigger_rumble);
            l.secao(ic::CONTROLE, "DualSense (PS5)", 3);
            l.tog("Gatilhos adaptáveis", "Efeitos nos gatilhos por USB e Bluetooth (precisa do SDL3.dll)", "ds_triggers", gat, None);
            l.tog("Vibração nos gatilhos", "Espelha a vibração do controle nos gatilhos", "ds_trigger_rumble", vib, None);
            l.seg("Cor da luz", "A barra de luz do controle", "ds_lightbar", None);
            l.fim_secao();
        }
    }
}

fn mods(l: &mut L) {
    let cfg = &l.est.cfg;
    let (intro, indiano, trainer, sem_mods) = (cfg.skip_intro, cfg.indiano_mod, cfg.trainer, cfg.no_mods);
    l.secao(ic::ESTRELA, "Extras do jogo", 4);
    l.tog("Pular o vídeo de abertura", "Vai direto para o menu inicial ao abrir o jogo", "skip_intro", intro, None);
    l.seg("Pular filmes", "Só logos pula as aberturas; Todos pula até os fundos animados", "skip_bink", None);
    l.tog("Indiano Mod (F4 / F5 / RB + Esquerda)", "Só funciona em motores compilados com o mod", "indiano_mod", indiano, None);
    l.tog("Trainer externo", "Deixa um trainer conversar com o jogo (LARP_TRAINER)", "trainer", trainer, None);
    l.fim_secao();

    l.secao(ic::ESCUDO, "Modo seguro", 1);
    l.tog("Desligar todos os mods", "Ignora os .dll e .asi da pasta mods\\ nesta partida", "no_mods", sem_mods, None);
    l.fim_secao();

    let lista = l.est.foto.mods.clone();
    let pasta = crate::mods::pasta_mods(&cfg.engine_dir()).to_string_lossy().into_owned();
    l.secao(ic::PASTA, "Arquivos da pasta mods\\", 1 + lista.len().max(1));
    {
        let r = Ret::new(l.x, l.y, l.w, LINHA_H);
        theme::linha_config(l.gfx, r, "Pasta mods\\", &pasta, None, 300.0, false, false, true);
        l.primeira = false;
        l.y += LINHA_H;
        let b1 = Ret::new(r.direita() - 18.0 - 136.0, r.centro_y() - 17.0, 136.0, 34.0);
        let b2 = Ret::new(b1.x - 10.0 - 154.0, b1.y, 154.0, 34.0);
        botao(l.gfx, l.est, l.alvos, b2, ic::ATUALIZAR, "Atualizar lista", EstiloBotao::Fantasma, Acao::RecarregarMods, false);
        botao(l.gfx, l.est, l.alvos, b1, ic::PASTA, "Abrir pasta", EstiloBotao::Secundario, Acao::AbrirPasta(pasta.clone()), false);
    }
    if lista.is_empty() {
        l.info("Nenhum mod encontrado", "Coloque arquivos .dll ou .asi na pasta mods\\ e eles aparecem aqui");
    } else {
        for (i, m) in lista.iter().enumerate() {
            let r = l.linha(&m.nome, if m.ativo { "Ligado: clique para desligar" } else { "Desligado (.disabled): clique para ligar" }, None, theme::LARGURA_CHAVE);
            theme::chave(l.gfx, r.direita() - 18.0, r.centro_y(), m.ativo, l.est.hover_em(&r));
            l.alvos.push(Alvo { r, acao: Acao::AlternarMod(i), focavel: true });
        }
    }
    l.fim_secao();
}

// -------------------------------------------------------------------------------------------------------------
// Desempenho
// -------------------------------------------------------------------------------------------------------------

fn desempenho(l: &mut L) {
    let (gfx, est) = (l.gfx, l.est);
    let (x, w) = (l.x, l.w);
    let s = est.tel.latest();

    // Quatro números grandes.
    let gap = 14.0;
    let cw = (w - gap * 3.0) / 4.0;
    let cartoes: [(&str, &str, String, String, Cor); 4] = [
        (
            ic::VELOCIDADE,
            "FPS (nativo / com FG)",
            s.map_or_else(|| "—".to_owned(), |s| s.fg_fps.map_or_else(|| format!("{:.0}", s.fps), |fg| format!("{:.0} / {:.0}", s.fps, fg))),
            s.map_or_else(|| "Aguardando o jogo".to_owned(), |s| format!("{} ms por quadro", virgula(s.frame_ms, 1))),
            theme::VERDE,
        ),
        (
            ic::MONITOR,
            "Placa de vídeo",
            s.map_or_else(|| "—".to_owned(), |s| format!("{} ms", virgula(s.gpu_ms, 1))),
            s.map_or_else(|| "Tempo da GPU".to_owned(), |s| format!("Preparo {} ms · uso {:.0}%", virgula(s.prep_ms, 1), s.gpu_busy_pct)),
            theme::CIANO,
        ),
        (
            ic::PACOTE,
            "Memória de vídeo",
            s.and_then(|s| s.vram_used_gb).map_or_else(|| "—".to_owned(), |u| format!("{} GB", virgula(u, 1))),
            s.map_or_else(|| "Memória de vídeo e RAM".to_owned(), |s| format!("de {:.0} GB · RAM {} GB", s.vram_budget_gb.unwrap_or(0.0), virgula(s.ram_gb, 1))),
            theme::AMARELO,
        ),
        (
            ic::RAIO,
            "Shaders prontos",
            s.map_or_else(|| "—".to_owned(), |s| format!("{}", s.pipelines_ready)),
            s.map_or_else(|| "Pipelines".to_owned(), |s| format!("compilando {} · na fila {}", s.pipelines_compiling, s.pipelines_queued)),
            theme::ROSA,
        ),
    ];
    for (i, (icone, titulo, valor, sub, cor)) in cartoes.iter().enumerate() {
        let r = Ret::new(x + i as f32 * (cw + gap), l.y, cw, 96.0);
        theme::painel(gfx, r, 16.0);
        gfx.texto_meio(icone, Estilo::IconeP, Ret::new(r.x + 16.0, r.y + 12.0, 16.0, 18.0), Alinha::Esq, *cor);
        gfx.texto_meio(titulo, Estilo::Pequeno, Ret::new(r.x + 38.0, r.y + 12.0, r.w - 50.0, 18.0), Alinha::Esq, theme::TEXTO_SUAVE);
        gfx.texto(valor, Estilo::Titulo, Ret::new(r.x + 16.0, r.y + 32.0, r.w - 28.0, 36.0), Alinha::Esq, theme::TEXTO);
        gfx.texto(sub, Estilo::Pequeno, Ret::new(r.x + 16.0, r.y + 70.0, r.w - 28.0, 16.0), Alinha::Esq, theme::TEXTO_SUAVE);
    }
    l.y += 96.0 + 16.0;

    // O gráfico dos quadros.
    let painel = Ret::new(x, l.y, w, 200.0);
    theme::painel(gfx, painel, 16.0);
    theme::titulo_secao(gfx, painel.x + 18.0, painel.y + 16.0, painel.w - 36.0, ic::GRAFICO, "Tempo de cada quadro (últimas 120 amostras)");
    let valores: Vec<f32> = est.tel.samples.iter().map(|s| s.frame_ms as f32).collect();
    let max_v = valores.iter().copied().fold(40.0f32, f32::max);
    theme::grafico_barras(gfx, Ret::new(painel.x + 16.0, painel.y + 44.0, painel.w - 32.0, painel.h - 60.0), &valores, max_v, 33.3, 50.0);
    l.y += painel.h + 16.0;

    // O diagnóstico em palavras.
    let gargalo = est.tel.classificar_gargalo();
    let nivel = if est.tel.erro_0x887a0005 > 0 {
        NivelSaude::Erro
    } else if est.tel.erro_regions > 0 || gargalo.contains("Limitado") || gargalo.contains("Pressão") {
        NivelSaude::Aviso
    } else {
        NivelSaude::Ok
    };
    let chip = theme::chip_status(gfx, x, l.y, nivel, gargalo);
    let detalhe = format!(
        "Quedas da placa (0x887A0005): {}   ·   regions: {}   ·   DRED: {}",
        est.tel.erro_0x887a0005,
        est.tel.erro_regions,
        if est.tel.dred_capturado {
            "capturado"
        } else if est.cfg.dred_enabled {
            "armado"
        } else {
            "desligado"
        }
    );
    gfx.texto_meio(&detalhe, Estilo::Pequeno, Ret::new(chip.direita() + 14.0, l.y, (x + w - chip.direita() - 14.0).max(10.0), 30.0), Alinha::Esq, theme::TEXTO_SUAVE);
    l.y += 30.0 + 16.0;

    let dred = est.cfg.dred_enabled;
    l.secao(ic::ESCUDO, "Diagnóstico de quedas", 1);
    l.tog("Ligar o DRED", "Registra qual comando da placa falhou se o jogo cair com 0x887A0005 (LARP_D3D12_DRED)", "dred_enabled", dred, None);
    l.fim_secao();

    // Ações de suporte.
    let bw = (w - 24.0) / 3.0;
    let y = l.y;
    botao(gfx, est, l.alvos, Ret::new(x, y, bw, 38.0), ic::COPIAR, "Copiar resumo para IA", EstiloBotao::Destaque, Acao::CopiarMultiAi, false);
    botao(gfx, est, l.alvos, Ret::new(x + bw + 12.0, y, bw, 38.0), ic::PACOTE, "Gerar pacote de logs", EstiloBotao::Secundario, Acao::ExportarZipLogs, est.ocupado());
    botao(gfx, est, l.alvos, Ret::new(x + (bw + 12.0) * 2.0, y, bw, 38.0), ic::ARQUIVO, "Abrir play.log", EstiloBotao::Secundario, Acao::AbrirPlayLog, false);
    l.y += 38.0 + 18.0;

    // Os últimos avisos do log.
    let linhas = est.tel.log_alerts.len().min(6);
    let caixa = Ret::new(x, l.y, w, 58.0 + (linhas.max(1) as f32) * 20.0);
    theme::painel(gfx, caixa, 16.0);
    theme::titulo_secao(gfx, caixa.x + 18.0, caixa.y + 16.0, caixa.w - 36.0, ic::AVISO, "Últimos avisos do play.log");
    if linhas == 0 {
        gfx.texto("Nenhum erro ou aviso nesta sessão.", Estilo::Pequeno, Ret::new(caixa.x + 18.0, caixa.y + 46.0, caixa.w - 36.0, 18.0), Alinha::Esq, theme::TEXTO_SUAVE);
    } else {
        let mut ly = caixa.y + 44.0;
        for a in est.tel.log_alerts.iter().rev().take(6) {
            gfx.texto(a, Estilo::Mono, Ret::new(caixa.x + 18.0, ly, caixa.w - 36.0, 18.0), Alinha::Esq, theme::AMARELO);
            ly += 20.0;
        }
    }
    l.y += caixa.h + 8.0;
}

// -------------------------------------------------------------------------------------------------------------
// Configurações
// -------------------------------------------------------------------------------------------------------------

fn configuracoes(l: &mut L) {
    let cfg = &l.est.cfg;
    let foto = &l.est.foto;
    match l.est.subaba {
        0 => {
            l.secao(ic::PASTA, "Pastas", 5);
            let jogo = if cfg.game_dir.is_empty() { "Não definida".to_owned() } else { cfg.game_dir.clone() };
            l.acao("Pasta do jogo", &jogo, ic::PASTA, "Alterar…", EstiloBotao::Secundario, Acao::EscolherJogo, false);
            l.acao("Motor (larp.exe)", &cfg.engine, ic::ARQUIVO, "Alterar…", EstiloBotao::Secundario, Acao::EscolherMotor, false);
            l.acao("Dados e saves", &cfg.data_dir, ic::PASTA, "Alterar…", EstiloBotao::Secundario, Acao::EscolherPasta(Campo::Dados), false);
            l.acao("Cache de shaders", &cfg.cache_dir, ic::PASTA, "Alterar…", EstiloBotao::Secundario, Acao::EscolherPasta(Campo::Cache), false);
            l.acao("Logs", &cfg.logs_dir, ic::PASTA, "Alterar…", EstiloBotao::Secundario, Acao::EscolherPasta(Campo::Logs), false);
            l.fim_secao();
        }
        1 => {
            let ocupado = l.est.ocupado();
            let situacao = if foto.procurando_upd {
                "Procurando uma versão nova no GitHub…".to_owned()
            } else if let Some(v) = &foto.nova_versao {
                format!("Versão nova disponível: {} ({})", v.tag, v.nome)
            } else if let Some(e) = &foto.erro_upd {
                format!("Não deu para conferir: {e}")
            } else if foto.upd_conferida {
                "Você está na versão mais recente.".to_owned()
            } else {
                "Ainda não conferido.".to_owned()
            };
            l.secao(ic::SYNC, &format!("AconteseNvidia v{}", crate::atualizar::versao_atual()), 3);
            l.acao("Situação", &situacao, ic::ATUALIZAR, "Procurar agora", EstiloBotao::Destaque, Acao::ProcurarAtualizacao, ocupado);
            if let Some(v) = &foto.nova_versao {
                let titulo = format!("Instalar a {}", v.tag);
                l.acao(&titulo, "O pacote é conferido pela assinatura antes de instalar", ic::BAIXAR, "Instalar", EstiloBotao::Principal, Acao::InstalarAtualizacao, ocupado);
            } else {
                l.acao("Motor do jogo", "Baixa de novo o larp.exe assinado da última versão", ic::BAIXAR, "Baixar motor", EstiloBotao::Secundario, Acao::BaixarMotor, ocupado);
            }
            l.acao("Instalar de um arquivo", "Um AconteseNvidia-vX.Y.Z.zip com o .sig ao lado", ic::PACOTE, "Escolher .zip…", EstiloBotao::Secundario, Acao::InstalarDeArquivo, ocupado);
            l.fim_secao();
            l.secao(ic::ABRIR, "Atalhos", 2);
            l.acao("Atalhos do Windows", "Na Área de Trabalho e no Menu Iniciar", ic::ABRIR, "Criar atalhos", EstiloBotao::Secundario, Acao::CriarAtalhos, false);
            l.acao(
                "Novidades e créditos",
                "O que mudou em cada versão, a licença GPL-3.0-or-later e quem fez o quê",
                ic::INFO,
                "Ver Sobre",
                EstiloBotao::Secundario,
                Acao::AbaSub(Pagina::Sistema, SUB_SOBRE),
                false,
            );
            l.fim_secao();
        }
        2 => {
            let atual = l.gfx.fundo_atual().map(|p| std::path::Path::new(p).file_name().map_or_else(|| p.to_owned(), |n| n.to_string_lossy().into_owned()));
            let qtd = l.gfx.qtd_fundos();
            let desc_atual = match atual {
                Some(n) if qtd > 1 => format!("{n} · {qtd} imagens no rodízio (troca a cada 30 s)"),
                Some(n) => n,
                None => "Pôr do sol desenhado pelo launcher (nenhuma imagem encontrada)".to_owned(),
            };
            let tem_capa = !cfg.capa.is_empty();
            l.secao(ic::FOTO, "Imagem de fundo", if tem_capa { 4 } else { 3 });
            l.acao("Imagem atual", &desc_atual, ic::SYNC, "Trocar agora", EstiloBotao::Secundario, Acao::TrocarFundo, qtd < 2);
            l.acao("Escolher uma imagem", "PNG ou JPG; ela fica fixa como fundo", ic::FOTO, "Escolher…", EstiloBotao::Destaque, Acao::EscolherCapa, false);
            if tem_capa {
                let capa = cfg.capa.clone();
                l.acao("Voltar para a arte do jogo", &capa, ic::VOLTAR, "Usar a arte do jogo", EstiloBotao::Secundario, Acao::UsarArteDoJogo, false);
            }
            let pasta = super::pasta_fundos().to_string_lossy().into_owned();
            l.acao(
                "Pasta de fundos",
                "Coloque wallpapers ou prints aqui: o launcher alterna entre eles e a arte do jogo",
                ic::PASTA,
                "Abrir pasta",
                EstiloBotao::Secundario,
                Acao::AbrirPasta(pasta),
                false,
            );
            l.fim_secao();
            l.secao(ic::MONITOR, "Menu F10 dentro do jogo", 4);
            l.sel("Idioma do motor (F10)", "Idioma do menu F10, painel de desempenho e avisos", "language", None);
            l.seg("Estilo do menu F10", "Novo visual em abas (Darner) ou painel clássico", "menu_style", None);
            l.sel("Transparência do menu F10", "Quanto da imagem do jogo aparece atrás do menu", "menu_see", None);
            l.seg("Tamanho do texto (F10)", "Escala da fonte do menu dentro do jogo", "menu_text", None);
            l.fim_secao();
        }
        4 => changelog_tela(l),
        5 => sobre(l),
        _ => {
            let avancado = cfg.modo_avancado;
            l.secao(ic::ENGRENAGEM, "Avançado", if avancado { 3 } else { 1 });
            l.tog("Modo avançado", "Mostra opções de teste: threads do preload e simulação de memória de vídeo", "modo_avancado", avancado, None);
            if avancado {
                l.seg("Threads do preload", "Quantos núcleos preparam os shaders (LARP_PRELOAD_THREADS)", "preload_threads", None);
                l.sel("Simular memória de vídeo", "Testa orçamentos de 8 e 12 GB (LARP_SIM_VRAM_MB)", "sim_vram_mb", None);
            }
            l.fim_secao();
            l.secao(ic::AJUDA, "Ajuda", 2);
            l.acao("Assistente de primeiros passos", "Refaz a configuração guiada em 5 etapas", ic::AJUDA, "Abrir", EstiloBotao::Destaque, Acao::AbrirWizard(1), false);
            l.acao("Guia de primeiros passos", "O passo a passo completo em texto (docs\\primeiros-passos.md)", ic::ARQUIVO, "Abrir guia", EstiloBotao::Secundario, Acao::AbrirGuia, false);
            l.fim_secao();
        }
    }
}

// -------------------------------------------------------------------------------------------------------------
// Changelog e Sobre
// -------------------------------------------------------------------------------------------------------------

/// O histórico de versões (de `crate::changelog`): um painel por versão, do mais novo ao mais antigo, com os selos
/// coloridos de cada mudança e a versão instalada em destaque.
fn changelog_tela(l: &mut L) {
    let gfx = l.gfx;
    let atual = format!("v{}", crate::atualizar::versao_atual());
    // A legenda dos selos.
    let mut lx = l.x + 4.0;
    for tag in [TagMudanca::Novo, TagMudanca::Melhoria, TagMudanca::Correcao] {
        lx = theme::selo(gfx, lx, l.y + 2.0, tag.rotulo(), cor_da_tag(tag)).direita() + 8.0;
    }
    gfx.texto("Do mais novo para o mais antigo", Estilo::Pequeno, Ret::new(lx + 6.0, l.y + 1.0, (l.x + l.w - lx - 6.0).max(10.0), 18.0), Alinha::Esq, theme::TEXTO_SUAVE);
    l.y += 34.0;

    let coluna = 104.0;
    let tw = (l.w - 40.0 - coluna).max(120.0);
    for v in changelog::HISTORICO {
        let alturas: Vec<f32> = v.itens.iter().map(|it| gfx.altura_paragrafo(it.texto, Estilo::Corpo, tw).max(18.0)).collect();
        let h = 64.0 + alturas.iter().map(|a| a + 12.0).sum::<f32>() + 6.0;
        let r = Ret::new(l.x, l.y, l.w, h);
        let eh_atual = v.versao == atual;
        theme::painel(gfx, r, 16.0);
        if eh_atual {
            let filete = Ret::new(r.x, r.y + 18.0, 3.0, h - 36.0);
            gfx.degrade("changelog_atual", &theme::POR_DO_SOL, filete, 1.5, (0.0, filete.y), (0.0, filete.baixo()));
        }
        let (vw, _) = gfx.texto(v.versao, Estilo::Titulo, Ret::new(r.x + 20.0, r.y + 12.0, 200.0, 40.0), Alinha::Esq, theme::TEXTO);
        let (dw, _) = gfx.medir(v.data, Estilo::Pequeno);
        let dx = r.direita() - 20.0 - dw;
        gfx.texto(v.data, Estilo::Pequeno, Ret::new(dx, r.y + 24.0, dw + 4.0, 18.0), Alinha::Esq, theme::TEXTO_SUAVE);
        let mut fim_titulo = dx - 12.0;
        if eh_atual {
            fim_titulo = theme::pilula_cor(gfx, dx - 12.0, r.y + 22.0, Alinha::Dir, "VERSÃO ATUAL", theme::VERDE, false).x - 12.0;
        }
        let tx = r.x + 20.0 + vw + 14.0;
        gfx.texto(v.titulo, Estilo::Forte, Ret::new(tx, r.y + 23.0, (fim_titulo - tx).max(10.0), 20.0), Alinha::Esq, theme::TEXTO_DIM);
        gfx.linha(r.x + 20.0, r.y + 56.0, r.direita() - 20.0, r.y + 56.0, theme::LINHA, 1.0);
        let mut y = r.y + 68.0;
        for (it, a) in v.itens.iter().zip(&alturas) {
            theme::selo(gfx, r.x + 20.0, y + 1.0, it.tag.rotulo(), cor_da_tag(it.tag));
            gfx.paragrafo(it.texto, Estilo::Corpo, Ret::new(r.x + 20.0 + coluna, y, tw, a + 2.0), theme::TEXTO);
            y += a + 12.0;
        }
        l.y += h + 16.0;
    }
}

/// Os créditos: o projeto, quem fez, o que fez e a licença.
const CREDITOS: [(&str, &str, &str, &str); 5] = [
    ("VIctory", "Marvisak e contribuidores", "A camada de compatibilidade original: a base de tudo.", "GPL-3.0-or-later"),
    (
        "LARP",
        "gamingwithhomie e contribuidores",
        "O motor (larp.exe) que roda o jogo, com o menu F10 e as opções que o launcher controla.",
        "GPL-3.0-or-later",
    ),
    (
        "Darner",
        "tyr0nsur e contribuidores",
        "DualSense, ícones dos botões, nv-profile, HDR10, exposição, correções para AMD e o menu F10 em abas.",
        "GPL-3.0-or-later",
    ),
    ("XCL", "ivall e contribuidores", "Referência de comportamento.", "GPL-2.0-only"),
    (
        "AconteseNvidia",
        "baianoleek & badDevelopper",
        "Este launcher: o visual Leonida, o assistente, o Performance Center e os pacotes assinados.",
        "GPL-3.0-or-later",
    ),
];

/// O Sobre: a marca, a licença GPL-3.0-or-later e os créditos completos.
fn sobre(l: &mut L) {
    let gfx = l.gfx;
    let repo = format!("https://github.com/{}", crate::atualizar::REPO);

    // A marca.
    let r = Ret::new(l.x, l.y, l.w, 140.0);
    theme::painel(gfx, r, 16.0);
    gfx.brilho("sobre_brilho", theme::ROSA, r.x + 70.0, r.y + 70.0, 90.0, 0.22);
    gfx.logo_marca(Ret::new(r.x + 22.0, r.y + 22.0, 96.0, 96.0));
    let tx = r.x + 140.0;
    let (aw, _) = gfx.texto("ACONTESE", Estilo::Titulo, Ret::new(tx, r.y + 18.0, 240.0, 40.0), Alinha::Esq, theme::TEXTO);
    let nx = tx + aw + 10.0;
    gfx.texto_degrade("NVIDIA", Estilo::Titulo, Ret::new(nx, r.y + 18.0, 180.0, 40.0), Alinha::Esq, "sobre_nvidia", &theme::DEGRADE_NVIDIA, (nx, r.y + 18.0), (nx + 110.0, r.y + 50.0));
    gfx.texto(
        &format!("Versão {} · launcher nativo Win32 + Direct2D para o motor LARP", crate::atualizar::versao_atual()),
        Estilo::Corpo,
        Ret::new(tx, r.y + 58.0, (r.direita() - tx - 20.0).max(10.0), 20.0),
        Alinha::Esq,
        theme::TEXTO_DIM,
    );
    let largura = |t: &str| gfx.medir(t, Estilo::Botao).0 + 56.0;
    let b1 = Ret::new(tx, r.y + 90.0, largura("Repositório no GitHub"), 34.0);
    botao(gfx, l.est, l.alvos, b1, ic::ABRIR, "Repositório no GitHub", EstiloBotao::Destaque, Acao::AbrirLink(repo.clone()), false);
    let b2 = Ret::new(b1.direita() + 10.0, b1.y, largura("Ver changelog"), 34.0);
    botao(gfx, l.est, l.alvos, b2, ic::ESTRELA, "Ver changelog", EstiloBotao::Secundario, Acao::AbaSub(Pagina::Sistema, SUB_CHANGELOG), false);
    l.y += r.h + 16.0;

    // A licença.
    let licenca = "O AconteseNvidia é software livre sob a GPL-3.0-or-later: você pode usar, estudar, modificar e \
                   redistribuir, desde que as versões modificadas continuem com o código aberto sob a mesma licença. \
                   Ele vem sem garantia de nenhum tipo.";
    let tw = l.w - 36.0;
    let alt = gfx.altura_paragrafo(licenca, Estilo::Corpo, tw);
    let r = Ret::new(l.x, l.y, l.w, 44.0 + alt + 60.0);
    theme::painel(gfx, r, 16.0);
    theme::titulo_secao(gfx, r.x + 18.0, r.y + 16.0, r.w - 36.0, ic::ESCUDO, "Licença");
    gfx.paragrafo(licenca, Estilo::Corpo, Ret::new(r.x + 18.0, r.y + 44.0, tw, alt + 2.0), theme::TEXTO_DIM);
    let b = Ret::new(r.x + 18.0, r.y + 44.0 + alt + 14.0, largura("Ler a licença"), 34.0);
    botao(gfx, l.est, l.alvos, b, ic::ARQUIVO, "Ler a licença", EstiloBotao::Secundario, Acao::AbrirLink(format!("{repo}/blob/main/LICENSE")), false);
    l.y += r.h + 16.0;

    // Os créditos.
    let col = (l.w * 0.24).clamp(150.0, 230.0);
    let dw = (l.w - 36.0 - col - 12.0).max(120.0);
    let alturas: Vec<f32> = CREDITOS.iter().map(|c| (20.0 + gfx.altura_paragrafo(c.2, Estilo::Pequeno, dw)).max(46.0)).collect();
    let r = Ret::new(l.x, l.y, l.w, 46.0 + alturas.iter().map(|a| a + 16.0).sum::<f32>());
    theme::painel(gfx, r, 16.0);
    theme::titulo_secao(gfx, r.x + 18.0, r.y + 16.0, r.w - 36.0, ic::ESTRELA, "Créditos");
    let mut y = r.y + 50.0;
    for (i, ((nome, quem, oque, lic), a)) in CREDITOS.iter().zip(&alturas).enumerate() {
        if i > 0 {
            gfx.linha(r.x + 18.0, y - 8.0, r.direita() - 18.0, y - 8.0, theme::LINHA, 1.0);
        }
        gfx.texto(nome, Estilo::Forte, Ret::new(r.x + 18.0, y, col, 20.0), Alinha::Esq, theme::TEXTO);
        let cor_lic = if lic.starts_with("GPL-3") { theme::VERDE } else { theme::AMARELO };
        theme::etiqueta(gfx, r.x + 18.0, y + 32.0, lic, cor_lic);
        let dx = r.x + 18.0 + col + 12.0;
        gfx.texto(quem, Estilo::FortePequeno, Ret::new(dx, y + 1.0, dw, 18.0), Alinha::Esq, theme::TEXTO_DIM);
        gfx.paragrafo(oque, Estilo::Pequeno, Ret::new(dx, y + 20.0, dw, a - 18.0), theme::TEXTO_SUAVE);
        y += a + 16.0;
    }
    l.y += r.h + 16.0;

    // O aviso de sempre: nada do jogo vem no launcher.
    let aviso = "Este launcher não contém arquivos, código nem arte do jogo: a imagem de fundo vem da sua própria cópia. \
                 Não é afiliado nem endossado pelo desenvolvedor ou pela distribuidora do jogo. NVIDIA, GeForce e DLSS \
                 são marcas da NVIDIA Corporation.";
    let alt = gfx.altura_paragrafo(aviso, Estilo::Pequeno, l.w - 8.0);
    gfx.paragrafo(aviso, Estilo::Pequeno, Ret::new(l.x + 4.0, l.y, l.w - 8.0, alt + 2.0), theme::TEXTO_SUAVE);
    l.y += alt + 12.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escala_do_fps_usa_guias_de_30_ate_90_e_folga_acima() {
        assert_eq!(escala_fps(0.0), (90.0, [0.0, 30.0, 60.0, 90.0]));
        assert_eq!(escala_fps(90.0), (90.0, [0.0, 30.0, 60.0, 90.0]));
        assert_eq!(escala_fps(100.0), (120.0, [0.0, 40.0, 80.0, 120.0]));
        for maior in [91.0, 144.0, 165.0, 240.0, 600.0] {
            let (teto, guias) = escala_fps(maior);
            assert!(teto >= maior * 1.05 && teto % 30.0 == 0.0 && guias[3] == teto, "{maior}: teto {teto}");
        }
    }

    #[test]
    fn cada_perfil_do_inicio_tem_identidade_propria() {
        let v: Vec<VisualPerfil> = PERFIS_INICIO.into_iter().map(visual_perfil).collect();
        let nomes: Vec<&str> = v.iter().map(|p| p.nome).collect();
        assert_eq!(nomes, ["Leve", "Equilibrado", "Qualidade", "Máximo FPS"]);
        let pilulas: Vec<&str> = v.iter().map(|p| p.pilula).collect();
        assert_eq!(pilulas, ["8 GB VRAM", "12 GB VRAM", "16 GB+ VRAM", "Sem Frame Gen"]);
        // Cada degradê do cartão ativo tem nome próprio (o cache de pincéis é por nome) e só a Qualidade brilha.
        for (i, a) in v.iter().enumerate() {
            assert!(v.iter().skip(i + 1).all(|b| b.degrade != a.degrade && b.icone != a.icone));
            assert_eq!(a.halo, a.nome == "Qualidade");
        }
    }

    #[test]
    fn tamanho_do_cache_em_mb_ou_gb() {
        assert_eq!(tamanho_cache(0), "");
        assert_eq!(tamanho_cache(512), "512 MB");
        assert_eq!(tamanho_cache(1536), "1,5 GB");
    }
}
