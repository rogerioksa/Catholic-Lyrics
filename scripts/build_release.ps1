# Compila o Catholic Lyrics para distribuição/instalação:
#   1. cargo build --release
#   2. copia target\release\catholic-lyrics.exe para dist\catholic-lyrics.exe
#      (só se o app não estiver aberto)
#   3. compila o instalador Inno Setup (installer\CatholicLyrics.iss) para
#      dist\Catholic-Lyrics-Setup-<versão>.exe
#
# Uso:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build_release.ps1
#   (opcional) -IsccPath "C:\...\ISCC.exe"
param(
    [string]$IsccPath = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Output "==> cargo build --release"
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "Falha no cargo build --release" }

$src = Join-Path $root "target\release\catholic-lyrics.exe"
$dst = Join-Path $root "dist\catholic-lyrics.exe"
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $dst) | Out-Null
$running = Get-Process catholic-lyrics -ErrorAction SilentlyContinue
if ($running) {
    Write-Output "AVISO: Catholic Lyrics está aberto (PID(s) $($running.Id -join ', ')); dist\catholic-lyrics.exe não foi substituído."
} else {
    Copy-Item $src $dst -Force
    Write-Output "Executável copiado para $dst"
}

if (-not $IsccPath) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    )
    $IsccPath = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $IsccPath -or -not (Test-Path $IsccPath)) {
    # tenta o comando no PATH
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $IsccPath = $cmd.Source }
}
if (-not $IsccPath -or -not (Test-Path $IsccPath)) {
    Write-Output "AVISO: ISCC.exe (Inno Setup) não encontrado; instalador não foi gerado."
    Write-Output "Informe o caminho com -IsccPath ou instale o Inno Setup 6."
    exit 0
}

Write-Output "==> ISCC $IsccPath"
& $IsccPath (Join-Path $root "installer\CatholicLyrics.iss")
if ($LASTEXITCODE -ne 0) { throw "Falha ao compilar o instalador (ISCC exit $LASTEXITCODE)" }
Write-Output "Instalador gerado em dist\"
