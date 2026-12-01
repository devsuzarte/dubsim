@echo off
rem Gera o instalador do Simulador de Dublagem (NSIS) e copia para a pasta "instalador".
rem Uso: clique duas vezes neste arquivo (ou rode na raiz do projeto).
chcp 65001 >nul
setlocal
cd /d "%~dp0.."
set RAIZ=%CD%

echo.
echo ==^> FFmpeg do instalador (baixa se faltar)
powershell -ExecutionPolicy Bypass -File "%RAIZ%\scripts\baixar-ffmpeg.ps1" || goto :erro

echo.
echo ==^> Dependencias da interface (npm install)
cd /d "%RAIZ%\apps\desktop"
call npm install || goto :erro

echo.
echo ==^> Build e instalador (npm run tauri build) - leva alguns minutos
call npm run tauri build || goto :erro

cd /d "%RAIZ%"
if not exist "%RAIZ%\instalador" mkdir "%RAIZ%\instalador"
copy /y "%RAIZ%\target\release\bundle\nsis\*-setup.exe" "%RAIZ%\instalador\" >nul || goto :erro
echo.
echo Instalador pronto em: %RAIZ%\instalador
start "" "%RAIZ%\instalador"
echo.
pause
exit /b 0

:erro
echo.
echo FALHOU. Veja a mensagem acima.
pause
exit /b 1
