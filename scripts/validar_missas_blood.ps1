<#
.SYNOPSIS
    Valida em lote os JSONs de missa da biblioteca usando o blooddata (Blood).

.DESCRIPTION
    A camada de dados pesada roda em Blood (scripts\blood-data): este script
    apenas localiza a pasta de missas, compacta cada JSON em uma linha
    (NDJSON) num arquivo temporário e alimenta o blooddata.exe via stdin
    (modo --lote), imprimindo o resumo BatchSummary.

    Resolução da pasta de missas, nesta ordem:
      1. -BibliotecaDir (explícito)
      2. biblioteca-pasta.json ao lado do Catholic Lyrics instalado
         (%LOCALAPPDATA%\Programs\Catholic Lyrics) -> <caminho>\missas
      3. <repo>\biblioteca\missas

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts\validar_missas_blood.ps1
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts\validar_missas_blood.ps1 -BibliotecaDir "G:\...\biblioteca"
#>
param(
    [string]$BibliotecaDir = ""
)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$proj = Join-Path $PSScriptRoot "blood-data"
$exe = Join-Path $proj "blooddata.exe"

# --- pasta de missas -------------------------------------------------------
$missasDir = ""
if ($BibliotecaDir) {
    $missasDir = Join-Path $BibliotecaDir "missas"
} else {
    $cfg = Join-Path $env:LOCALAPPDATA "Programs\Catholic Lyrics\biblioteca-pasta.json"
    if (Test-Path $cfg) {
        $base = (Get-Content $cfg -Raw | ConvertFrom-Json).caminho
        if ($base) { $missasDir = Join-Path $base "missas" }
    }
    if (-not $missasDir -or -not (Test-Path $missasDir)) {
        $missasDir = Join-Path $root "biblioteca\missas"
    }
}
if (-not (Test-Path $missasDir)) {
    throw "Pasta de missas não encontrada: $missasDir (use -BibliotecaDir)."
}
Write-Output "Pasta de missas: $missasDir"

# --- binário Blood ---------------------------------------------------------
if (-not (Test-Path $exe)) {
    if (-not (Get-Command blood -ErrorAction SilentlyContinue)) {
        throw "blooddata.exe não encontrado e 'blood' não está no PATH. Instale o Blood/LLVM ou compile com: blood build blooddata.main -o blooddata.exe (em scripts\blood-data)."
    }
    Write-Output "Compilando blooddata.exe..."
    Push-Location $proj
    try { blood build blooddata.main -o blooddata.exe } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw "Falha ao compilar blooddata (exit $LASTEXITCODE)." }
}

# --- NDJSON temporário (um JSON compacto por linha, UTF-8 sem BOM) -------
$files = Get-ChildItem $missasDir -Recurse -Filter *.json -File
if ($files.Count -eq 0) { throw "Nenhum JSON encontrado em $missasDir." }
$tmp = Join-Path $env:TEMP ("blooddata-lote-" + [guid]::NewGuid().ToString("N") + ".ndjson")
try {
    $lines = foreach ($f in $files) {
        $obj = Get-Content $f.FullName -Raw -Encoding UTF8 | ConvertFrom-Json
        $obj | ConvertTo-Json -Compress -Depth 100
    }
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($tmp, ($lines -join "`n") + "`n", $utf8NoBom)
    Write-Output "Missas compactadas: $($files.Count) -> $tmp"

    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    cmd /c "`"$exe`" --lote < `"$tmp`""
    $code = $LASTEXITCODE
    $sw.Stop()
    Write-Output ("exit={0} elapsed_ms={1}" -f $code, $sw.ElapsedMilliseconds)
    exit $code
} finally {
    Remove-Item $tmp -Force -ErrorAction SilentlyContinue
}
