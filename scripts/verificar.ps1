<#
  Verificação local equivalente ao CI (.github/workflows/ci.yml), para usar enquanto o projeto
  não tem repositório remoto. Para no primeiro erro.

  Como usar (na raiz do projeto):
    powershell -ExecutionPolicy Bypass -File scripts\verificar.ps1            # tudo, incluindo o instalador
    powershell -ExecutionPolicy Bypass -File scripts\verificar.ps1 -SemInstalador
#>
param([switch]$SemInstalador)

$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
Set-Location $raiz

function Etapa($nome, [scriptblock]$acao) {
    Write-Host "`n==> $nome" -ForegroundColor Cyan
    & $acao
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FALHOU: $nome (código $LASTEXITCODE)" -ForegroundColor Red
        exit $LASTEXITCODE
    }
}

Etapa 'FFmpeg do sidecar (baixa se faltar)' { powershell -ExecutionPolicy Bypass -File (Join-Path $raiz 'scripts\baixar-ffmpeg.ps1') }
# Os testes de dubsim-media usam o FFmpeg do sidecar.
$env:DUBSIM_FFMPEG = Join-Path $raiz 'apps\desktop\src-tauri\binaries\ffmpeg-x86_64-pc-windows-msvc.exe'
Etapa 'Formatação (cargo fmt)' { cargo fmt --all -- --check }
Etapa 'Lint do núcleo (clippy)' { cargo clippy --all-targets -- -D warnings }
Etapa 'Testes do núcleo' { cargo test }

Set-Location (Join-Path $raiz 'apps\desktop')
Etapa 'Dependências da interface (npm ci)' { npm ci }
Etapa 'Tipos (tsc)' { npm run typecheck }
Etapa 'Testes da interface (vitest)' { npm test }
Set-Location $raiz
Etapa 'Lint do shell Tauri' { cargo clippy -p dubsim-desktop -- -D warnings }

if (-not $SemInstalador) {
    Set-Location (Join-Path $raiz 'apps\desktop')
    Etapa 'Build e instalador NSIS' { npm run tauri build }
    Set-Location $raiz
    Write-Host "`nInstalador gerado em: target\release\bundle\nsis\" -ForegroundColor Green
}

Write-Host "`nTudo certo." -ForegroundColor Green
