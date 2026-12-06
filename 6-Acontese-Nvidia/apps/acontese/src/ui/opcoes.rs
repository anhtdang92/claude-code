//! As opções de múltipla escolha do launcher: a lista de valores de cada uma (como ficam no TOML e no LARP), o valor
//! atual, como trocar e o nome em português que aparece na tela.

use crate::config::Launcher;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrupoJogo {
    SombrasRt,
    AguaVol,
    Qualidade,
    TexturasLod,
}

#[derive(Clone, Copy, Debug)]
pub struct GameOpt {
    pub key: &'static str,
    pub grupo: GrupoJogo,
    pub titulo: &'static str,
    pub descricao: &'static str,
    pub valores: &'static [&'static str],
}

const QUAL_OPT: &[&str] = &["default", "low", "medium", "high", "ultra"];
const SW_OPT: &[&str] = &["default", "off", "on"];
const NIVEIS_0_3: &[&str] = &["default", "0", "1", "2", "3"];
const LOD_ESCALA_PADRAO: &[&str] = &["default", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"];

pub const GAME_OPTS: &[GameOpt] = &[
    // Iluminação, Sombras e Ray Tracing
    GameOpt { key: "global_illumination_quality", grupo: GrupoJogo::SombrasRt, titulo: "Iluminação global", descricao: "Qualidade da iluminação global", valores: QUAL_OPT },
    GameOpt { key: "lighting_quality", grupo: GrupoJogo::SombrasRt, titulo: "Qualidade das luzes", descricao: "Qualidade geral da iluminação", valores: QUAL_OPT },
    GameOpt { key: "directional_shadow_quality", grupo: GrupoJogo::SombrasRt, titulo: "Sombras do sol", descricao: "Qualidade das sombras direcionais do sol", valores: QUAL_OPT },
    GameOpt { key: "local_shadow_quality", grupo: GrupoJogo::SombrasRt, titulo: "Sombras de luzes locais", descricao: "Sombras de postes, faróis e lâmpadas", valores: QUAL_OPT },
    GameOpt { key: "shadow_soft_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Sombras suaves", descricao: "Suavização das bordas das sombras", valores: QUAL_OPT },
    GameOpt { key: "reflection_quality", grupo: GrupoJogo::SombrasRt, titulo: "Reflexos", descricao: "Qualidade geral dos reflexos", valores: QUAL_OPT },
    GameOpt { key: "mirror_quality", grupo: GrupoJogo::SombrasRt, titulo: "Reflexos em espelhos", descricao: "Qualidade dos reflexos de espelhos", valores: QUAL_OPT },
    GameOpt { key: "rt_directional_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Sombras do sol com Ray Tracing", descricao: "Sombras solares por traçado de raios", valores: QUAL_OPT },
    GameOpt { key: "rt_local_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Luzes locais com Ray Tracing", descricao: "Sombras locais por traçado de raios", valores: QUAL_OPT },
    GameOpt { key: "rt_lod_light_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Ray Tracing em luzes distantes", descricao: "Sombras RT para luzes longe da câmera", valores: SW_OPT },
    GameOpt { key: "rt_dynamic_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Ray Tracing em objetos móveis", descricao: "Sombras RT de carros e personagens", valores: SW_OPT },
    GameOpt { key: "bvh_quality", grupo: GrupoJogo::SombrasRt, titulo: "Estrutura de Ray Tracing (BVH)", descricao: "Detalhe da geometria usada pelo Ray Tracing", valores: QUAL_OPT },
    GameOpt { key: "directional_screen_space_shadow_quality", grupo: GrupoJogo::SombrasRt, titulo: "Sombras solares em tela", descricao: "Sombras em screen-space do sol", valores: NIVEIS_0_3 },
    GameOpt { key: "shadow_alpha_shadow_quality", grupo: GrupoJogo::SombrasRt, titulo: "Sombras de transparências", descricao: "Sombras de folhas, cercas e tecidos", valores: QUAL_OPT },
    GameOpt { key: "shadow_alpha_tinted_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Sombras coloridas", descricao: "Tingimento de sombras em superfícies translúcidas", valores: SW_OPT },
    GameOpt { key: "shadow_grass_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Sombras na grama", descricao: "Qualidade das sombras da vegetação", valores: QUAL_OPT },
    GameOpt { key: "shadow_long_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Sombras longas", descricao: "Projeção de sombras ao amanhecer e pôr do sol", valores: SW_OPT },
    GameOpt { key: "shadow_particle_shadows", grupo: GrupoJogo::SombrasRt, titulo: "Sombras de partículas", descricao: "Sombras projetadas por fumaça e efeitos", valores: SW_OPT },
    GameOpt { key: "world_height_shadow_quality", grupo: GrupoJogo::SombrasRt, titulo: "Sombras de relevo distante", descricao: "Sombras pelo mapa de altura do cenário", valores: NIVEIS_0_3 },
    GameOpt { key: "ssro_sample_count", grupo: GrupoJogo::SombrasRt, titulo: "Amostras de reflexo/oclusão em tela", descricao: "Mais amostras reduz ruído e pesa na GPU", valores: &["default", "1", "2", "4", "8"] },

    // Água e Volumétricos
    GameOpt { key: "volumetrics_quality", grupo: GrupoJogo::AguaVol, titulo: "Qualidade de volumétricos", descricao: "Neblina, fumaça e feixes de luz no ar", valores: QUAL_OPT },
    GameOpt { key: "volumetrics_lighting_quality", grupo: GrupoJogo::AguaVol, titulo: "Iluminação dos volumétricos", descricao: "Qualidade da luz dentro da neblina", valores: QUAL_OPT },
    GameOpt { key: "volumetrics_raymarch_resolution_unclamped", grupo: GrupoJogo::AguaVol, titulo: "Volumétricos sem limite de resolução", descricao: "Traçado volumétrico na resolução completa", valores: SW_OPT },
    GameOpt { key: "water_quality", grupo: GrupoJogo::AguaVol, titulo: "Qualidade da água", descricao: "Qualidade geral de mares, lagos e piscinas", valores: QUAL_OPT },
    GameOpt { key: "water_lighting_quality", grupo: GrupoJogo::AguaVol, titulo: "Iluminação da água", descricao: "Luz e refração na água", valores: QUAL_OPT },
    GameOpt { key: "water_reflection_res_x", grupo: GrupoJogo::AguaVol, titulo: "Largura do reflexo na água", descricao: "Resolução horizontal dos reflexos da água", valores: &["default", "256", "512", "1024", "2048"] },
    GameOpt { key: "water_reflection_res_y", grupo: GrupoJogo::AguaVol, titulo: "Altura do reflexo na água", descricao: "Resolução vertical dos reflexos da água", valores: &["default", "128", "256", "512", "1024"] },
    GameOpt { key: "water_reflection_ssr", grupo: GrupoJogo::AguaVol, titulo: "Reflexo em tela na água (SSR)", descricao: "Reflexos em screen-space na água", valores: SW_OPT },
    GameOpt { key: "water_simulation_quality", grupo: GrupoJogo::AguaVol, titulo: "Simulação da água", descricao: "Física e dinâmica da água", valores: QUAL_OPT },
    GameOpt { key: "water_surface_wave_sim_quality", grupo: GrupoJogo::AguaVol, titulo: "Ondas na superfície da água", descricao: "Simulação das ondas e marolas", valores: QUAL_OPT },
    GameOpt { key: "water_tessellation_quality", grupo: GrupoJogo::AguaVol, titulo: "Tesselação da água", descricao: "Subdivisão geométrica das ondas", valores: QUAL_OPT },

    // Cenário, Efeitos e Desempenho
    GameOpt { key: "graphics_quality_preset", grupo: GrupoJogo::Qualidade, titulo: "Preset interno do jogo", descricao: "Índice de qualidade gráfica do título", valores: NIVEIS_0_3 },
    GameOpt { key: "desired_fps", grupo: GrupoJogo::Qualidade, titulo: "Meta interna de FPS", descricao: "Alvo interno guardado no bloco de opções", valores: &["default", "30", "40", "60"] },
    GameOpt { key: "particle_quality", grupo: GrupoJogo::Qualidade, titulo: "Partículas", descricao: "Qualidade de faíscas, fumaça e explosões", valores: QUAL_OPT },
    GameOpt { key: "subsurface_scatter_quality", grupo: GrupoJogo::Qualidade, titulo: "Dispersão em pele (SSS)", descricao: "Luz atravessando pele e superfícies orgânicas", valores: QUAL_OPT },
    GameOpt { key: "alpha_transmission", grupo: GrupoJogo::Qualidade, titulo: "Luz em folhas e tecidos", descricao: "Transmissão de luz em superfícies finas", valores: QUAL_OPT },
    GameOpt { key: "tessellation", grupo: GrupoJogo::Qualidade, titulo: "Tesselação do cenário", descricao: "Relevo geométrico detalhado", valores: QUAL_OPT },
    GameOpt { key: "tree_quality", grupo: GrupoJogo::Qualidade, titulo: "Árvores e folhagem", descricao: "Qualidade da vegetação arbórea", valores: QUAL_OPT },
    GameOpt { key: "tree_tessellation_enabled", grupo: GrupoJogo::Qualidade, titulo: "Tesselação de árvores", descricao: "Subdivisão geométrica em troncos e galhos", valores: SW_OPT },
    GameOpt { key: "deepsurface_quality", grupo: GrupoJogo::Qualidade, titulo: "Superfícies deformáveis", descricao: "Rastros na areia, lama e neve", valores: QUAL_OPT },
    GameOpt { key: "pom_quality", grupo: GrupoJogo::Qualidade, titulo: "Mapeamento de paralaxe (POM)", descricao: "Profundidade aparente em pisos e paredes", valores: QUAL_OPT },
    GameOpt { key: "decal_quality", grupo: GrupoJogo::Qualidade, titulo: "Marcas e decalques", descricao: "Marcas de tiro, pneus e sujeira", valores: QUAL_OPT },
    GameOpt { key: "damage_models_enabled", grupo: GrupoJogo::Qualidade, titulo: "Modelos de dano", descricao: "Deformação e dano em veículos e objetos", valores: SW_OPT },
    GameOpt { key: "fur_display_quality", grupo: GrupoJogo::Qualidade, titulo: "Qualidade de pelos", descricao: "Exibição de pelos em animais e roupas", valores: QUAL_OPT },
    GameOpt { key: "hair_simulation_quality", grupo: GrupoJogo::Qualidade, titulo: "Simulação de cabelo", descricao: "Movimento e física dos fios de cabelo", valores: QUAL_OPT },
    GameOpt { key: "hair_gpu_memory_budget", grupo: GrupoJogo::Qualidade, titulo: "Memória de cabelo na GPU", descricao: "Orçamento de VRAM para cabelos", valores: QUAL_OPT },
    GameOpt { key: "vehicle_hd_count", grupo: GrupoJogo::Qualidade, titulo: "Veículos em alta definição", descricao: "Quantos carros próximos mantêm detalhe máximo", valores: &["default", "0", "1", "2", "3", "4", "6", "8"] },
    GameOpt { key: "timecycle_quality", grupo: GrupoJogo::Qualidade, titulo: "Ciclo de dia e clima", descricao: "Qualidade dos efeitos de horário e atmosfera", valores: QUAL_OPT },
    GameOpt { key: "lens_flares_screen_res_div_exponent", grupo: GrupoJogo::Qualidade, titulo: "Divisão dos reflexos de lente", descricao: "Redução de resolução do lens flare (potência de 2)", valores: &["default", "0", "1", "2", "3", "4"] },
    GameOpt { key: "sharpen_intensity", grupo: GrupoJogo::Qualidade, titulo: "Nitidez avançada do jogo", descricao: "Intensidade do campo avançado de nitidez", valores: &["default", "0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"] },
    GameOpt { key: "map_msaa", grupo: GrupoJogo::Qualidade, titulo: "MSAA do mapa", descricao: "Suavização de bordas no mapa do jogo", valores: SW_OPT },
    GameOpt { key: "vrs_enabled", grupo: GrupoJogo::Qualidade, titulo: "Shading de taxa variável (VRS)", descricao: "Reduz custo de sombreamento fora do foco", valores: SW_OPT },
    GameOpt { key: "async_compute_enabled", grupo: GrupoJogo::Qualidade, titulo: "Compute assíncrono", descricao: "Permite fila de compute assíncrona do título", valores: SW_OPT },
    GameOpt { key: "transfer_queues_enabled", grupo: GrupoJogo::Qualidade, titulo: "Filas de transferência", descricao: "Permite filas de cópia dedicadas do título", valores: SW_OPT },

    // Texturas e Distância (LOD)
    GameOpt { key: "texture_quality", grupo: GrupoJogo::TexturasLod, titulo: "Qualidade interna das texturas", descricao: "Campo de qualidade de texturas do jogo", valores: QUAL_OPT },
    GameOpt { key: "texture_streaming_quality", grupo: GrupoJogo::TexturasLod, titulo: "Streaming de texturas", descricao: "Qualidade e prioridade de carregamento", valores: QUAL_OPT },
    GameOpt { key: "max_tex_upgrades_per_frame", grupo: GrupoJogo::TexturasLod, titulo: "Trocas de textura por quadro", descricao: "Quantas texturas melhoram por quadro no streamer", valores: &["default", "1", "2", "5", "10", "20", "40"] },
    GameOpt { key: "manual_mip_bias", grupo: GrupoJogo::TexturasLod, titulo: "Viés de nitidez de textura (MIP)", descricao: "Negativo deixa mais nítido; positivo suaviza", valores: &["default", "-2", "-1", "-0.5", "0", "0.5", "1"] },
    GameOpt { key: "decoration_resolution_shift", grupo: GrupoJogo::TexturasLod, titulo: "Redução de texturas de decoração", descricao: "Reduz em potências de 2 texturas decorativas", valores: NIVEIS_0_3 },
    GameOpt { key: "ped_max_texture_quality", grupo: GrupoJogo::TexturasLod, titulo: "Limite de textura em pessoas", descricao: "Qualidade máxima de texturas dos NPCs", valores: QUAL_OPT },
    GameOpt { key: "ped_prop_max_texture_quality", grupo: GrupoJogo::TexturasLod, titulo: "Limite de acessórios em pessoas", descricao: "Chapéus, bolsas e itens dos NPCs", valores: QUAL_OPT },
    GameOpt { key: "vehicle_max_texture_quality", grupo: GrupoJogo::TexturasLod, titulo: "Limite de textura em veículos", descricao: "Qualidade máxima de texturas de carros", valores: QUAL_OPT },
    GameOpt { key: "vehicle_lod_bias", grupo: GrupoJogo::TexturasLod, titulo: "Viés de detalhe de veículos", descricao: "Ajusta distância em que carros perdem detalhe", valores: &["default", "-1", "-0.5", "0", "0.5", "1"] },
    GameOpt { key: "lod_scale", grupo: GrupoJogo::TexturasLod, titulo: "Distância de detalhes (geral)", descricao: "Escala de distância de detalhe dos objetos", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "grass_lod", grupo: GrupoJogo::TexturasLod, titulo: "Distância da grama", descricao: "Escala de distância dos detalhes da grama", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "imposter_quality", grupo: GrupoJogo::TexturasLod, titulo: "Qualidade de imposters distantes", descricao: "Planos 2D para prédios e árvores ao longe", valores: QUAL_OPT },
    GameOpt { key: "small_cull_threshold", grupo: GrupoJogo::TexturasLod, titulo: "Corte de objetos pequenos", descricao: "Tamanho mínimo em tela para objetos aparecerem", valores: &["default", "0", "0.5", "1", "2", "4"] },
    GameOpt { key: "tex_lod_scale_global", grupo: GrupoJogo::TexturasLod, titulo: "Distância de texturas (todas)", descricao: "Escala global de LOD das texturas", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "tex_lod_scale_mat_high", grupo: GrupoJogo::TexturasLod, titulo: "Distância — materiais altos", descricao: "Escala de LOD de materiais de alta qualidade", valores: &["default", "0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"] },
    GameOpt { key: "tex_lod_scale_mat_med", grupo: GrupoJogo::TexturasLod, titulo: "Distância — materiais médios", descricao: "Escala de LOD de materiais médios", valores: &["default", "0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"] },
    GameOpt { key: "tex_lod_scale_mat_low", grupo: GrupoJogo::TexturasLod, titulo: "Distância — materiais baixos", descricao: "Escala de LOD de materiais simples", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "tex_lod_scale_buildings", grupo: GrupoJogo::TexturasLod, titulo: "Distância — prédios", descricao: "Escala de detalhe das construções", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "tex_lod_scale_objects", grupo: GrupoJogo::TexturasLod, titulo: "Distância — objetos", descricao: "Escala de detalhe de objetos do cenário", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "tex_lod_scale_hd", grupo: GrupoJogo::TexturasLod, titulo: "Distância — modelos HD", descricao: "Escala de detalhe de modelos em alta definição", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "tex_lod_scale_orphan_hd", grupo: GrupoJogo::TexturasLod, titulo: "Distância — modelos HD isolados", descricao: "Modelos HD sem pai na hierarquia", valores: LOD_ESCALA_PADRAO },
    GameOpt { key: "tex_lod_scale_lod", grupo: GrupoJogo::TexturasLod, titulo: "Distância — modelos distantes", descricao: "Escala de detalhe de nível distante (LOD)", valores: &["default", "0.5", "1", "1.5", "2", "3", "4", "8"] },
    GameOpt { key: "tex_lod_scale_slod1", grupo: GrupoJogo::TexturasLod, titulo: "Distância — horizonte nível 1", descricao: "Escala SLOD1 para objetos muito longe", valores: &["default", "1", "2", "3", "4", "6", "8", "16"] },
    GameOpt { key: "tex_lod_scale_slod2", grupo: GrupoJogo::TexturasLod, titulo: "Distância — horizonte nível 2", descricao: "Escala SLOD2 para objetos no horizonte", valores: &["default", "2", "4", "6", "8", "12", "16", "32"] },
    GameOpt { key: "tex_lod_scale_slod3", grupo: GrupoJogo::TexturasLod, titulo: "Distância — horizonte nível 3", descricao: "Escala SLOD3 para grandes massas distantes", valores: &["default", "4", "8", "12", "16", "24", "32", "64"] },
    GameOpt { key: "tex_lod_scale_slod4", grupo: GrupoJogo::TexturasLod, titulo: "Distância — horizonte nível 4", descricao: "Escala SLOD4 no limite do mapa", valores: &["default", "8", "16", "24", "32", "48", "64", "128"] },
];

const GAMMA_VALS: &[&str] = &[
    "default", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18",
    "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30",
];

pub fn game_opt(chave: &str) -> Option<&'static GameOpt> {
    GAME_OPTS.iter().find(|o| o.key == chave)
}

/// Os valores possíveis da opção `chave`, na ordem em que aparecem.
pub fn lista(chave: &str) -> &'static [&'static str] {
    match chave {
        "language" => &["pt-BR", "en", "es", "fr", "de", "pl", "tr", "zh-CN", "zh-TW", "default"],
        "console" => &["series-s", "series-x"],
        "resolution" => &["default", "1280x720", "1664x936", "1920x1080", "2560x1440", "3440x1440", "3840x2160"],
        "display_mode" => &["windowed", "borderless"],
        "frame_rate" => &["default", "30", "40", "60"],
        "sync_interval" => &["default", "1", "2", "3", "4"],
        "stream_budget" => &["default", "2000", "3000", "4000", "5000", "6000"],
        "card_budget" => &["default", "4096", "6144", "8192", "10240", "12288"],
        "upscaler" => &["default", "dlss", "fsr", "dittosr", "off"],
        "upscaler_mode" => &["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"],
        "scaling_mode" => &["default", "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"],
        "upscaler_sharpening" => &["default", "off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"],
        "taa" => &["default", "0", "1", "2"],
        "frame_generation" => &["off", "2x", "3x", "4x"],
        "frame_generator" => &["default", "dlss", "fsr", "mvfg", "ditto"],
        "fg_backend" => &["ngx", "streamline"],
        "reflex" => &["off", "on", "boost"],
        "texture_detail" => &["full", "1 level down", "2 levels down"],
        "pipeline_wait_ms" => &["0", "4", "8", "12", "16"],
        "exposure" => &["-2.0", "-1.5", "-1.0", "-0.75", "-0.5", "-0.25", "0", "0.25", "0.5", "0.75", "1.0", "1.5", "2.0"],
        "gamma" => GAMMA_VALS,
        "motion_blur" => SW_OPT,
        "motion_blur_limit" => &["default", "4", "8", "12", "16", "24", "32"],
        "motion_blur_scale" => &["default", "0.25", "0.5", "0.75", "1", "1.5", "2"],
        "hud_placement" => &["default", "centered", "screen edges"],
        "hud_scale" => &["default", "50%", "75%", "100%", "125%", "150%"],
        "hdr_paper_white" => &["80", "100", "120", "150", "200", "250", "300", "400", "500"],
        "hdr_max_nits" => &["0", "400", "600", "800", "1000", "1200", "1500", "2000"],
        "controls" => &["auto", "mnk", "pad"],
        "prompts" => &["auto", "keys", "xbox", "playstation"],
        "mouse_camera" => &["stick", "direct"],
        "mouse_sens" => &["0.25", "0.5", "0.75", "1", "1.25", "1.5", "2", "2.5", "3"],
        "vehicle_auto_center" => &["1", "auto", "0"],
        "ds_lightbar" => &["default", "38BDF8", "76B900", "FF0080", "off"],
        "skip_bink" => &["0", "1", "all"],
        "preload_threads" => &["low", "medium", "high", "max"],
        "sim_vram_mb" => &["0", "8192", "12288", "16384"],
        "menu_style" => &["new", "classic"],
        "menu_see" => &["0", "10", "20", "30", "40", "50", "60", "70", "80"],
        "menu_text" => &["small", "medium", "large", "xlarge"],
        other => game_opt(other).map_or(&[][..], |o| o.valores),
    }
}

/// As opções guardadas como número (o índice atual é o valor mais próximo da lista).
fn numerica(chave: &str) -> bool {
    matches!(
        chave,
        "pipeline_wait_ms" | "exposure" | "mouse_sens" | "sim_vram_mb" | "hdr_paper_white" | "hdr_max_nits"
    )
}

/// O valor atual da opção `chave`, como texto.
pub fn atual(cfg: &Launcher, chave: &str) -> String {
    match chave {
        "language" => cfg.language.clone(),
        "console" => cfg.console.clone(),
        "resolution" => cfg.resolution.clone(),
        "display_mode" => if cfg.display_mode == "windowed" { "windowed" } else { "borderless" }.to_owned(),
        "frame_rate" => cfg.frame_rate.clone(),
        "sync_interval" => cfg.sync_interval.clone(),
        "stream_budget" => cfg.stream_budget.clone(),
        "card_budget" => cfg.card_budget.clone(),
        "upscaler" => cfg.upscaler.clone(),
        "upscaler_mode" => cfg.upscaler_mode.clone(),
        "scaling_mode" => cfg.scaling_mode.clone(),
        "upscaler_sharpening" => cfg.upscaler_sharpening.clone(),
        "taa" => cfg.taa.clone(),
        "frame_generation" => cfg.frame_generation.clone(),
        "frame_generator" => cfg.frame_generator.clone(),
        "fg_backend" => cfg.fg_backend.clone(),
        "reflex" => cfg.reflex.clone(),
        "texture_detail" => cfg.texture_detail.clone(),
        "pipeline_wait_ms" => cfg.pipeline_wait_ms.to_string(),
        "exposure" => format!("{}", cfg.exposure),
        "gamma" => cfg.gamma.clone(),
        "motion_blur" => cfg.motion_blur.clone(),
        "motion_blur_limit" => cfg.motion_blur_limit.clone(),
        "motion_blur_scale" => cfg.motion_blur_scale.clone(),
        "hud_placement" => cfg.hud_placement.clone(),
        "hud_scale" => cfg.hud_scale.clone(),
        "hdr_paper_white" => cfg.hdr_paper_white.to_string(),
        "hdr_max_nits" => cfg.hdr_max_nits.to_string(),
        "controls" => cfg.controls.clone(),
        "prompts" => cfg.prompts.clone(),
        "mouse_camera" => cfg.mouse_camera.clone(),
        "mouse_sens" => format!("{}", cfg.mouse_sens),
        "vehicle_auto_center" => cfg.vehicle_auto_center.clone(),
        "ds_lightbar" => cfg.ds_lightbar.clone(),
        "skip_bink" => cfg.skip_bink.clone(),
        "preload_threads" => cfg.preload_threads.clone(),
        "sim_vram_mb" => cfg.sim_vram_mb.to_string(),
        "menu_style" => cfg.menu_style.clone(),
        "menu_see" => cfg.menu_see.clone(),
        "menu_text" => cfg.menu_text.clone(),
        other if game_opt(other).is_some() => cfg
            .game_extras
            .get(other)
            .cloned()
            .unwrap_or_else(|| "default".to_owned()),
        _ => String::new(),
    }
}

/// A posição do valor atual na lista (`None` se o valor não está nela).
pub fn indice(cfg: &Launcher, chave: &str) -> Option<usize> {
    let l = lista(chave);
    let v = atual(cfg, chave);
    if numerica(chave) {
        let x: f32 = v.parse().ok()?;
        return l
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.parse::<f32>().ok().map(|y| (i, (y - x).abs())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
    }
    l.iter().position(|s| *s == v)
}

/// Grava `valor` na opção `chave`.
pub fn definir(cfg: &mut Launcher, chave: &str, valor: &str) {
    let num = || valor.parse::<f32>().unwrap_or(0.0);
    match chave {
        "language" => cfg.language = valor.to_owned(),
        "console" => cfg.console = valor.to_owned(),
        "resolution" => cfg.resolution = valor.to_owned(),
        "display_mode" => cfg.display_mode = valor.to_owned(),
        "frame_rate" => cfg.frame_rate = valor.to_owned(),
        "sync_interval" => cfg.sync_interval = valor.to_owned(),
        "stream_budget" => cfg.stream_budget = valor.to_owned(),
        "card_budget" => cfg.card_budget = valor.to_owned(),
        "upscaler" => cfg.upscaler = valor.to_owned(),
        "upscaler_mode" => cfg.upscaler_mode = valor.to_owned(),
        "scaling_mode" => cfg.scaling_mode = valor.to_owned(),
        "upscaler_sharpening" => cfg.upscaler_sharpening = valor.to_owned(),
        "taa" => cfg.taa = valor.to_owned(),
        "frame_generation" => cfg.frame_generation = valor.to_owned(),
        "frame_generator" => cfg.frame_generator = valor.to_owned(),
        "fg_backend" => cfg.fg_backend = valor.to_owned(),
        "reflex" => cfg.reflex = valor.to_owned(),
        "texture_detail" => cfg.texture_detail = valor.to_owned(),
        "pipeline_wait_ms" => cfg.pipeline_wait_ms = num() as u32,
        "exposure" => cfg.exposure = num(),
        "gamma" => cfg.gamma = valor.to_owned(),
        "motion_blur" => cfg.motion_blur = valor.to_owned(),
        "motion_blur_limit" => cfg.motion_blur_limit = valor.to_owned(),
        "motion_blur_scale" => cfg.motion_blur_scale = valor.to_owned(),
        "hud_placement" => cfg.hud_placement = valor.to_owned(),
        "hud_scale" => cfg.hud_scale = valor.to_owned(),
        "hdr_paper_white" => cfg.hdr_paper_white = num() as u32,
        "hdr_max_nits" => cfg.hdr_max_nits = num() as u32,
        "controls" => cfg.controls = valor.to_owned(),
        "prompts" => cfg.prompts = valor.to_owned(),
        "mouse_camera" => cfg.mouse_camera = valor.to_owned(),
        "mouse_sens" => cfg.mouse_sens = num(),
        "vehicle_auto_center" => cfg.vehicle_auto_center = valor.to_owned(),
        "ds_lightbar" => cfg.ds_lightbar = valor.to_owned(),
        "skip_bink" => cfg.skip_bink = valor.to_owned(),
        "preload_threads" => cfg.preload_threads = valor.to_owned(),
        "sim_vram_mb" => cfg.sim_vram_mb = num() as u32,
        "menu_style" => cfg.menu_style = valor.to_owned(),
        "menu_see" => cfg.menu_see = valor.to_owned(),
        "menu_text" => cfg.menu_text = valor.to_owned(),
        other if game_opt(other).is_some() => {
            if valor == "default" || valor.trim().is_empty() {
                cfg.game_extras.remove(other);
            } else {
                cfg.game_extras.insert(other.to_owned(), valor.to_owned());
            }
        }
        _ => {}
    }
}

/// Anda `passo` posições na lista da opção (dando a volta nas pontas).
pub fn ciclar(cfg: &mut Launcher, chave: &str, passo: i32) {
    let l = lista(chave);
    if l.is_empty() {
        return;
    }
    let n = l.len() as i32;
    let novo = match indice(cfg, chave) {
        Some(i) => (i as i32 + passo).rem_euclid(n),
        None if passo >= 0 => 0,
        None => n - 1,
    };
    definir(cfg, chave, l[novo as usize]);
}

/// O nome em português do valor `valor` da opção `chave`.
pub fn rotulo(chave: &str, valor: &str) -> String {
    let geral = match valor {
        "default" => Some("Padrão"),
        "off" => Some("Desligado"),
        "on" => Some("Ligado"),
        "auto" => Some("Automático"),
        "low" => Some("Baixo"),
        "medium" => Some("Médio"),
        "high" => Some("Alto"),
        "ultra" => Some("Ultra"),
        _ => None,
    };
    let especifico = match (chave, valor) {
        ("language", "pt-BR") => Some("Português (BR)"),
        ("language", "en") => Some("English"),
        ("language", "es") => Some("Español"),
        ("language", "fr") => Some("Français"),
        ("language", "de") => Some("Deutsch"),
        ("language", "pl") => Some("Polski"),
        ("language", "tr") => Some("Türkçe"),
        ("language", "zh-CN") => Some("中文 (简体)"),
        ("language", "zh-TW") => Some("中文 (繁體)"),
        ("console", "series-s") => Some("Series S"),
        ("console", "series-x") => Some("Series X"),
        ("display_mode", "windowed") => Some("Janela"),
        ("display_mode", "borderless" | "fullscreen") => Some("Sem bordas"),
        ("upscaler" | "frame_generator", "dlss") => Some("DLSS"),
        ("upscaler" | "frame_generator", "fsr") => Some("FSR 3.1"),
        ("upscaler", "dittosr") => Some("DittoSR"),
        ("frame_generator", "mvfg") => Some("MVFG"),
        ("frame_generator", "ditto") => Some("Ditto"),
        ("upscaler_mode", "native") => Some("Nativo (DLAA)"),
        ("upscaler_mode", "ultra quality") => Some("Ultra qualidade"),
        ("upscaler_mode", "quality") => Some("Qualidade"),
        ("upscaler_mode", "balanced") => Some("Equilibrado"),
        ("upscaler_mode", "performance") => Some("Desempenho"),
        ("upscaler_mode", "ultra performance") => Some("Ultra desempenho"),
        ("taa", "0") => Some("Desligado"),
        ("taa", "1") => Some("Padrão (1)"),
        ("taa", "2") => Some("Alto (2)"),
        ("hud_placement", "centered") => Some("Centralizado"),
        ("hud_placement", "screen edges") => Some("Bordas da tela"),
        ("hdr_max_nits", "0") => Some("Automático"),
        ("fg_backend", "ngx") => Some("NGX (nativo)"),
        ("fg_backend", "streamline") => Some("Streamline"),
        ("reflex", "boost") => Some("Boost"),
        ("texture_detail", "full") => Some("Máximo"),
        ("texture_detail", "1 level down") => Some("Médio"),
        ("texture_detail", "2 levels down") => Some("Baixo"),
        ("controls", "mnk") => Some("Teclado e mouse"),
        ("controls", "pad") => Some("Controle"),
        ("prompts", "keys") => Some("Teclado"),
        ("prompts", "xbox") => Some("Xbox"),
        ("prompts", "playstation") => Some("PlayStation"),
        ("mouse_camera", "stick") => Some("Analógico"),
        ("mouse_camera", "direct") => Some("Direta 1:1"),
        ("vehicle_auto_center", "1") => Some("Ligado"),
        ("vehicle_auto_center", "0") => Some("Desligado"),
        ("ds_lightbar", "38BDF8") => Some("Azul"),
        ("ds_lightbar", "76B900") => Some("Verde"),
        ("ds_lightbar", "FF0080") => Some("Rosa"),
        ("skip_bink", "0") => Some("Não pular"),
        ("skip_bink", "1") => Some("Só logos"),
        ("skip_bink", "all") => Some("Todos"),
        ("preload_threads", "low") => Some("Baixo"),
        ("preload_threads", "medium") => Some("Médio"),
        ("preload_threads", "high") => Some("Alto"),
        ("preload_threads", "max") => Some("Máximo"),
        ("pipeline_wait_ms" | "sim_vram_mb", "0") => Some(if chave == "sim_vram_mb" { "Real" } else { "Desligado" }),
        ("menu_style", "new") => Some("Novo visual"),
        ("menu_style", "classic") => Some("Clássico"),
        ("menu_text", "small") => Some("Pequeno"),
        ("menu_text", "medium") => Some("Médio"),
        ("menu_text", "large") => Some("Grande"),
        ("menu_text", "xlarge") => Some("Muito grande"),
        _ => None,
    };
    if let Some(s) = especifico.or(geral) {
        return s.to_owned();
    }
    match chave {
        "resolution" => valor.replace('x', " × "),
        "stream_budget" | "card_budget" => format!("{valor} MB"),
        "frame_rate" => format!("{valor} FPS"),
        "upscaler_sharpening" => valor.parse::<f32>().map_or_else(|_| valor.to_owned(), |v| format!("{:.0}%", v * 100.0)),
        "pipeline_wait_ms" => format!("{valor} ms"),
        "exposure" => valor.parse::<f32>().map_or_else(|_| valor.to_owned(), |v| format!("{v:+.2} EV")),
        "gamma" => valor.parse::<f32>().map_or_else(|_| valor.to_owned(), |v| format!("{valor} ({:.1})", v * 0.0533 + 1.6)),
        "hdr_paper_white" | "hdr_max_nits" => format!("{valor} nits"),
        "mouse_sens" => valor.parse::<f32>().map_or_else(|_| valor.to_owned(), |v| format!("{v:.2}x")),
        "sim_vram_mb" => valor.parse::<f32>().map_or_else(|_| valor.to_owned(), |v| format!("{:.0} GB", v / 1024.0)),
        "menu_see" => format!("{valor}%"),
        _ => valor.to_owned(),
    }
}

/// O nome em português do valor atual.
pub fn rotulo_atual(cfg: &Launcher, chave: &str) -> String {
    rotulo(chave, &atual(cfg, chave))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ciclar_da_volta() {
        let mut c = Launcher::default();
        c.console = "series-x".to_owned();
        ciclar(&mut c, "console", 1);
        assert_eq!(c.console, "series-s");
        ciclar(&mut c, "console", -1);
        assert_eq!(c.console, "series-x");
    }

    #[test]
    fn numericas_pegam_o_mais_proximo() {
        let mut c = Launcher::default();
        c.mouse_sens = 1.3;
        assert_eq!(indice(&c, "mouse_sens"), Some(4));
        ciclar(&mut c, "mouse_sens", 1);
        assert!((c.mouse_sens - 1.5).abs() < 1e-6);
        c.pipeline_wait_ms = 8;
        ciclar(&mut c, "pipeline_wait_ms", -1);
        assert_eq!(c.pipeline_wait_ms, 4);
    }

    #[test]
    fn valor_fora_da_lista_vai_para_a_ponta() {
        let mut c = Launcher::default();
        c.resolution = "1234x567".to_owned();
        assert_eq!(indice(&c, "resolution"), None);
        ciclar(&mut c, "resolution", 1);
        assert_eq!(c.resolution, "default");
    }

    #[test]
    fn rotulos_em_portugues() {
        assert_eq!(rotulo("display_mode", "borderless"), "Sem bordas");
        assert_eq!(rotulo("frame_generation", "off"), "Desligado");
        assert_eq!(rotulo("resolution", "3440x1440"), "3440 × 1440");
        assert_eq!(rotulo("exposure", "0.25"), "+0.25 EV");
        assert_eq!(rotulo("upscaler_sharpening", "0.4"), "40%");
        assert_eq!(rotulo("sim_vram_mb", "0"), "Real");
        assert_eq!(rotulo("sim_vram_mb", "12288"), "12 GB");
        assert_eq!(rotulo("pipeline_wait_ms", "0"), "Desligado");
        assert_eq!(rotulo("shadow_soft_shadows", "high"), "Alto");
        assert_eq!(rotulo("menu_style", "new"), "Novo visual");
        assert_eq!(rotulo("vehicle_auto_center", "auto"), "Automático");
    }

    #[test]
    fn toda_opcao_tem_lista_e_valor() {
        let mut c = Launcher::default();
        for chave in [
            "language", "console", "resolution", "display_mode", "frame_rate", "sync_interval", "stream_budget",
            "card_budget", "upscaler", "upscaler_mode", "scaling_mode", "upscaler_sharpening", "taa",
            "frame_generation", "frame_generator", "fg_backend", "reflex", "texture_detail", "pipeline_wait_ms",
            "exposure", "gamma", "motion_blur", "motion_blur_limit", "motion_blur_scale", "hud_placement",
            "hud_scale", "hdr_paper_white", "hdr_max_nits", "controls", "prompts", "mouse_camera", "mouse_sens",
            "vehicle_auto_center", "ds_lightbar", "skip_bink", "preload_threads", "sim_vram_mb", "menu_style",
            "menu_see", "menu_text",
        ] {
            assert!(!lista(chave).is_empty(), "{chave}");
            assert!(!atual(&c, chave).is_empty(), "{chave}");
        }
        for opt in GAME_OPTS {
            assert_eq!(opt.valores[0], "default", "{}", opt.key);
            assert!(!lista(opt.key).is_empty(), "{}", opt.key);
            assert_eq!(atual(&c, opt.key), "default", "{}", opt.key);
            definir(&mut c, opt.key, opt.valores[1]);
            assert_eq!(atual(&c, opt.key), opt.valores[1], "{}", opt.key);
            definir(&mut c, opt.key, "default");
            assert!(!c.game_extras.contains_key(opt.key), "{}", opt.key);
        }
    }
}
