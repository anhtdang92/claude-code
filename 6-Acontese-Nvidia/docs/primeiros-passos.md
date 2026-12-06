# Guia de Primeiros Passos — AconteseNvidia v1.1 (Motor LARP)

Bem-vindo! Este guia foi pensado para quem está configurando o **AconteseNvidia v1.1** pela primeira vez e quer deixar tudo pronto para **só apertar JOGAR** — sem dor de cabeça com pastas erradas, crashes `0x887A0005` ou travadinhas de compilação de shaders.

---

## 1. O que você precisa antes de começar
- **Sistema:** Windows 11 (recomendado, 24H2+ libera `GPU_UPLOAD` nativo) ou Windows 10 64-bit (1909+).
- **Placa de vídeo:** NVIDIA RTX (recomendado para DLSS / Frame Generation), AMD Radeon ou Intel Arc (suportadas com FSR 3.1 / MVFG).
- **Memória:** 16 GB de RAM mínimo (32 GB recomendado para `Series X`) + arquivo de paginação do Windows ativo.
- **Sua cópia legítima do jogo:** build **Xbox Series 1.0.2.1** (`game_scarlett_master.exe`), extraída em uma pasta no SSD NVMe. *(Nada do jogo acompanha o AconteseNvidia.)*

---

## 2. Onde colocar o AconteseNvidia (Pasta Portátil)
Extraia o conteúdo do pacote `AconteseNvidia-v1.1.0.zip` em uma pasta própria no seu SSD (ex.: `G:\GTA6\AconteseNvidia\`):

```text
SuaPasta\
├── AconteseNvidia.exe      ← Abra este arquivo!
├── AconteseNvidia.toml     ← Configurações portáteis (criado automaticamente)
└── engine\
    ├── larp.exe            ← Motor LARP
    └── shader-replace\     ← Shaders otimizados do motor
```

> **Dica:** Tudo fica portátil nessa pasta (`cache\`, `data\`, `logs\`). Você pode mover a pasta inteira depois sem perder saves nem shaders compilados.

---

## 3. Como identificar a Pasta Correta do Jogo (Erro mais comum!)
Muitas pessoas apontam a pasta errada (uma subpasta `data\` ou uma pasta mãe vazia) e acabam levando o erro **`+0x3e42541`** ao abrir.

A pasta correta é a **raiz** onde ficam **ambos** os itens abaixo:

```text
PastaDoJogo\
├── game_scarlett_master.exe          ← OBRIGATÓRIO
└── data\
    └── ttdb\
        └── graphics\
            └── ttdb_graphics.ttpf    ← OBRIGATÓRIO (evita erro +0x3e42541)
```

No launcher, clique em **Procurar Pasta do Jogo** (ou **Detectar Automaticamente**): o sinal só fica **Verde** quando `game_scarlett_master.exe` e `data\ttdb\graphics\ttdb_graphics.ttpf` são encontrados juntos.

---

## 4. Passo a Passo no Assistente de Primeiros Passos (Configuração Total)
Ao abrir o **AconteseNvidia.exe** pela primeira vez, siga as **5 etapas** do Assistente (em menos de 3 minutos tudo fica pronto):

### Etapa 1 — Pasta do Jogo & Migração de Saves
1. Clique em **Detectar Automaticamente** ou **Selecionar Pasta** e aponte para a pasta que contém `game_scarlett_master.exe`.
2. *(Opcional)* Se você já jogava na **v1.0** do AconteseNvidia / VIctory / Darner, clique em **Migrar Saves 1-Clique**: o launcher faz um backup automático e copia seus saves para `data\7952987A\`.

### Etapa 2 — Perfil Automático para o seu PC
O launcher detecta sua GPU, VRAM, RAM e versão do Windows e sugere o melhor perfil:

| Seu Hardware | Perfil Recomendado | Console / Orçamento |
|---|---|---|
| **8 GB VRAM / 16 GB RAM** | `8 GB VRAM / 16 GB RAM` | `Series S`, `1080p`, `stream_budget 2400 MB`, texturas `-1 nível`, FG desligado |
| **12 GB VRAM** | `12 GB VRAM (Equilibrado)` | `Series X`, `1080p–1440p`, `stream_budget 4096 MB`, DLSS/FSR Desempenho |
| **16 GB+ VRAM / 32 GB RAM** | `16 GB+ Series X (Qualidade)` | `Series X`, `1440p`, DLSS/FSR Qualidade, Frame Gen `2x` |
| **Foco em fluidez pura** | `Máximo FPS Nativo` | `Series S`, `1080p`, `60 FPS`, Reflex Boost, FG desligado |

### Etapa 3 — Corrigir Tudo Automaticamente (1 Clique)
Clique em **Corrigir Tudo Automaticamente** para o launcher configurar:
1. **NVIDIA Shader Heap (`1024` ou `2048 MiB`):** aplica `larp.exe nv-profile` com confirmação UAC do Windows. **Isto elimina os crashes `0x887A0005` (Device Removed).**
2. **NVIDIA Streamline / DLSS Oficiais:** baixa apenas os binários oficiais da NVIDIA (~35 MB) validando CRC32 e assinatura digital **NVIDIA Corporation**.
3. **Microsoft D3D12 Agility SDK (Windows 10 ou sistemas antigos):** baixa o `D3D12Core.dll` oficial da Microsoft validando assinatura **Microsoft Corporation**.

### Etapa 4 — O que são Shaders e Pipelines (Pré-carregamento)
- O jogo foi compilado para Xbox (DXIL/GCN). O motor LARP traduz esses shaders para a sua placa de vídeo em dois níveis:
  1. **Tradução de Shaders (`cache\shaders\`):** converte o código de console para DXIL de PC (rápido, leva ~1–3 min na 1ª vez).
  2. **Pipelines da Placa (`cache\pipelines\`):** o driver da NVIDIA/AMD compila cada combinação para a sua GPU.
- Clique em **Pré-carregar Shaders Agora** (executa `LARP_PRELOAD=1` com barra de progresso em tempo real).
- **Quanto tempo demora?** Na primeira vez pode levar alguns minutos dependendo da sua CPU. Depois disso, o cache fica salvo e as próximas aberturas entram **direto sem engasgos**!
- *(Extra)* O perfil padrão já deixa `LARP_PIPELINE_WAIT_MS = 8` ativo para evitar travadas longas caso encontre uma pipeline nova durante o gameplay.

### Etapa 5 — Tudo Pronto! Só Apertar JOGAR
Confira o semáforo **Verde (Tudo Pronto)** e clique em **JOGAR AGORA**.

---

## 5. Atalhos Úteis Dentro do Jogo
- **`F10`** — Abre/fecha o menu ao vivo do motor LARP (trocar DLSS/FSR, Frame Gen 2x–4x, Exposição, Qualidade).
- **`F9`** — Abre/fecha o painel de desempenho (FPS, 1% low, tempo de GPU, uso de VRAM por pool).
- **`F7`** — Alterna **Primeira Pessoa** (a pé e dirigindo).
- **`F4` / `F5` / `RB + Direcional Esquerda`** — Abre o **Indiano Mod** (quando ativado na aba *Mods* em builds locais com `LARP_INDIANO=1`).

---

## 6. Soluções Rápidas (Se Algo Der Errado)

| Sintoma / Código | Causa Comum | Como Resolver em 10 Segundos |
|---|---|---|
| Crash **`+0x3e42541`** ao abrir | Pasta do jogo incompleta ou errada | Aponte para a pasta com `game_scarlett_master.exe` **e** `data\ttdb\graphics\ttdb_graphics.ttpf` |
| Crash **`0x887A0005`** após alguns minutos | NVIDIA Shader Heap no padrão de 512 MiB | No launcher, clique em **Aplicar NVIDIA Shader Heap (`2048 MiB`)** e confirme o UAC |
| Travadinhas ao dirigir pela 1ª vez | Pipelines ainda não pré-compiladas | Rode **Pré-carregar Shaders** na aba Início e mantenha `LARP_PIPELINE_WAIT_MS = 8` |
| Controle DualSense / PS5 não funciona | Falta `SDL3.dll` em `engine\` | Coloque `SDL3.dll` oficial na pasta `engine\` ao lado de `larp.exe` |
| Crash no boot no **Windows 10** | Falta D3D12 Agility SDK oficial | Clique em **Corrigir Tudo Automaticamente** para instalar `engine\D3D12\D3D12Core.dll` |

> Precisa de ajuda? Na aba **Telemetria & Logs**, ative **Modo Diagnóstico DRED** se estiver investigando um crash, reproduza o problema e clique em **Exportar Pacote de Suporte** (`larp zip-logs` — remove seu nome de usuário automaticamente antes de compartilhar).
