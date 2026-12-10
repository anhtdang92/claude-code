# larp-rtx4090

Source snapshots of NVIDIA-relevant forks of larp (GPL-3.0-or-later Xbox Series to Windows D3D12
compatibility layer), one folder per fork, numbered by priority. Each folder started as a copy
of the upstream default branch at the commit listed; upstream git history is not included.
`1-larp/` is the working tree and has local changes (see below); the other folders are unmodified.
No game files and no prebuilt executables are in this repository.

| Priority | Folder | Upstream | Commit | Focus |
|---|---|---|---|---|
| 1 | `1-larp/` | https://github.com/larpcity/larp (formerly gamingwithhomie/larp) | v1.3.1-rc.4 (68ab8ca) plus main to b51fbc4 (synced 2026-12-10) | General optimization, DLSS, HDR, ray tracing |
| 2 | `2-LarpNvid/` | https://github.com/kayden1125/LarpNvid | 040943e | NVIDIA-specific optimization |
| 3 | `3-VODKA/` | https://github.com/skuza-oss/vodka | 9ce1d88, v0.5.2 (added 2026-12-10) | NVIDIA-only CNF-based build: city CPU work, DLSS FG pacing, XeSS, launcher |
| 5 | `5-CNF-larp-GTA-6/` | https://github.com/roystonfernz21/CNF-larp-GTA-6 | d6dfa46 | HDR and additional fixes |
| 6 | `6-Acontese-Nvidia/` | https://github.com/baianoleek/Acontese-Nvidia | c1e5061 | NVIDIA-focused experimental fork |

Snapshots taken 2026-12-06, except `3-VODKA/` (2026-12-10). `1-larp/` was first taken at upstream
main f6ce6b99 and brought to the v1.3.1-rc.4 tag (68ab8ca) on 2026-12-10, keeping the local
changes below. Later the same day it took upstream main's 207 commits after rc.4's merge base
(`dd35cab..b51fbc4`: frame generation pacing fixes, the NVIDIA sun-shadow squares fix, shader and
barrier fixes, CPU work cuts), applied on top so rc.4's release-only features stay.

## Building `3-VODKA/`

VODKA is a complete fork built from the CNF build (`5-CNF-larp-GTA-6/`), not from `1-larp/`, so it
builds and runs on its own, as `vodka.exe`, beside your other builds. On Windows, with Rust (rustup),
Visual Studio Build Tools (C++ x64 workload and Windows SDK) and an x64 DXC installed:

```powershell
cd 3-VODKA
.\scripts\build-release.ps1
```

The script needs a clean commit of this repository (or `-AllowDirty`). It writes
`3-VODKA\dist\vodka-win64` and a ZIP; extract the ZIP outside the repository and follow VODKA's
quick start in `3-VODKA/README.md`. The launcher (`vodka-launcher.exe`) also needs Node.js, pnpm and
WebView2: `pnpm install` and `pnpm tauri build` in `3-VODKA\launcher`. The build ID embedded in
`vodka.exe` is this repository's commit, not VODKA's. Not yet compiled from this repository.

## Local changes to `1-larp/`

- Telemetry ported from `6-Acontese-Nvidia/`: `crates/larp-gpu/src/telemetry.rs`, three call sites in
  `crates/larp-gpu/src/host.rs`, and `scripts/analisar-telemetria.py`. Off by default. Set
  `LARP_TELEMETRY_JSONL=<file>` to write one JSON line per interval (FPS, frame time, 1% lows, GPU
  time, RAM, VRAM, pipeline counts); `LARP_TELEMETRY_INTERVAL_MS` sets the interval (250 to 5000,
  default 500). Compile-checked for Windows (see below); not yet built on Windows or run in the game.
- `LARP_SWAP_BUFFERS` (2 to 8, default 2) in `crates/larp-gpu/src/host.rs`: the swap chain's back
  buffer count without a rebuild, to test the 2 versus 4 change from `5-CNF-larp-GTA-6/`. Ignored
  when Streamline frame generation owns the swap chain (that path has `LARP_SL_BUFFERS`).
  Compile-checked for Windows (see below); not yet built on Windows or run in the game.
- `docs/launchers/6-Play-SeriesX-RTX4090-5950X-64GB.bat`: a launcher profile for an RTX 4090,
  Ryzen 9 5950X and 64 GB of RAM. It only sets switches the layer already documents (4K, DLSS
  quality, HDR10, DLSS frame generation 2x, 24 compile threads) and writes a telemetry file per
  run. Not yet run on Windows.

- `LARP_DEFER_LISTS` (off by default; `1` or `auto`), merged from branch `perf/deferred-lists`: the title's list
  calls are written down and translated by 8 threads of the layer's own on a 5950X. Taken from
  upstream larpcity/larp PR #3863 (open, opt-in, at `679812f`, written on `9b3d8db`), with the
  COM-pinning crash fix from VODKA v0.5.2 (`skuza-oss/vodka` `9ce1d88`): objects named in a written-down
  list are held with `AddRef` until it is translated. The PR's own testers report mixed results,
  including a 5900X + RTX 4090 on Windows that ran slower and an RTX 3080 device removal after 1 h
  40 min. Compile-checked for Windows (see below); not yet built on Windows or run in the game.
  Compare runs with the flag unset and set to `1`, as below.
  Carried onto rc.4 unchanged in behaviour; rc.4's new state recycling (`with_state_raw`) goes
  through the same written-down list redirect as before.
- Steady 30 fps base for frame generation to 60 (all off by default, each its own switch):
  `LARP_PACE_SPIN_US` (the title's frame clock spins the end of each tick instead of trusting the
  OS sleep, `crates/larp-gpu/src/frame.rs` and `precise.rs`), `LARP_FG_SPIN_US` (the same for frame
  generation's pacer, `dlssfg.rs`) and `LARP_FG_FIXED_STEP` (generated frames spaced by the cap's
  33.3 ms while the title keeps to it, `dlssfg.rs`). Telemetry now also counts every title frame
  as on pace (within 2 ms of the interval) or a missed tick, and `scripts/lock-report.py` reads a
  run's share. `docs/launchers/7-Play-SeriesX-RTX4090-Lock30-FG60.bat` sets 4K from 1440p with
  DLSS, `LARP_FRAME_RATE=30` and DLSS frame generation 2x, with the switches commented. Not yet
  built on Windows or run in the game; see "Locking 30 fps" below.
- Zen 3 build (opt-in): `1-larp/scripts/build-zen3.ps1` and the `zen3` and `zen3-pgo-gen` profiles
  in `1-larp/Cargo.toml`. The normal `cargo build --release -p larp` is unchanged. See "Zen 3 build"
  below. Not yet built on Windows or run in the game.

## Compile check

On 2026-12-10, `1-larp/` on rc.4 (with the changes above) passed `cargo check --workspace --all-targets
--target x86_64-pc-windows-msvc` on Linux with Rust 1.98.1, with no errors or warnings, and clippy
reported nothing in the new list files. The C and C++ parts (D3D12 Memory Allocator, mimalloc,
blake3's assembly) and the replacement shaders were not built there, nothing was linked, and no
tests were run. The first full build is on Windows. The Zen 3 script and profiles were not run:
`target-cpu` and PGO only change code generation, so `cargo check` cannot test them.

## Zen 3 build

Run these from a Developer PowerShell in `1-larp\`. A Zen 3 build runs only on Ryzen 5000 or newer.

1. Plain build, for the baseline: `cargo build --release -p larp` (makes `target\release\larp.exe`).
2. Zen 3 build: `.\scripts\build-zen3.ps1` (makes `target\zen3\larp.exe`, built with
   `-C target-cpu=znver3`). Both find the replacement shaders in `target\shader-replace`.
3. Optional PGO (profile-guided optimization), after step 2 has been measured:
   1. Once: `rustup component add llvm-tools-preview` (the script does not install it).
   2. `.\scripts\build-zen3.ps1 -Pgo Instrument` (makes `target\zen3-pgo-gen\larp.exe`, which runs
      slower; do not measure with it). Play 15 to 20 minutes of normal city driving with it and quit
      from the game's menu, so it writes its profile to `target\pgo-data`.
   3. `.\scripts\build-zen3.ps1 -Pgo Optimize` (rebuilds `target\zen3\larp.exe` with that profile).
4. Measure as below, with the binary as the one thing changed: the same route, the same launcher
   settings and no `LARP_DEFER_LISTS`, twice with `target\release\larp.exe` and twice with
   `target\zen3\larp.exe`. Copy each `larp.exe` aside before the next build, since the Optimize
   step overwrites the Zen 3 one. Expect a few percent at most; a difference smaller than the gap
   between your own repeat runs is no difference.

## Measuring a change

1. Build once and use that same `larp.exe` for every run; only the environment variable changes
   between the baseline and the flag-on runs. Do not rebuild in between. (The Zen 3 comparison is
   the one exception: there the binary is the variable, as in "Zen 3 build" above.)
2. Run the same route with only one variable changed, each run with its own telemetry file:
   `set LARP_TELEMETRY_JSONL=logs\run-a.jsonl`, then `set LARP_SWAP_BUFFERS=4` (or
   `set LARP_DEFER_LISTS=1`) and `logs\run-b.jsonl`. Do each side twice, since city traffic is
   not the same from run to run.
3. Discard the first minutes of each file (shader and pipeline warm-up; `pipelines_compiling` and
   `pipelines_queued` should be 0).
4. Compare the average and median fps and the 1% and 5% lows (ViceLauncher's session report has all
   four), plus `frame_ms`, `vram_used_gb` and `ram_gb` from telemetry. The lows show whether a change
   helps the worst frames or only the average.
5. Telemetry has no CPU utilization field; record that separately (for example per-core load in
   Task Manager or HWiNFO) if the dual-CCD behaviour is being checked.
6. For `LARP_DEFER_LISTS`: if `1` loses to the baseline, add a third pair of runs with
   `set LARP_DEFER_LISTS=auto` before writing the change off. `auto` measures both ways while it
   runs and keeps the title's own threads when they are no worse.
7. Keep each `LARP_DEFER_LISTS` run short (about 10 to 15 minutes after warm-up). Upstream testers
   saw an RTX 3080 device removal after 1h 40m with it on. Watch for visual corruption as well as
   fps: writes to descriptor tables 32 and 33 outside a rewrite are not locked yet. If either shows
   up, stop, unset the variable and send the log.

## Locking 30 fps (base) with frame generation to 60

Goal: 1440p rendered, DLSS to 4K, the title capped at 30 fps and DLSS frame generation 2x showing
60. Nothing here has been run on an RTX 4090 yet; these runs decide whether a switch stays.

1. Use `7-Play-SeriesX-RTX4090-Lock30-FG60.bat` (copy it into the Larp folder like the others). Set
   the display to 60 Hz or 120 Hz, or use G-SYNC/VRR: 60 frames on a 144 Hz mode cannot be even.
2. Warm the pipelines first: play until `pipelines_compiling` and `pipelines_queued` stay at 0 in
   telemetry. The first run of a new build compiles shaders and will not hold 30.
3. Baseline: all four pacing switches left commented. Drive the same city route for 10 minutes
   after warm-up, then quit from the menu.
4. Read the run: `python 1-larp\scripts\lock-report.py "<Larp folder>\logs\telemetry-*.jsonl"`.
   It leaves out the first 120 s (`--warmup` to change) and prints the share of frames within 2 ms of
   33.3 ms, how many missed a tick, the worst minute and the longest frame. 99.99% over 10 minutes
   (18,000 frames) allows about 2 frames off pace. `frame clock: ... NOT capped` means
   `LARP_FRAME_RATE` did not apply.
5. Change one switch, same route, twice each: `LARP_PACE_SPIN_US=1500`, then add
   `LARP_FG_FIXED_STEP=1`, then `LARP_FG_SPIN_US=1000`. Keep a switch only if its runs beat the
   baseline by more than the gap between your two baseline runs. Watch CPU load: the spins hold a
   thread busy for up to that many microseconds per frame.
6. If missed ticks cluster in heavy city driving, the title is CPU-bound there and no pacing switch
   fixes it: `missed_total` rising with `prep_ms` high is that case. `LARP_DEFER_LISTS` and the
   Zen 3 build are the CPU-side experiments for it.
7. Frame generation's own pacing: watch the shown rate with the F9 overlay or `fg_fps` in
   telemetry (about 60). If it alternates short and long frames, try `LARP_FG_MIDFRAME=1` as a
   separate run.

## Not included

- `recklessfish/CNF-Larp` and `milesahead/CNF-Larp` (first listed as priorities 3 and 4): not found on
  GitHub.
- GIMZZY (priority 7): no repository by that name was found, only third-party derivatives.
- AMD-specific forks: excluded on purpose.

Each fork keeps its own `LICENSE` and `README.md` inside its folder.
