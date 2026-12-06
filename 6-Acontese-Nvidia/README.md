# AconteseNvidia v1.1.1 (Motor LARP + Launcher Definitivo)

Plataforma portátil de execução, ajuste de hardware e interface nativa em **Rust + Win32 + Direct2D** para rodar a **sua cópia** de **Grand Theft Auto VI (Xbox Series, 1.0.2.1)** no Windows sobre o motor **[LARP](https://github.com/gamingwithhomie/larp)** (`v1.1.6+`).

> **Política de conteúdo (Regra #1):** nenhum arquivo, ativo, executável, shader ou captura proprietária do jogo é incluído neste repositório ou nos pacotes de Release (`cargo xtask policy`). Você precisa da sua própria cópia do jogo.

---

## Como baixar e jogar

1. Baixe o **`AconteseNvidia-v1.1.1.zip`** em **[Releases](../../releases/latest)** e extraia **tudo** para uma pasta própria no seu SSD (não arraste arquivos direto da janela do Explorador para fora do zip).
   O pacote traz:
   - `AconteseNvidia.exe` — launcher nativo v1.1.1 (logo oficial **AN**, visual Leonida)
   - `engine\larp.exe` — motor LARP compilado com telemetria ao vivo (`LARP_TELEMETRY_JSONL`)
   - `engine\shader-replace\` — 239 shaders/layouts compilados (`heap-2097152`, `.views`, `.interface`)
   - `fundos\` — 3 wallpapers originais `1920×1080` em estética neon para rodízio no fundo
   - `docs\primeiros-passos.md` e `LEIA-ME.txt`
2. Abra o **`AconteseNvidia.exe`** e siga o **Assistente de Primeiros Passos (5 etapas)**:
   - Selecione a pasta do seu jogo (`game_scarlett_master.exe` + `data\ttdb\graphics\ttdb_graphics.ttpf`).
   - Escolha o perfil para o seu PC (*Leve 8 GB*, *Equilibrado 12 GB*, *Qualidade 16 GB+*, *Máximo FPS* ou *Personalizado*).
   - Clique em **Corrigir tudo** para configurar o NVIDIA Shader Heap (`larp nv-profile`, anti-crash `0x887A0005`), baixar o Streamline/DLSS oficial da NVIDIA e, no Windows 10, o Microsoft D3D12 Agility SDK (conferindo assinaturas digitais).
3. Clique em **JOGAR** — veja também o guia completo em **[docs/primeiros-passos.md](docs/primeiros-passos.md)**.

---

## Destaques da v1.1.1

- **Launcher Definitivo (Win32 + Direct2D puro, ~1,8 MB):** sem WebView nem `tokio`, com navegação por mouse, teclado e controle Xbox, barra inferior com GPU/Driver/Windows reais, logo oficial **AN** e rodízio automático dos fundos em `fundos\`.
- **Acontese Performance Center ao vivo:** leitura incremental de `telemetry.jsonl` + `logs\play.log` exibindo FPS bruto, 1% Low, frametime (ms), curva em área suavizada e barras de **VRAM**, **RAM** e **GPU** (% e °C) + diagnóstico DRED (`LARP_D3D12_DRED`).
- **Paridade total + Menu `F10` 100% desbloqueado:** todas as opções principais e os 81 ajustes internos do jogo (`settings.ini`, `menu_style.ini`, `controls.ini` e `options.ini`) sincronizam de forma bidirecional sem travar Frame Generation, Gerador, Resolução, Modo de Tela, Console ou Ícones dentro do jogo.
- **Motor LARP (`v1.1.6+`):** correção de áudio XMA2/Opus, `nv-profile` automático, HDR10, DualSense HID com gatilhos adaptáveis, controle/teclado e mouse diretos (`1:1`), D3D12MA e proteção de cache de shaders.
- **Telemetria CLI:** script [scripts/analisar-telemetria.py](scripts/analisar-telemetria.py) para análise ao vivo (`--live`) e resumos Multi-IA (`--multi-ai`).

---

## Requisitos

| Item | Requisito |
|---|---|
| Sistema Operacional | **Windows 11** (recomendado) ou **Windows 10 (1909+, x64)** com Agility SDK oficial |
| Placa de Vídeo | GPU compatível com DirectX 12 e Shader Model 6.6 (NVIDIA RTX recomendada para DLSS/FG; AMD FSR 3.1/4 e MVFG suportados) |
| Memória | 16–32 GB de RAM; perfis calibrados a partir de 8 GB de VRAM |
| Cópia do Jogo | Sua própria cópia legítima (Xbox Series, build `1.0.2.1`) |

---

## Estrutura do Repositório e Compilação

| Caminho | Responsabilidade |
|---|---|
| `apps/acontese` | Launcher nativo **AconteseNvidia** (Rust + Win32 + Direct2D, WIC, CNG ECDSA P-256, XInput, DXGI) |
| `apps/larp` | Executável do motor **LARP** (`larp.exe`): carregamento PE, Agility SDK, `nv-profile`, `mods\`, `zip-logs` |
| `crates/larp-*` | Camada de runtime D3D12.X → D3D12, tradutor RDNA2 → DXIL, HLE, telemetria JSONL e menu `F10` |
| `shaders/` | Shaders HLSL de substituição compilados automaticamente em `target/shader-replace` pelo `build.rs` |
| `scripts/` | Empacotador de Release (`empacotar-acontese.ps1`) e monitor de telemetria (`analisar-telemetria.py`) |
| `xtask/` | Validador estático da política de ativos (`cargo xtask policy`) e hook `.githooks/pre-commit` |

### Compilar do código-fonte

Requisitos: Windows 10/11 x64, Rust (`rust-toolchain.toml`), Visual Studio Build Tools C++ e Windows SDK (`dxc.exe` e `rc.exe`).

```powershell
cargo build --release -p larp -p acontese
cargo test -p acontese -p xtask
cargo xtask policy
powershell -ExecutionPolicy Bypass -File scripts\empacotar-acontese.ps1 -Fundos C:\caminho\para\fundos
```

---

## Créditos e Licença

O **AconteseNvidia** existe graças ao trabalho aberto de toda a comunidade:

- **[gamingwithhomie/larp](https://github.com/gamingwithhomie/larp)** (Community Enhanced Fork): base do motor v1.1+, correções de áudio, resoluções customizadas, `nv-profile`, HDR10, DualSense HID, teclado/mouse e melhorias de estabilidade.
- **[Marvisak/VIctory](https://github.com/Marvisak/VIctory)** e contribuidores: o projeto original (carregador, HLE, back-end D3D12 e recompilador de shaders).
- **[trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)**: integrações DLSS, geração de quadros, menu e base inicial da v1.0.
- **[tyr0nsur/Darner](https://github.com/tyr0nsur/Darner)** e contribuidores: DualSense, prompts de botões, exposição ao vivo, HDR10 e correções AMD.
- **[ivall/xcl](https://github.com/ivall/xcl)** (`GPL-2.0-only`): referência e código portado no carregador.
- **[readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound)**, **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**, **[avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX)**, **codec-d/cool_fox**, **[DexNom/VIctory](https://github.com/DexNom/VIctory)**, **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**, **[srmooon/sixmoon](https://github.com/srmooon/sixmoon)**, **Leonida**, **Kelvaroq**, **Neptune** e todos os contribuidores que enviaram PRs.
- **[baianoleek](https://github.com/baianoleek) & [badDevelopper](https://github.com/badDevelopper) (VIctory Brasil)**: launcher AconteseNvidia, design visual Leonida + logo AN, Assistente de Primeiros Passos, sincronização completa com `F10` e pipeline de telemetria em tempo real.
- NVIDIA Streamline/DLSS/Reflex pertencem à NVIDIA; Microsoft DirectX 12 Agility SDK pertence à Microsoft; ambos são baixados diretamente das fontes oficiais sob suas respectivas licenças e não são redistribuídos no repositório.

Distribuído sob **GNU General Public License v3.0 ou posterior (`GPL-3.0-or-later`)** — consulte [LICENSE](LICENSE).

O AconteseNvidia não é afiliado, patrocinado ou endossado pela Rockstar Games, Take-Two Interactive, Microsoft ou NVIDIA. Todas as marcas pertencem aos seus respectivos proprietários.
