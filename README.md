# NVIDIA CNF/Larp fork collection

Source snapshots of NVIDIA-relevant forks of larp (GPL-3.0-or-later Xbox Series to Windows D3D12
compatibility layer), one folder per fork, numbered by priority. Each folder started as a copy
of the upstream default branch at the commit listed; upstream git history is not included.
`1-larp/` is the working tree and has local changes (see below); the other three are unmodified.
No game files and no prebuilt executables are in this repository.

| Priority | Folder | Upstream | Commit | Focus |
|---|---|---|---|---|
| 1 | `1-larp/` | https://github.com/gamingwithhomie/larp | 56e8ad0 | General optimization, DLSS, HDR, ray tracing |
| 2 | `2-LarpNvid/` | https://github.com/kayden1125/LarpNvid | 040943e | NVIDIA-specific optimization |
| 5 | `5-CNF-larp-GTA-6/` | https://github.com/roystonfernz21/CNF-larp-GTA-6 | d6dfa46 | HDR and additional fixes |
| 6 | `6-Acontese-Nvidia/` | https://github.com/baianoleek/Acontese-Nvidia | c1e5061 | NVIDIA-focused experimental fork |

Snapshots taken 2026-12-06.

## Local changes to `1-larp/`

- Telemetry ported from `6-Acontese-Nvidia/`: `crates/larp-gpu/src/telemetry.rs`, three call sites in
  `crates/larp-gpu/src/host.rs`, and `scripts/analisar-telemetria.py`. Off by default. Set
  `LARP_TELEMETRY_JSONL=<file>` to write one JSON line per interval (FPS, frame time, 1% lows, GPU
  time, RAM, VRAM, pipeline counts); `LARP_TELEMETRY_INTERVAL_MS` sets the interval (250 to 5000,
  default 500). Not yet compiled for Windows or run in the game.

## Not included

- `recklessfish/CNF-Larp` (priority 3) and `milesahead/CNF-Larp` (priority 4): not found on GitHub.
- GIMZZY (priority 7): no repository by that name was found, only third-party derivatives.
- AMD-specific forks: excluded on purpose.

Each fork keeps its own `LICENSE` and `README.md` inside its folder.
