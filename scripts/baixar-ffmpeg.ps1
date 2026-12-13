<#
  Baixa o FFmpeg LGPL (win64) usado como sidecar pelo app e coloca em
  apps\desktop\src-tauri\binaries com os nomes que o Tauri exige.

  Fonte: https://github.com/BtbN/FFmpeg-Builds (releases "latest"). A variante "lgpl" não
  contém libx264/x265 (README do BtbN). O app só copia o vídeo e codifica o áudio em AAC
  nativo, então não precisa deles.
  Uso: scripts\baixar-ffmpeg.ps1 [-Forcar]
#>
param([switch]$Forcar)
$ErrorActionPreference = 'Stop'

$raiz = Split-Path -Parent $PSScriptRoot
$destino = Join-Path $raiz 'apps\desktop\src-tauri\binaries'
$alvo = 'x86_64-pc-windows-msvc'
$ffmpegDestino = Join-Path $destino "ffmpeg-$alvo.exe"
$ffprobeDestino = Join-Path $destino "ffprobe-$alvo.exe"

if ((Test-Path $ffmpegDestino) -and (Test-Path $ffprobeDestino) -and -not $Forcar) {
    Write-Host 'FFmpeg já está em binaries. Use -Forcar para baixar de novo.'
    exit 0
}

Write-Host '==> Procurando o build LGPL win64 mais recente do BtbN...'
# O repositório mudou de BtbN/FFmpeg-Builds para FFmpeg-Builds/FFmpeg-Builds (a API redireciona).
$cabecalhos = @{ 'User-Agent' = 'dubsim' }
if ($env:GITHUB_TOKEN) { $cabecalhos['Authorization'] = "Bearer $env:GITHUB_TOKEN" }
$release = Invoke-RestMethod -Uri 'https://api.github.com/repos/FFmpeg-Builds/FFmpeg-Builds/releases/latest' -Headers $cabecalhos
$asset = $release.assets |
    Where-Object { $_.name -match '^ffmpeg-n[0-9.]+-.*-win64-lgpl-[0-9.]+\.zip$' } |
    Sort-Object { [version]($_.name -replace '^.*-lgpl-([0-9.]+)\.zip$', '$1') } -Descending |
    Select-Object -First 1
if (-not $asset) {
    Write-Host 'Não encontrei o pacote LGPL win64 (não "shared") no release latest.' -ForegroundColor Red
    Write-Host 'Baixe manualmente em https://github.com/BtbN/FFmpeg-Builds/releases e copie ffmpeg.exe e ffprobe.exe para:' -ForegroundColor Yellow
    Write-Host "  $ffmpegDestino"
    Write-Host "  $ffprobeDestino"
    exit 1
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("dubsim-ffmpeg-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $zip = Join-Path $tmp $asset.name
    Write-Host "==> Baixando $($asset.name)..."
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip
    Expand-Archive -Path $zip -DestinationPath $tmp
    $bin = Get-ChildItem -Path $tmp -Recurse -Filter 'ffmpeg.exe' | Select-Object -First 1
    if (-not $bin) { throw 'ffmpeg.exe não encontrado no pacote.' }
    New-Item -ItemType Directory -Force -Path $destino | Out-Null
    Copy-Item $bin.FullName $ffmpegDestino -Force
    Copy-Item (Join-Path $bin.DirectoryName 'ffprobe.exe') $ffprobeDestino -Force
    Set-Content -Path (Join-Path $destino 'ORIGEM-FFMPEG.txt') -Encoding UTF8 -Value @(
        "Pacote: $($asset.name)",
        "URL: $($asset.browser_download_url)",
        "Baixado em: $(Get-Date -Format s)"
    )
    Write-Host '==> Pronto:' -ForegroundColor Green
    & $ffmpegDestino -hide_banner -version | Select-Object -First 1
} finally {
    Remove-Item -Recurse -Force $tmp
}
