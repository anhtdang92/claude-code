# Monta o pacote de uma versão do AconteseNvidia v1.1:
#   AconteseNvidia.exe + engine/larp.exe + engine/shader-replace/*.dxil + LEIA-ME.txt
# e assinatura opcional (.zip.sig) ECDSA P-256 feita com a chave privada.
#
# Uso (depois de `cargo build --release -p larp -p acontese`):
#   powershell -ExecutionPolicy Bypass -File scripts\empacotar-acontese.ps1 [-Chave <acontese-chave-privada.bin>]
param(
    [string]$Chave = '',
    [string]$Launcher = 'target\release\AconteseNvidia.exe',
    [string]$Motor = 'target\release\larp.exe',
    [string]$Shaders = 'target\shader-replace',
    [string]$Fundos = '',
    [string]$Saida = 'dist',
    [string]$Versao = ''
)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot

if (-not $Versao) {
    $linha = Select-String -Path (Join-Path $raiz 'apps\acontese\Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $linha) { throw 'não achei a versão em apps\acontese\Cargo.toml' }
    $Versao = $linha.Matches[0].Groups[1].Value
}
foreach ($arquivo in @($Launcher, $Motor)) {
    if (-not (Test-Path -LiteralPath $arquivo)) { throw "não achei $arquivo" }
}
if ($Chave -and -not (Test-Path -LiteralPath $Chave)) { throw "não achei $Chave" }
$Launcher = (Resolve-Path -LiteralPath $Launcher).Path
$Motor = (Resolve-Path -LiteralPath $Motor).Path
if ($Chave) { $Chave = (Resolve-Path -LiteralPath $Chave).Path }

New-Item -ItemType Directory -Force $Saida | Out-Null
$Saida = (Resolve-Path -LiteralPath $Saida).Path
$zip = Join-Path $Saida "AconteseNvidia-v$Versao.zip"
$sig = "$zip.sig"
foreach ($velho in @($zip, $sig, "$sig.erro.txt")) { if (Test-Path -LiteralPath $velho) { Remove-Item -LiteralPath $velho } }

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$Repo = ''
$fonte = Join-Path $PSScriptRoot '..\apps\acontese\src\atualizar.rs'
if (Test-Path -LiteralPath $fonte) {
    $m = Select-String -LiteralPath $fonte -Pattern 'pub const REPO: &str = "([^"]*)";' | Select-Object -First 1
    if ($m) { $Repo = $m.Matches[0].Groups[1].Value }
}
$codigo = if ($Repo) {
    "Código aberto (GPL-3.0-or-later): https://github.com/$Repo/tree/v$Versao`r`nAs próximas versões chegam direto pelo botão ATUALIZAR."
} else { '' }

$leiame = @"
AconteseNvidia v$Versao (Motor LARP)
$(if ($Repo) { "https://github.com/$Repo" })

1. Extraia TUDO deste zip numa pasta própria no seu SSD:
     AconteseNvidia.exe          o launcher (logo oficial AN)
     engine\larp.exe             o motor LARP
     engine\shader-replace\      shaders otimizados
     fundos\                     wallpapers opcionais no rodízio do launcher
     docs\primeiros-passos.md    guia ilustrado de primeiros passos
2. Abra o AconteseNvidia.exe e siga o Assistente de Primeiros Passos:
   - Selecione a pasta do seu jogo (onde fica game_scarlett_master.exe + data\ttdb\graphics\ttdb_graphics.ttpf).
   - Escolha o perfil para o seu PC e clique em "Corrigir Tudo Automaticamente".
   - Opcional (recomendado): clique em "Pré-carregar Shaders" na 1ª vez.
3. Clique em JOGAR.

Tudo fica portátil nesta pasta (AconteseNvidia.toml, cache\, data\, logs\, fundos\).
Créditos (GPL-3.0-or-later): LARP (gamingwithhomie), VIctory (Marvisak), VIctory-NVIDIA (trustno1-coder), Darner (tyr0nsur), XCL (ivall, GPL-2.0-only), baianoleek, badDevelopper (VIctory Brasil) e comunidade.
$codigo

Requisitos: Windows 11 ou Windows 10 (64 bits, 1909+), GPU compatível (RTX recomendada) e sua cópia legítima do jogo (Xbox Series 1.0.2.1).
Nada do jogo vem neste pacote.
"@ -replace "`r?`n", "`r`n"

$arquivo = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
$qtdShaders = 0
$qtdFundos = 0
try {
    $nivel = [System.IO.Compression.CompressionLevel]::Optimal
    [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo, $Launcher, 'AconteseNvidia.exe', $nivel)
    [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo, $Motor, 'engine/larp.exe', $nivel)
    if (Test-Path -LiteralPath $Shaders) {
        $shadersRaiz = (Resolve-Path -LiteralPath $Shaders).Path.TrimEnd('\', '/')
        Get-ChildItem -LiteralPath $shadersRaiz -Recurse -File | Where-Object { $_.Extension -in '.dxil', '.views', '.interface', '.txt' } | ForEach-Object {
            $rel = $_.FullName.Substring($shadersRaiz.Length).TrimStart('\', '/') -replace '\\', '/'
            [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo, $_.FullName, "engine/shader-replace/$rel", $nivel)
            $qtdShaders++
        }
    }
    if ($Fundos -and (Test-Path -LiteralPath $Fundos)) {
        Get-ChildItem -LiteralPath $Fundos -File | Where-Object { $_.Extension.ToLowerInvariant() -in '.png', '.jpg', '.jpeg' } | ForEach-Object {
            [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo, $_.FullName, "fundos/$($_.Name)", $nivel)
            $qtdFundos++
        }
    }
    $guia = Join-Path $raiz 'docs\primeiros-passos.md'
    if (Test-Path -LiteralPath $guia) {
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($arquivo, $guia, 'docs/primeiros-passos.md', $nivel)
    }
    $escritor = New-Object System.IO.StreamWriter(($arquivo.CreateEntry('LEIA-ME.txt', $nivel).Open()), (New-Object System.Text.UTF8Encoding($true)))
    $escritor.Write($leiame)
    $escritor.Dispose()
} finally {
    $arquivo.Dispose()
}

if ($Chave) {
    $p = Start-Process -FilePath $Launcher -ArgumentList @('--assinar', "`"$zip`"", "`"$Chave`"") -Wait -PassThru
    if ($p.ExitCode -ne 0 -or -not (Test-Path -LiteralPath $sig)) {
        $erro = if (Test-Path -LiteralPath "$sig.erro.txt") { Get-Content -Raw -LiteralPath "$sig.erro.txt" } else { "código $($p.ExitCode)" }
        throw "a assinatura falhou: $erro"
    }
    $p = Start-Process -FilePath $Launcher -ArgumentList @('--conferir', "`"$zip`"") -Wait -PassThru
    if ($p.ExitCode -ne 0) {
        $erro = if (Test-Path -LiteralPath "$sig.erro.txt") { Get-Content -Raw -LiteralPath "$sig.erro.txt" } else { "código $($p.ExitCode)" }
        Remove-Item -LiteralPath $sig
        throw "a assinatura não confere com a chave pública do launcher: $erro"
    }
}

$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash
''
"Pacote da versão $Versao pronto ($qtdShaders shaders, $qtdFundos fundos incluídos):"
"  $zip ($([math]::Round((Get-Item -LiteralPath $zip).Length / 1MB, 1)) MB, SHA-256 $hash)"
if ($Chave) { "  $sig (conferida com a chave pública do launcher)" }
