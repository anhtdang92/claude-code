# larp-rtx4090

Source snapshots of NVIDIA-relevant forks of larp (GPL-3.0-or-later Xbox Series to Windows D3D12
compatibility layer), one folder per fork, numbered by priority. Each folder started as a copy
of the upstream default branch at the commit listed; upstream git history is not included.
`1-larp/` is the working tree and has local changes (see below); the other three are unmodified.
No game files and no prebuilt executables are in this repository.

| Priority | Folder | Upstream | Commit | Focus |
|---|---|---|---|---|
| 1 | `1-larp/` | https://github.com/larpcity/larp (formerly gamingwithhomie/larp) | f6ce6b99, v1.3.1-rc.3 (synced 2026-12-09) | General optimization, DLSS, HDR, ray tracing |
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
- `LARP_SWAP_BUFFERS` (2 to 8, default 2) in `crates/larp-gpu/src/host.rs`: the swap chain's back
  buffer count without a rebuild, to test the 2 versus 4 change from `5-CNF-larp-GTA-6/`. Ignored
  when Streamline frame generation owns the swap chain (that path has `LARP_SL_BUFFERS`). Not yet
  compiled for Windows or run in the game.
- `docs/launchers/6-Play-SeriesX-RTX4090-5950X-64GB.bat`: a launcher profile for an RTX 4090,
  Ryzen 9 5950X and 64 GB of RAM. It only sets switches the layer already documents (4K, DLSS
  quality, HDR10, DLSS frame generation 2x, 24 compile threads) and writes a telemetry file per
  run. Not yet run on Windows.

## Measuring a change

1. Run the same route twice with only one variable changed, each with its own telemetry file:
   `set LARP_TELEMETRY_JSONL=logs\run-a.jsonl`, then `set LARP_SWAP_BUFFERS=4` and
   `logs\run-b.jsonl` for the second run.
2. Discard the first minutes of each file (shader and pipeline warm-up; `pipelines_compiling` and
   `pipelines_queued` should be 0).
3. Compare `fps`, `p1_low_ms`, `p01_low_ms`, `frame_ms`, `vram_used_gb` and `ram_gb`.
4. Telemetry has no CPU utilization field; record that separately (for example per-core load in
   Task Manager or HWiNFO) if the dual-CCD behaviour is being checked.

## Not included

- `recklessfish/CNF-Larp` (priority 3) and `milesahead/CNF-Larp` (priority 4): not found on GitHub.
- GIMZZY (priority 7): no repository by that name was found, only third-party derivatives.
- AMD-specific forks: excluded on purpose.

Each fork keeps its own `LICENSE` and `README.md` inside its folder.
