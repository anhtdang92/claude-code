//! Assistente de primeiros passos (5 etapas), no mesmo visual do launcher:
//! 1. Pasta do jogo (e migração dos saves da v1.0)
//! 2. Perfil do PC
//! 3. Corrigir tudo (motor, placa de vídeo, DLSS e Agility SDK)
//! 4. Preparar os shaders
//! 5. Pronto para jogar

use crate::hardware::{GpuVendor, ShaderHeapStatus};
use crate::profiles::Perfil;

use super::gfx::{Alinha, Cor, Enquadra, Estilo, Gfx, Ret};
use super::theme::{self, EstiloBotao, NivelSaude, ic};
use super::{Acao, Alvo, Estado};

const ETAPAS: [&str; 5] = ["Pasta do jogo", "Perfil do PC", "Corrigir tudo", "Shaders", "Pronto!"];

pub fn desenhar(gfx: &Gfx, janela: Ret, area: Ret, est: &Estado, alvos: &mut Vec<Alvo>) {
    let x = area.x + 36.0;
    let w = (area.w - 72.0).clamp(320.0, 1100.0);
    let mut y = area.y + 52.0;
    let etapa = est.wizard_etapa.clamp(1, 5);

    gfx.texto("PRIMEIROS PASSOS", Estilo::Titulo, Ret::new(x, y, w, 40.0), Alinha::Esq, theme::TEXTO);
    gfx.texto(
        "Cinco etapas rápidas e o jogo fica pronto para abrir com um clique.",
        Estilo::Corpo,
        Ret::new(x, y + 42.0, w, 20.0),
        Alinha::Esq,
        theme::TEXTO_DIM,
    );
    y += 84.0;

    y = stepper(gfx, x, y, w, etapa, est, alvos) + 20.0;

    // O cartão da etapa, sobre o fundo de vidro.
    let rodape = 62.0;
    let c = Ret::new(x, y, w, (area.baixo() - y - rodape - 24.0).max(220.0));
    theme::painel_vidro(gfx, janela, c, 18.0, Enquadra::Centro);
    let ix = c.x + 26.0;
    let iw = (c.w - 52.0).max(200.0);
    let iy = c.y + 22.0;
    match etapa {
        1 => etapa_pasta(gfx, ix, iy, iw, est, alvos),
        2 => etapa_perfil(gfx, ix, iy, iw, est, alvos),
        3 => etapa_componentes(gfx, ix, iy, iw, est, alvos),
        4 => etapa_shaders(gfx, ix, iy, iw, est, alvos),
        _ => etapa_pronto(gfx, ix, iy, iw, est, alvos),
    }

    // Navegação: Pular à esquerda; Voltar e Próximo à direita.
    let fy = c.baixo() + 18.0;
    botao(gfx, est, alvos, Ret::new(x, fy, 168.0, 40.0), ic::CANCELAR, "Pular assistente", EstiloBotao::Fantasma, Acao::WizardPular, false);
    let (prox_w, prox_texto, prox_icone, prox_acao, prox_desab) = if etapa < 5 {
        (150.0, "Próximo", ic::AVANCAR, Acao::WizardPasso(etapa + 1), false)
    } else {
        (210.0, "Concluir e jogar", ic::PLAY, Acao::WizardConcluir(true), !est.foto.pasta_ok || !est.foto.motor_ok)
    };
    let rp = Ret::new(x + w - prox_w, fy, prox_w, 40.0);
    botao(gfx, est, alvos, rp, prox_icone, prox_texto, EstiloBotao::Principal, prox_acao, prox_desab);
    if etapa > 1 {
        let rv = Ret::new(rp.x - 12.0 - 130.0, fy, 130.0, 40.0);
        botao(gfx, est, alvos, rv, ic::VOLTAR, "Voltar", EstiloBotao::Secundario, Acao::WizardPasso(etapa - 1), false);
    }
}

/// Os 5 círculos numerados ligados por uma linha; dá para pular direto para qualquer etapa.
fn stepper(gfx: &Gfx, x: f32, y: f32, w: f32, etapa: u8, est: &Estado, alvos: &mut Vec<Alvo>) -> f32 {
    let passo = w / ETAPAS.len() as f32;
    let raio = 17.0;
    let cy = y + raio;
    // A linha de fundo e a parte já percorrida (em degradê).
    let x0 = x + passo / 2.0;
    let x1 = x + w - passo / 2.0;
    gfx.arredondado(Ret::new(x0, cy - 1.5, x1 - x0, 3.0), 1.5, Cor(1.0, 1.0, 1.0, 0.1));
    let feito = (etapa as f32 - 1.0) / (ETAPAS.len() as f32 - 1.0);
    if feito > 0.0 {
        let rr = Ret::new(x0, cy - 1.5, (x1 - x0) * feito, 3.0);
        gfx.degrade("passos_linha", &theme::POR_DO_SOL, rr, 1.5, (x0, cy), (x1, cy));
    }
    for (i, nome) in ETAPAS.iter().enumerate() {
        let n = i as u8 + 1;
        let cx = x + passo * (i as f32 + 0.5);
        let alvo = Ret::new(cx - passo / 2.0 + 4.0, y - 4.0, passo - 8.0, raio * 2.0 + 34.0);
        let hover = est.hover_em(&alvo);
        let circ = Ret::new(cx - raio, cy - raio, raio * 2.0, raio * 2.0);
        // Base opaca: a linha que liga as etapas não aparece através dos círculos.
        gfx.arredondado(circ, raio, theme::FUNDO);
        if n == etapa {
            gfx.brilho("passo_brilho", theme::ROSA, cx, cy, raio * 2.2, 0.35);
            gfx.degrade("passo_atual", &theme::POR_DO_SOL, circ, raio, (circ.x, circ.y), (circ.direita(), circ.baixo()));
            gfx.texto_meio(&n.to_string(), Estilo::Forte, circ, Alinha::Centro, theme::ESCURO);
        } else if n < etapa {
            gfx.arredondado(circ, raio, theme::VERDE.a(0.18));
            gfx.anel(cx, cy, raio - 0.5, theme::VERDE.a(0.8), 1.2);
            gfx.texto_meio(ic::OK, Estilo::IconeP, circ, Alinha::Centro, theme::VERDE);
        } else {
            gfx.arredondado(circ, raio, theme::FUNDO.a(if hover { 0.95 } else { 0.8 }));
            gfx.anel(cx, cy, raio - 0.5, if hover { theme::BORDA_FORTE } else { theme::BORDA }, 1.2);
            gfx.texto_meio(&n.to_string(), Estilo::Forte, circ, Alinha::Centro, theme::TEXTO_SUAVE);
        }
        let cor = if n == etapa {
            theme::TEXTO
        } else if hover {
            theme::TEXTO_DIM
        } else {
            theme::TEXTO_SUAVE
        };
        let estilo = if n == etapa { Estilo::FortePequeno } else { Estilo::Pequeno };
        gfx.texto(nome, estilo, Ret::new(cx - passo / 2.0, cy + raio + 8.0, passo, 18.0), Alinha::Centro, cor);
        if est.focado_em(&alvo) {
            theme::foco(gfx, alvo, 12.0);
        }
        alvos.push(Alvo { r: alvo, acao: Acao::WizardPasso(n), focavel: true });
    }
    y + raio * 2.0 + 28.0
}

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

/// O título da etapa e uma frase explicando o porquê.
fn cabecalho(gfx: &Gfx, x: f32, y: f32, w: f32, titulo: &str, texto: &str) -> f32 {
    gfx.texto(titulo, Estilo::Sub, Ret::new(x, y, w, 24.0), Alinha::Esq, theme::TEXTO);
    let h = gfx.paragrafo(texto, Estilo::Corpo, Ret::new(x, y + 30.0, w, 60.0), theme::TEXTO_DIM);
    y + 30.0 + h + 18.0
}

/// Uma linha de situação com um botão opcional à direita.
#[allow(clippy::too_many_arguments)]
fn item(gfx: &Gfx, est: &Estado, alvos: &mut Vec<Alvo>, x: f32, y: f32, w: f32, nivel: NivelSaude, texto: &str, botao_txt: Option<(&str, Acao)>) -> f32 {
    let r = Ret::new(x, y, w, 46.0);
    gfx.arredondado(r, 12.0, Cor(1.0, 1.0, 1.0, 0.035));
    gfx.contorno(r, 12.0, theme::BORDA, 1.0);
    let bw = botao_txt.as_ref().map_or(0.0, |(t, _)| gfx.medir(t, Estilo::Botao).0 + 34.0);
    theme::item_check(gfx, r.x + 14.0, r.centro_y() - 10.0, r.w - 28.0 - bw - 12.0, nivel, texto);
    if let Some((t, acao)) = botao_txt {
        let br = Ret::new(r.direita() - 8.0 - bw, r.y + 7.0, bw, 32.0);
        botao(gfx, est, alvos, br, "", t, EstiloBotao::Secundario, acao, est.ocupado());
    }
    y + 46.0 + 8.0
}

fn etapa_pasta(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(
        gfx,
        x,
        y,
        w,
        "Onde está o jogo?",
        "Aponte a pasta da sua cópia (Xbox Series 1.0.2.1): é a que tem o game_scarlett_master.exe e a pasta data\\.",
    );
    let nivel = if est.foto.pasta_ok { NivelSaude::Ok } else { NivelSaude::Erro };
    y = item(gfx, est, alvos, x, y, w, nivel, &est.foto.pasta_msg, None) + 6.0;

    botao(gfx, est, alvos, Ret::new(x, y, 210.0, 40.0), ic::SYNC, "Procurar sozinho", EstiloBotao::Principal, Acao::DetectarJogo, false);
    botao(gfx, est, alvos, Ret::new(x + 222.0, y, 200.0, 40.0), ic::PASTA, "Escolher pasta…", EstiloBotao::Secundario, Acao::EscolherJogo, false);
    y += 58.0;

    if let Some(s0) = est.foto.saves_legados.first() {
        let info = format!(
            "Achamos {} save(s) da v1.0 em {}. Dá para trazê-los para cá; uma cópia de segurança é feita antes.",
            s0.arquivos,
            s0.origem.display()
        );
        let h = gfx.paragrafo(&info, Estilo::Pequeno, Ret::new(x, y, w, 40.0), theme::AMARELO);
        botao(gfx, est, alvos, Ret::new(x, y + h + 10.0, 230.0, 36.0), ic::SALVAR, "Migrar os saves", EstiloBotao::Aviso, Acao::MigrarSaves(0), est.ocupado());
    } else {
        gfx.texto(
            "Dica: se você jogava na v1.0, os saves antigos aparecem aqui para migrar.",
            Estilo::Pequeno,
            Ret::new(x, y, w, 18.0),
            Alinha::Esq,
            theme::TEXTO_SUAVE,
        );
    }
}

fn etapa_perfil(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, alvos: &mut Vec<Alvo>) {
    let hw = &est.foto.hw;
    let pc = format!(
        "Seu PC: {} ({} GB de memória de vídeo) · {} GB de RAM · {} threads · {}. O perfil marcado é o ideal para ele; dá para mudar depois.",
        hw.gpu_nome,
        hw.vram_mb.div_ceil(1024),
        hw.ram_total_mb.div_ceil(1024),
        hw.cpu_threads,
        hw.os_label()
    );
    let mut y = cabecalho(gfx, x, y, w, "Escolha o perfil do seu PC", &pc);
    let rec = hw.perfil_recomendado();
    for p in Perfil::ALL {
        let r = Ret::new(x, y, w, 50.0);
        let ativo = est.cfg.perfil == p.id();
        let hover = est.hover_em(&r);
        if ativo {
            gfx.degrade("wiz_perfil", &[(0.0, theme::ROSA.a(0.24)), (1.0, theme::LARANJA.a(0.08))], r, 12.0, (r.x, r.y), (r.direita(), r.y));
            gfx.contorno(r, 12.0, theme::CORAL.a(0.7), 1.0);
        } else {
            gfx.arredondado(r, 12.0, Cor(1.0, 1.0, 1.0, if hover { 0.07 } else { 0.035 }));
            gfx.contorno(r, 12.0, if hover { theme::BORDA_FORTE } else { theme::BORDA }, 1.0);
        }
        if est.focado_em(&r) {
            theme::foco(gfx, r, 12.0);
        }
        // O "radio" à esquerda.
        let cx = r.x + 24.0;
        gfx.anel(cx, r.centro_y(), 8.0, if ativo { theme::CORAL } else { theme::BORDA_FORTE }, 1.5);
        if ativo {
            gfx.circulo(cx, r.centro_y(), 4.0, theme::CORAL);
        }
        let (tw, _) = gfx.texto_meio(p.titulo(), Estilo::Forte, Ret::new(r.x + 44.0, r.y, r.w * 0.4, r.h), Alinha::Esq, theme::TEXTO);
        if p.id() == rec {
            theme::etiqueta(gfx, r.x + 44.0 + tw + 10.0, r.centro_y(), "RECOMENDADO", theme::LARANJA);
        }
        // A descrição quebra em até duas linhas em vez de ser cortada.
        let dx = r.x + r.w * 0.42;
        let dw = r.direita() - dx - 16.0;
        let alt = gfx.altura_paragrafo(p.descricao(), Estilo::Pequeno, dw).min(r.h - 8.0);
        gfx.paragrafo(p.descricao(), Estilo::Pequeno, Ret::new(dx, r.centro_y() - alt / 2.0, dw, alt + 2.0), theme::TEXTO_DIM);
        alvos.push(Alvo { r, acao: Acao::AplicarPerfil(p), focavel: true });
        y += 56.0;
    }
}

fn etapa_componentes(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(
        gfx,
        x,
        y,
        w,
        "Corrigir tudo com um clique",
        "Baixa só arquivos oficiais e assinados (motor, DLSS e, no Windows 10, o Agility SDK) e ajusta a placa de vídeo para evitar a queda 0x887A0005.",
    );
    botao(gfx, est, alvos, Ret::new(x, y, 220.0, 42.0), ic::ESCUDO, "Corrigir tudo", EstiloBotao::Principal, Acao::CorrigirTudo, est.ocupado());
    gfx.texto_meio(
        "Ou resolva um item de cada vez:",
        Estilo::Pequeno,
        Ret::new(x + 236.0, y, w - 236.0, 42.0),
        Alinha::Esq,
        theme::TEXTO_SUAVE,
    );
    y += 58.0;

    let f = &est.foto;
    if f.motor_ok {
        y = item(gfx, est, alvos, x, y, w, NivelSaude::Ok, "Motor do jogo (larp.exe) instalado", None);
    } else {
        y = item(gfx, est, alvos, x, y, w, NivelSaude::Erro, "Motor do jogo (larp.exe) não encontrado", Some(("Baixar motor", Acao::BaixarMotor)));
    }
    if f.hw.vendor == GpuVendor::Nvidia {
        let rec_mb = f.hw.heap_recomendado_mb();
        y = match f.hw.shader_heap {
            ShaderHeapStatus::Configurado(mb) => item(gfx, est, alvos, x, y, w, NivelSaude::Ok, &format!("Placa de vídeo ajustada (shader heap de {mb} MiB)"), None),
            ShaderHeapStatus::PadraoDriver => {
                let t = format!("Placa de vídeo no padrão do driver: ajustar para {rec_mb} MiB (o Windows pede permissão)");
                item(gfx, est, alvos, x, y, w, NivelSaude::Erro, &t, Some(("Ajustar", Acao::AplicarNvProfile(rec_mb))))
            }
            ShaderHeapStatus::Desconhecido => {
                let t = format!("Ajuste da placa de vídeo não conferido: aplicar {rec_mb} MiB (o Windows pede permissão)");
                item(gfx, est, alvos, x, y, w, NivelSaude::Aviso, &t, Some(("Ajustar", Acao::AplicarNvProfile(rec_mb))))
            }
        };
    }
    y = match &f.dlss_msg {
        Ok(_) => item(gfx, est, alvos, x, y, w, NivelSaude::Ok, "DLSS e Frame Gen oficiais da NVIDIA prontos", Some(("Baixar de novo", Acao::BaixarNvidia))),
        Err(_) => item(gfx, est, alvos, x, y, w, NivelSaude::Aviso, "DLSS e Frame Gen ainda não baixados", Some(("Baixar DLSS", Acao::BaixarNvidia))),
    };
    let _ = match (&f.agility_msg, f.hw.is_windows_10()) {
        (Ok(()), _) => item(gfx, est, alvos, x, y, w, NivelSaude::Ok, "Agility SDK da Microsoft instalado", None),
        (Err(_), true) => item(gfx, est, alvos, x, y, w, NivelSaude::Erro, "O Windows 10 precisa do Agility SDK da Microsoft", Some(("Baixar", Acao::BaixarAgility))),
        (Err(_), false) => item(gfx, est, alvos, x, y, w, NivelSaude::Ok, "Agility SDK: o Windows 11 já traz o necessário", Some(("Baixar mesmo assim", Acao::BaixarAgility))),
    };
}

fn etapa_shaders(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(
        gfx,
        x,
        y,
        w,
        "Preparar os shaders (recomendado)",
        "Na primeira vez o jogo precisa traduzir os shaders do console para a sua placa. Fazendo isso agora (uns 6 minutos), as travadinhas somem quando você começar a jogar.",
    );
    let c = &est.foto.cache;
    let pronto = c.shaders_count > 100 || c.pipelines_count > 0;
    let texto = if pronto {
        let mut partes = Vec::new();
        if c.shaders_count > 0 {
            partes.push(format!("{} shaders", c.shaders_count));
        }
        if c.pipelines_count > 0 {
            partes.push(format!("{} arquivo(s) de pipeline", c.pipelines_count));
        }
        format!("Prontos: {} ({} MB no cache)", partes.join(" e "), c.size_mb)
    } else {
        "Ainda não preparados".to_owned()
    };
    y = item(gfx, est, alvos, x, y, w, if pronto { NivelSaude::Ok } else { NivelSaude::Aviso }, &texto, None) + 6.0;
    let desab = !est.foto.pasta_ok || !est.foto.motor_ok || est.ocupado();
    let rotulo = if pronto { "Preparar de novo" } else { "Preparar agora" };
    botao(gfx, est, alvos, Ret::new(x, y, 220.0, 42.0), ic::BAIXAR, rotulo, if pronto { EstiloBotao::Secundario } else { EstiloBotao::Principal }, Acao::PreloadShaders, desab);
    let aviso = if !est.foto.pasta_ok || !est.foto.motor_ok {
        "Conclua as etapas 1 e 3 antes."
    } else {
        "Se preferir pular, o launcher já limita as esperas por shader durante o jogo."
    };
    gfx.texto_meio(aviso, Estilo::Pequeno, Ret::new(x + 236.0, y, w - 236.0, 42.0), Alinha::Esq, theme::TEXTO_SUAVE);
}

fn etapa_pronto(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(gfx, x, y, w, "Tudo certo!", "Confira o resumo. Quando quiser, é só clicar em Concluir e jogar.");
    let f = &est.foto;
    let heap_ok = f.hw.vendor != GpuVendor::Nvidia || matches!(f.hw.shader_heap, ShaderHeapStatus::Configurado(_));
    let shaders_ok = f.cache.shaders_count > 100 || f.cache.pipelines_count > 0;
    let perfil = format!(
        "Perfil {} · {} · {}",
        Perfil::from_id(&est.cfg.perfil).titulo_curto(),
        super::opcoes::rotulo_atual(&est.cfg, "resolution"),
        super::opcoes::rotulo_atual(&est.cfg, "frame_rate")
    );
    let itens: [(bool, &str); 5] = [
        (f.pasta_ok, if f.pasta_ok { "Jogo encontrado" } else { "Falta escolher a pasta do jogo" }),
        (f.motor_ok, if f.motor_ok { "Motor instalado" } else { "Falta baixar o motor" }),
        (heap_ok, if heap_ok { "Placa de vídeo pronta" } else { "Placa de vídeo sem o ajuste (etapa 3)" }),
        (shaders_ok, if shaders_ok { "Shaders preparados" } else { "Shaders não preparados (opcional)" }),
        (true, &perfil),
    ];
    for (ok, t) in itens {
        y = item(gfx, est, alvos, x, y, w, if ok { NivelSaude::Ok } else { NivelSaude::Aviso }, t, None);
    }
    y += 6.0;
    botao(gfx, est, alvos, Ret::new(x, y, 210.0, 38.0), ic::CASA, "Ir para o launcher", EstiloBotao::Secundario, Acao::WizardConcluir(false), false);
}
