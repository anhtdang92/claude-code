# Fork comparison against `1-larp/` (baseline)

Source-only review, 2026-12-06. Nothing was built, run or benchmarked, so every "fix" below is
what the code and its comments claim, not a measured result.

## How far each fork is from the baseline

Raw folder diffs mislead (200+ files differ per fork) because the baseline kept moving. Each fork
was instead compared with the baseline commit it started from.

| Fork | Started from | Own changes | Baseline commits it lacks |
|---|---|---|---|
| `2-LarpNvid/` | no shared git history; closest baseline commit is `f209756` (2026-12-06 00:41 +0530) | 37 files, +2367/-169 | about 340 |
| `5-CNF-larp-GTA-6/` | `d5656ef` (2026-12-05) | 1 line | 404 |
| `6-Acontese-Nvidia/` | `459db13` (2026-12-06) | 41 files, +13231/-104, almost all a new launcher | 196 |

## Findings by fork

### `2-LarpNvid/` is a renamed AMD fork

Its own `CHANGELOG.md` says it is built on `iceboerg00/larp-amd` 2026.12.05-amd-4.1. Most of its
changes are AMD Radeon workarounds: BVH fences, `heap_first_lane`, `LARP_QUAD_LIVE`, RDNA 2
detection, null views past 4 GiB, FSR version pins, `WaveSize(32)` on four shaders. All of that
is gated on AMD or irrelevant on an RTX 4090.

| Change | Area | In baseline? | Verdict |
|---|---|---|---|
| Default frame generator falls back DLSS, then FSR, then MVFG (`dlssfg.rs`) | Frame generation | No | Unique, but no effect on a 4090, which has DLSS frame generation |
| Descriptor heap forced to 1,000,000 views on every card; 2,097,152 only with `LARP_VIEW_HEAP=uncapped` | VRAM / rendering | Baseline solves it differently: larger heap only when all wide shader variants exist | Duplicate. Taking the fork's version would regress the baseline's |
| `LARP_HOST_MAX_WAVE` | Shader translation | Yes | Duplicate |
| Look for `shader-replace` one folder up as well (`shader_replace.rs`) | Shader loading | No | Unique, small, safe. Only matters for a plain `target\release` build |
| Shader cache key includes the AMD switches | Shader caching | No | Only needed with the AMD switches |
| Borderless on/off in the F10 menu | Display | No (baseline has Alt+Enter and env switches) | Unique convenience, not a performance fix |
| 5 s sleep before abort after a lost device (`mips.rs`) | Crash logs | No | Unique, diagnostic only |
| `LARP_DSP_GAIN`, `LARP_DSP_CONVOLVE` | Audio crackle | No | Unique, off-topic for this list |
| Darner mouse and keyboard (`mnk.rs`, 918 new lines; `mousehook.rs`) | Input | No | Unique, large, off-topic. Hooks game code, see risks |
| English as default language; second `victory.exe` binary | Misc | No | Preference only |

### `5-CNF-larp-GTA-6/` is one line

`const BUFFERS: u32 = 2` becomes `4` in `crates/larp-gpu/src/host.rs` (swap chain back buffers).
The baseline still uses 2, and now raises the count itself where Streamline frame generation owns
the swap chain. More buffers cost VRAM and can add latency; the commit gives no reason or
measurement. Treat as an experiment, not a fix. It contains no HDR changes of its own.

The fork's unmerged branch `fix/retail-resolution-change-crash` (not in the snapshot) patches the
UI memory pool on resolution change. The baseline already has its own patch for this in
`apps/larp/src/hooks.rs`, so it is superseded.

### `6-Acontese-Nvidia/` is a launcher plus telemetry

Engine changes are limited to `crates/larp-gpu/src/telemetry.rs` (new) and three call sites in
`host.rs`. Everything else is the `apps/acontese` launcher, an `xtask` policy checker, and scripts.

| Change | Area | In baseline? | Verdict |
|---|---|---|---|
| `LARP_TELEMETRY_JSONL`: FPS, frame time, 1% lows, GPU busy, copy MB written to a file from a background thread | Frame pacing measurement | No | Unique and the most useful item for this project: it is the tool for measuring the other candidates. Off unless the variable is set |
| `scripts/analisar-telemetria.py` | Analysis | No | Unique, goes with the above |
| Launcher: profiles, hardware readout via `nvidia-smi`, NVIDIA shader-heap profile, shader preload, self-update | Setup | No | Unique, but it changes no rendering code |

## Coverage of the seven areas

| Area | Result |
|---|---|
| NVIDIA rendering and ray tracing | No fork has a unique change. Baseline added 14 commits here since the forks split |
| DLSS and frame generation | Only the MVFG fallback (irrelevant on a 4090). Baseline added about 23 commits: frame pacing fixes, DLSS history resets, Streamline backend, Ada multi-frame unlock |
| Shader compilation and caching | Only the extra `shader-replace` folder lookup. Baseline added about 63 commits, including the drawn-pipeline residency described in its README |
| CPU scheduling for the 5950X | No fork touches it. Baseline has `fix(cpu): pin symmetric CCD placement to one L3 domain (#1223)` in `crates/larp-hle/src/modules/placement.rs`; all three forks predate or lack later work there |
| RAM and VRAM | Fork view-heap change is a duplicate. `BUFFERS = 4` raises VRAM use |
| HDR and frame pacing | No fork has unique HDR code. Baseline has two HDR fixes the forks lack (#982, #1146). Telemetry helps measure pacing |
| Security | See below |

## Security and risk notes

No obfuscated code, embedded binaries, credential access or unexpected network endpoints were
found in the fork-specific code. Points to know:

- `6-Acontese-Nvidia` launcher downloads and replaces `AconteseNvidia.exe` and `engine/larp.exe`
  from the maintainer's GitHub Releases. It checks an ECDSA P-256 signature against an embedded
  key and only accepts URLs under that repository. The check is sound in design, but it means
  trusting one maintainer's prebuilt executables instead of the source reviewed here. Updates
  run from UI actions; I did not trace whether one also runs at startup.
- The same launcher downloads the Streamline SDK from NVIDIA's GitHub and the D3D12 package from
  NuGet, and checks Authenticode signatures.
- It relaunches `larp.exe nv-profile` elevated (UAC prompt) to write an NVIDIA driver profile.
- `2-LarpNvid` mouse and keyboard code registers raw mouse input and places hooks in the game's
  code. Its own changelog records start-up crashes from those hooks on some PCs.
- The baseline itself was not audited; only what the forks add was reviewed.

## Recommendation

1. Keep `1-larp/` as the working tree. It is ahead of every fork in all seven areas.
2. Port `telemetry.rs` and its three call sites from `6-Acontese-Nvidia/` first, so later changes
   can be measured on the 4090.
3. Optionally port the `shader-replace` folder lookup from `2-LarpNvid/`.
4. Test `BUFFERS = 4` only as a measured experiment with telemetry on.
5. Do not take the rest: the AMD workarounds, the view-heap change (regression), the superseded
   resolution patch, and the launcher's self-updater.
