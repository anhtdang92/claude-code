@echo off
setlocal
title Larp - Series X (RTX 4090 / 5950X: 30 fps base, frame generation to 60)
set "LARP_ROOT=%~dp0"
if "%LARP_ROOT:~-1%"=="\" set "LARP_ROOT=%LARP_ROOT:~0,-1%"

if not exist "%LARP_ROOT%\game-dir.txt" (
    echo ERROR: game-dir.txt not found!
    echo Please run 1-Select-Game-Folder.bat first to choose your game folder.
    pause
    exit /b 1
)

set /p "LARP_GAME_DIR="<"%LARP_ROOT%\game-dir.txt"
set "LARP_GAME_DIR=%LARP_GAME_DIR:"=%"
if "%LARP_GAME_DIR:~-1%"=="\" set "LARP_GAME_DIR=%LARP_GAME_DIR:~0,-1%"
set "LARP_GAME_EXE=%LARP_GAME_DIR%\game_scarlett_master.exe"

if not exist "%LARP_GAME_EXE%" (
    echo ERROR: game_scarlett_master.exe not found at:
    echo   %LARP_GAME_EXE%
    echo Please re-run 1-Select-Game-Folder.bat and pick the correct folder.
    pause
    exit /b 1
)

if not exist "%LARP_ROOT%\cache" mkdir "%LARP_ROOT%\cache"
if not exist "%LARP_ROOT%\data" mkdir "%LARP_ROOT%\data"
if not exist "%LARP_ROOT%\logs" mkdir "%LARP_ROOT%\logs"
if not exist "%LARP_ROOT%\mods" mkdir "%LARP_ROOT%\mods"

set "LARP_CACHE_DIR=%LARP_ROOT%\cache"
set "LARP_DATA_DIR=%LARP_ROOT%\data"
set "LARP_DLSS_PATH=%LARP_ROOT%\bin\dlss"
set "LARP_FSR_PATH=%LARP_ROOT%\bin\fsr"
set "LARP_SHADER_REPLACE=%LARP_ROOT%\bin\shader-replace"
set "LARP_CONTROLS_INI=%LARP_ROOT%\controls.ini"
set "LARP_DISPLAY_MODE=borderless"

rem ---- Hardware profile: RTX 4090 (24 GB), Ryzen 9 5950X, 64 GB RAM, 4K HDR monitor ----
rem Every value here is a documented switch (docs\environment-variables.md). A variable set
rem here wins over the F10 menu at the next start: delete a line to choose it in F10 instead.

rem Picture: 4K output, DLSS at quality scale, native HDR10 (Windows HDR must be on).
rem Peak brightness is read from the monitor; set LARP_HDR_MAX_NITS only if it looks wrong.
set "LARP_RESOLUTION=4k"
set "LARP_UPSCALER=dlss"
set "LARP_UPSCALER_SCALE=0.667"
set "LARP_HDR=1"

rem Base rate: the title's frame clock capped at 30 fps (2560x1440 rendered, DLSS to 4K).
rem The 30 fps base is what frame generation doubles: an even 30 gives an even 60.
set "LARP_FRAME_RATE=30"

rem Frame generation: DLSS 2x with Reflex, 30 fps base to 60 fps shown.
rem Use a 60 Hz or 120 Hz mode, or G-SYNC/VRR, so 60 frames divide the refresh evenly.
set "LARP_FRAME_GENERATION=2x"
set "LARP_FRAME_GENERATOR=dlss"
set "LARP_REFLEX=on"

rem ---- Pacing switches for A/B runs (all off by default; change one at a time) ----
rem Spin the last part of each 30 fps tick instead of trusting the OS sleep to wake on time.
rem Costs up to that much CPU per frame on one thread; 1000 to 2000 microseconds is the range to try.
rem set "LARP_PACE_SPIN_US=1500"
rem The same for frame generation's pacer, which places each generated frame between two real ones.
rem set "LARP_FG_SPIN_US=1000"
rem Space generated frames by the 30 fps cap's 33.3 ms while the title keeps to it, instead of
rem an average of measured steps (a late frame still falls back to the measured step).
rem set "LARP_FG_FIXED_STEP=1"
rem Upstream's GPU-midpoint pacer for 2x: helps when GPU-bound, off on Windows by default.
rem set "LARP_FG_MIDFRAME=1"

rem CPU: 24 of the 5950X's 32 threads compile pipelines. Thread placement is left at its
rem default (LARP_CORES=fast), which keeps the game's threads on one CCD (one L3 cache).
set "LARP_PRELOAD_THREADS=high"

rem Memory: the default keeps only pipelines earlier runs drew (drawn-pipelines.txt).
rem Keeping every warmed pipeline reached about 65 GiB of commit in the layer's own test,
rem more than 64 GB of RAM: enable only with a page file of 32 GB or more, and watch RAM.
rem set "LARP_KEEP_GRAPHICS_PIPELINES=1"

rem Experiment: 4 swap chain back buffers instead of 2. Measure before keeping.
rem set "LARP_SWAP_BUFFERS=4"

echo Starting Larp (Series X, RTX 4090 / 5950X: 30 fps base, frame generation to 60)...
echo Game:     %LARP_GAME_DIR%
echo Mode:     4K from 1440p (DLSS quality), HDR10, 30 fps cap, DLSS frame generation 2x to 60
echo Lock:     after the run: python 1-larp\scripts\lock-report.py "logs\telemetry-*.jsonl" (from the repository)
echo Telemetry: logs\telemetry-*.jsonl (one file per run)
echo Data:     %LARP_DATA_DIR%
echo Cache:    %LARP_CACHE_DIR%
echo In-game:  F10 = Settings, F9 = Overlay, F7 = 1st-Person, Alt+Enter = Fullscreen
echo.

pushd "%LARP_ROOT%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$stamp = '{0:yyyyMMdd-HHmmss}' -f (Get-Date); $logs = Join-Path $env:LARP_ROOT 'logs'; $log = Join-Path $logs ('larp-seriesx-4090-lock30-' + $stamp + '.log'); $env:LARP_TELEMETRY_JSONL = Join-Path $logs ('telemetry-' + $stamp + '.jsonl'); Write-Host ('Log: ' + $log); & (Join-Path $env:LARP_ROOT 'bin\larp.exe') run $env:LARP_GAME_EXE --console series-x --execute 2>&1 | Tee-Object -FilePath $log; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" pause
exit /b %RC%