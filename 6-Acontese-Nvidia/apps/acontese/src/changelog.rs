//! Notas do launcher, da versão mais recente para a mais antiga.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagMudanca {
    Novo,
    Melhoria,
    Correcao,
}

impl TagMudanca {
    pub fn rotulo(self) -> &'static str {
        match self {
            Self::Novo => "NOVO",
            Self::Melhoria => "MELHORIA",
            Self::Correcao => "CORREÇÃO",
        }
    }
}

#[derive(Debug)]
pub struct ItemMudanca {
    pub tag: TagMudanca,
    pub texto: &'static str,
}

#[derive(Debug)]
pub struct VersaoNotas {
    pub versao: &'static str,
    pub data: &'static str,
    pub titulo: &'static str,
    pub itens: &'static [ItemMudanca],
}

pub const HISTORICO: &[VersaoNotas] = &[
    VersaoNotas {
        versao: "v1.1.1",
        data: "06/12/2026",
        titulo: "Visual Leonida e menu F10 completo",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Visual Leonida e logo AN na janela, na barra lateral e nos atalhos." },
            ItemMudanca { tag: TagMudanca::Correcao, texto: "Todas as opções do menu F10 do LARP estão desbloqueadas." },
        ],
    },
    VersaoNotas {
        versao: "v1.1.0",
        data: "06/12/2026",
        titulo: "Motor LARP e telemetria ao vivo",
        itens: &[
            ItemMudanca { tag: TagMudanca::Melhoria, texto: "Motor atualizado para a base LARP v1.1.6+, com migração das configurações da v1.0." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Assistente de primeiros passos e monitor de FPS, memória e gargalos em tempo real." },
        ],
    },
    VersaoNotas {
        versao: "v1.0.1",
        data: "01/12/2026",
        titulo: "Launcher VIctory em repositório próprio",
        itens: &[
            ItemMudanca { tag: TagMudanca::Novo, texto: "Pacote portátil com o motor VIctory e atualizações assinadas." },
            ItemMudanca { tag: TagMudanca::Novo, texto: "Simulação de orçamento de memória para PCs com 8 GB de VRAM e 16 GB de RAM." },
        ],
    },
];

pub fn novidades_recentes() -> &'static VersaoNotas {
    &HISTORICO[0]
}
