<#
.SYNOPSIS
Builds larp.exe for a Zen 3 CPU (Ryzen 5000, such as a 5950X), optionally
with profile-guided optimization (PGO). The plain release build is left as
it is, so the two can be compared.

.DESCRIPTION
-Pgo None (the default): target\zen3\larp.exe, built with
    -C target-cpu=znver3.
-Pgo Instrument: target\zen3-pgo-gen\larp.exe, which writes profile data to
    target\pgo-data when the game exits. Play a normal session with it
    (city driving), then quit from the game's menu so the data is written.
    It runs slower than a normal build; do not measure with it.
-Pgo Optimize: merges target\pgo-data\*.profraw and builds
    target\zen3\larp.exe with that profile. Needs llvm-profdata, from
    `rustup component add llvm-tools-preview` (this script does not install
    it).

A Zen 3 build uses instructions older CPUs lack: it runs only on Zen 3 or
newer. Run from the repository's 1-larp folder or from anywhere: the script
finds its own checkout.
#>
[CmdletBinding()]
param(
    [ValidateSet('None', 'Instrument', 'Optimize')]
    [string]$Pgo = 'None'
)
$ErrorActionPreference = 'Stop'

$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
$pgoData = Join-Path $repo 'target\pgo-data'
$cpu = @('-C', 'target-cpu=znver3')
# CARGO_ENCODED_RUSTFLAGS (flags separated by 0x1F) keeps a path with spaces
# in one piece, and takes precedence over any RUSTFLAGS already set.
$previous = $env:CARGO_ENCODED_RUSTFLAGS

function Invoke-Cargo([string]$profileName, [string[]]$flags) {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1F
    try {
        Push-Location -LiteralPath $repo
        try {
            & cargo build --profile $profileName -p larp
            if ($LASTEXITCODE -ne 0) { throw "cargo build --profile $profileName failed ($LASTEXITCODE)." }
        } finally {
            Pop-Location
        }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $previous
    }
}

switch ($Pgo) {
    'None' {
        Invoke-Cargo 'zen3' $cpu
        Write-Host "Built $(Join-Path $repo 'target\zen3\larp.exe') (znver3, no PGO)."
    }
    'Instrument' {
        if (Test-Path -LiteralPath $pgoData) {
            Get-ChildItem -LiteralPath $pgoData -Filter '*.profraw' | Remove-Item
        } else {
            New-Item -ItemType Directory -Path $pgoData | Out-Null
        }
        Invoke-Cargo 'zen3-pgo-gen' ($cpu + @('-C', "profile-generate=$pgoData"))
        Write-Host "Built $(Join-Path $repo 'target\zen3-pgo-gen\larp.exe') (instrumented)."
        Write-Host 'Play a normal session with it, quit from the game menu, then run: .\scripts\build-zen3.ps1 -Pgo Optimize'
    }
    'Optimize' {
        $raw = @(Get-ChildItem -LiteralPath $pgoData -Filter '*.profraw' -ErrorAction SilentlyContinue)
        if ($raw.Count -eq 0) {
            throw "No profile data in $pgoData. Run -Pgo Instrument, play, and quit from the game menu first."
        }
        $sysroot = (& rustc --print sysroot).Trim()
        $hostTriple = ((& rustc -vV) | Where-Object { $_ -like 'host:*' }).Split(' ')[1]
        $profdata = Join-Path $sysroot "lib\rustlib\$hostTriple\bin\llvm-profdata.exe"
        if (-not (Test-Path -LiteralPath $profdata)) {
            throw "llvm-profdata not found at $profdata. Install it with: rustup component add llvm-tools-preview"
        }
        $merged = Join-Path $pgoData 'merged.profdata'
        & $profdata merge -o $merged @($raw | ForEach-Object { $_.FullName })
        if ($LASTEXITCODE -ne 0) { throw "llvm-profdata merge failed ($LASTEXITCODE)." }
        Invoke-Cargo 'zen3' ($cpu + @('-C', "profile-use=$merged"))
        Write-Host "Built $(Join-Path $repo 'target\zen3\larp.exe') (znver3 with PGO from $($raw.Count) profile file(s))."
    }
}
