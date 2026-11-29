<#
  Instala os pré-requisitos para compilar e rodar o Simulador de Dublagem no Windows 10/11
  (ADR-0011 §12): Microsoft C++ Build Tools (carga "Desktop development with C++"), Rust (rustup)
  e Node.js LTS. O WebView2 já vem no Windows 11 e no Windows 10 atualizado.

  Como usar (PowerShell):
    powershell -ExecutionPolicy Bypass -File scripts\instalar-prerequisitos.ps1

  O instalador do Visual Studio pede elevação (UAC); aceite quando aparecer.
  Feche e reabra o terminal no fim, para o PATH novo valer.

  Fontes dos identificadores do winget:
  - Tauri v2, pré-requisitos (C++ Build Tools, WebView2, Rust): https://v2.tauri.app/start/prerequisites
  - Microsoft.VisualStudio.2022.BuildTools com --override e a carga Microsoft.VisualStudio.Workload.VCTools
    ("Desktop development with C++"): https://gist.github.com/milnak/67e5b7bf036c26827a8eee2911028e37
    e https://rust-lang.github.io/rustup/installation/windows-msvc.html
  - Rustlang.Rustup: https://zenn.dev/atsushifx/articles/develop-lang-rust-install?locale=en
  - OpenJS.NodeJS.LTS: https://winget.ragerworks.com/package/OpenJS.NodeJS.LTS
#>

$ErrorActionPreference = 'Stop'

function Passo($texto) { Write-Host "`n==> $texto" -ForegroundColor Cyan }
function Tem($comando) { return [bool](Get-Command $comando -ErrorAction SilentlyContinue) }

if (-not (Tem 'winget')) {
    Write-Host 'O winget não foi encontrado. Instale o "Instalador de Aplicativo" pela Microsoft Store e rode este script de novo.' -ForegroundColor Red
    exit 1
}

# 1. Microsoft C++ Build Tools
Passo '1/3 Microsoft C++ Build Tools (Desktop development with C++)'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$temVC = $false
if (Test-Path $vswhere) {
    $caminho = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    $temVC = [bool]$caminho
}
if ($temVC) {
    Write-Host 'Já instalado. Pulando.'
} else {
    Write-Host 'Instalando (pode levar de 10 a 30 minutos e pedir permissão de administrador)...'
    winget install --id Microsoft.VisualStudio.2022.BuildTools -e --source winget `
        --accept-package-agreements --accept-source-agreements `
        --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
    if ($LASTEXITCODE -ne 0) {
        $hex = '0x{0:X8}' -f ([int64]$LASTEXITCODE -band 0xFFFFFFFF)
        Write-Host "A instalação do Build Tools falhou (código $hex)." -ForegroundColor Red
        if ($hex -eq '0x80070070') {
            Write-Host 'Esse código é ERROR_DISK_FULL: falta espaço em disco. Libere espaço no C: e rode o script de novo.' -ForegroundColor Red
        }
        $livre = [math]::Round((Get-PSDrive C).Free / 1GB, 1)
        Write-Host "Espaço livre no C: $livre GB" -ForegroundColor Yellow
    }
}

# 2. Rust (rustup)
Passo '2/3 Rust (rustup)'
if (Tem 'rustup') {
    Write-Host 'rustup já instalado. Atualizando a toolchain estável...'
    rustup update stable
} else {
    winget install --id Rustlang.Rustup -e --source winget --accept-package-agreements --accept-source-agreements
}

# 3. Node.js LTS
Passo '3/3 Node.js LTS'
if (Tem 'node') {
    Write-Host "Node.js já instalado: $(node --version)"
} else {
    winget install --id OpenJS.NodeJS.LTS -e --source winget --accept-package-agreements --accept-source-agreements
}

# Recarrega o PATH desta sessão para conferir as versões
$env:Path = [System.Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [System.Environment]::GetEnvironmentVariable('Path', 'User')

Passo 'Conferência (cole este resultado na conversa)'
$linker = $null
if (Test-Path $vswhere) {
    $linker = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\link.exe' | Select-Object -First 1
}
if ($linker) { Write-Host ("{0,-18} {1}" -f 'link.exe (MSVC)', $linker) }
else { Write-Host ("{0,-18} NÃO ENCONTRADO (o Rust não compila sem ele; veja o erro do passo 1)" -f 'link.exe (MSVC)') -ForegroundColor Yellow }
foreach ($c in @('rustc --version', 'cargo --version', 'node --version', 'npm --version')) {
    try { Write-Host ("{0,-18} {1}" -f $c, (Invoke-Expression $c)) }
    catch { Write-Host ("{0,-18} NÃO ENCONTRADO (feche e reabra o terminal e tente de novo)" -f $c) -ForegroundColor Yellow }
}
