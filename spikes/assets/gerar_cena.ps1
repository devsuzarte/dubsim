<#
.SYNOPSIS
  Gera a cena de teste própria das validações da Fase 0 (equivalente a gerar_cena.py).

.DESCRIPTION
  Saída em spikes\assets\out\cena-teste\ (ignorado pelo git): video.mp4 (H.264 1080p30,
  180 s, sem áudio, com número do quadro e tempo), me.wav (48 kHz estéreo com tom, ruído
  suave e cliques), scene.json (formato do ADR-0011 §5) e takes\ (entrada da V4).

  Precisa só do ffmpeg. Escolha automática do encoder H.264: libx264 (builds GPL),
  depois h264_mf (Media Foundation do Windows, disponível em builds LGPL que o incluam).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\gerar_cena.ps1 -Ffmpeg C:\ffmpeg\bin\ffmpeg.exe
#>
param(
    [string]$Ffmpeg = "ffmpeg",
    [string]$Encoder = "auto",
    [int]$Duracao = 180,
    [string]$Saida = ""
)

$ErrorActionPreference = "Stop"
$FPS = 30; $LARGURA = 1920; $ALTURA = 1080; $TAXA = 48000; $GOP = 60
$Inv = [Globalization.CultureInfo]::InvariantCulture
function Num([double]$x) { return $x.ToString($Inv) }

if ($Saida -eq "") { $Saida = Join-Path $PSScriptRoot "out\cena-teste" }
New-Item -ItemType Directory -Force -Path (Join-Path $Saida "takes") | Out-Null

function Executar([string[]]$ArgsFfmpeg, [string]$Pasta) {
    Write-Host ("$ ffmpeg " + ($ArgsFfmpeg -join " "))
    Push-Location $Pasta
    try {
        & $Ffmpeg @ArgsFfmpeg
        if ($LASTEXITCODE -ne 0) { throw "ffmpeg falhou (código $LASTEXITCODE)" }
    } finally { Pop-Location }
}

# Cliques a cada 10 s a partir de 5 s
$Cliques = @(); for ($s = 5; $s -lt $Duracao; $s += 10) { $Cliques += $s }

# Encoder
$lista = & $Ffmpeg -hide_banner -encoders 2>$null
$disp = @($lista | Where-Object { $_ -match '^\s*V' } | ForEach-Object { ($_.Trim() -split '\s+')[1] })
if ($Encoder -eq "auto") {
    $Encoder = @("libx264", "h264_mf", "h264_nvenc", "h264_qsv", "h264_amf") | Where-Object { $disp -contains $_ } | Select-Object -First 1
    if (-not $Encoder) {
        throw "Nenhum encoder H.264 neste ffmpeg. Use um build com h264_mf ou um build GPL só para gerar a cena de teste."
    }
} elseif ($disp -notcontains $Encoder) { throw "Encoder $Encoder não existe neste ffmpeg." }
Write-Host "Encoder H.264: $Encoder"

switch ($Encoder) {
    "libx264" { $ArgsEnc = @("-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-profile:v", "high", "-pix_fmt", "yuv420p") }
    "h264_mf" { $ArgsEnc = @("-c:v", "h264_mf", "-pix_fmt", "nv12", "-b:v", "8M") }
    default   { $ArgsEnc = @("-c:v", $Encoder, "-pix_fmt", "yuv420p", "-b:v", "8M") }
}
$ArgsEnc += @("-g", "$GOP", "-r", "$FPS")

# Texto: a fonte é copiada como fonte.ttf na pasta de saída (evita escapar "C:")
$filtros = & $Ffmpeg -hide_banner -filters 2>$null
$ComTexto = [bool]($filtros | Where-Object { ($_.Trim() -split '\s+')[1] -eq "drawtext" })
$Fonte = @("C:\Windows\Fonts\consola.ttf", "C:\Windows\Fonts\arial.ttf") | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($ComTexto -and $Fonte) { Copy-Item $Fonte (Join-Path $Saida "fonte.ttf") -Force } else { $ComTexto = $false }
if (-not $ComTexto) { Write-Warning "Sem drawtext ou sem fonte: o vídeo sai sem número do quadro." }

$quadrosClique = ($Cliques | ForEach-Object { 'eq(n\,' + ($_ * $FPS) + ')' }) -join '+'
$fv = "testsrc2=size=${LARGURA}x${ALTURA}:rate=${FPS}:duration=$Duracao"
if ($ComTexto) {
    $fv += ',drawbox=x=0:y=0:w=iw:h=300:color=black@0.85:t=fill,' +
           'drawtext=fontfile=fonte.ttf:fontsize=150:fontcolor=white:x=40:y=20:' +
           'text=''Q %{eif\:n\:d\:6}'',' +
           'drawtext=fontfile=fonte.ttf:fontsize=90:fontcolor=yellow:x=40:y=190:' +
           'text=''T %{eif\:n*1000/30\:d\:7} ms'''
}
$fv += ",drawbox=x=1400:y=0:w=520:h=300:color=white:t=fill:enable='$quadrosClique'"

Executar (@("-hide_banner", "-y", "-f", "lavfi", "-i", $fv, "-frames:v", "$($Duracao * $FPS)", "-an") + $ArgsEnc + @("-movflags", "+faststart", "video.mp4")) $Saida
Remove-Item (Join-Path $Saida "fonte.ttf") -ErrorAction SilentlyContinue

# me.wav: tom 220 Hz + ruído suave + clique 1 kHz de 10 ms
$cl = ($Cliques | ForEach-Object { 'between(t\,' + $_ + '\,' + (Num ($_ + 0.01)) + ')' }) -join '+'
$ea = "0.04*sin(2*PI*220*t)+0.01*(2*random(0)-1)+0.5*sin(2*PI*1000*t)*($cl)"
Executar @("-hide_banner", "-y", "-f", "lavfi", "-i", "aevalsrc=$ea|${ea}:s=${TAXA}:d=$Duracao", "-c:a", "pcm_s16le", "me.wav") $Saida

# scene.json (formato de dubsim-domain::Script + campos extras de teste)
$Falas = @(
    @{ id = "f1"; character = "capita"; start_ms = 12000; end_ms = 14500; text = "Não temos tempo. Liguem os motores!" },
    @{ id = "f2"; character = "piloto"; start_ms = 16000; end_ms = 17500; text = "Sim, senhora." },
    @{ id = "f3"; character = "capita"; start_ms = 40000; end_ms = 43000; text = "Rumo ao norte, velocidade máxima." },
    @{ id = "f4"; character = "piloto"; start_ms = 90000; end_ms = 92000; text = "Segurem-se!" },
    @{ id = "f5"; character = "capita"; start_ms = 150000; end_ms = 153000; text = "Chegamos. Desliguem tudo." }
) | Where-Object { $_.end_ms -le $Duracao * 1000 }

$Cena = [ordered]@{
    scene       = "cena-teste-fase0"
    version     = "1"
    duration_ms = $Duracao * 1000
    characters  = @(@{ id = "capita"; name = "Capitã" }, @{ id = "piloto"; name = "Piloto" })
    lines       = @($Falas | ForEach-Object { [ordered]@{ id = $_.id; character = $_.character; start_ms = $_.start_ms; end_ms = $_.end_ms; text = $_.text } })
    video       = [ordered]@{ arquivo = "video.mp4"; codec = "h264"; encoder = $Encoder; largura = $LARGURA; altura = $ALTURA; fps = $FPS; quadros = $Duracao * $FPS; gop = $GOP }
    audio       = [ordered]@{ me = "me.wav"; taxa_hz = $TAXA; canais = 2; formato = "pcm_s16le" }
    sincronia   = [ordered]@{
        descricao  = "clique de 1 kHz de 10 ms no me.wav e quadro com caixa branca no vídeo"
        cliques_ms = @($Cliques | ForEach-Object { $_ * 1000 })
        quadros    = @($Cliques | ForEach-Object { $_ * $FPS })
    }
}
$Utf8 = New-Object System.Text.UTF8Encoding($false)
[IO.File]::WriteAllText((Join-Path $Saida "scene.json"), ($Cena | ConvertTo-Json -Depth 6), $Utf8)

# Takes de teste (voz sintética mono 48 kHz) nas duas primeiras falas
$Takes = @(); $n = 0
foreach ($f in ($Falas | Select-Object -First 2)) {
    $n++
    $nome = "take-{0:D2}.wav" -f $n
    $dur = Num (($f.end_ms - $f.start_ms) / 1000.0)
    $freq = 300 + 120 * $n
    $et = "0.3*sin(2*PI*$freq*t+3*sin(2*PI*5*t))*min(1\,t*10)*min(1\,($dur-t)*10)"
    Executar @("-hide_banner", "-y", "-f", "lavfi", "-i", "aevalsrc=${et}:s=${TAXA}:d=${dur}:c=mono", "-c:a", "pcm_s16le", $nome) (Join-Path $Saida "takes")
    $Takes += [ordered]@{ arquivo = $nome; fala = $f.id; inicio_ms = $f.start_ms; ganho_db = 0.0 }
}
[IO.File]::WriteAllText((Join-Path $Saida "takes\takes.json"), (@{ takes = $Takes } | ConvertTo-Json -Depth 4), $Utf8)

Write-Host "`nCena de teste gerada em $Saida"
