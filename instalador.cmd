@echo off
rem Com "assinado", usa os programas que já estão em target\release, sem compilar de novo.
rem Gera target\release\Lince_VERSAO_x64-setup.exe. Precisa de Rust, Build Tools da Microsoft e NSIS 3 (nsis.sourceforge.io).
setlocal
cd /d "%~dp0"
set "D="
if "%~1"=="assinado" (set "D=/DASSINADO") else (cargo build --release --locked -p lince -p lince-agente || exit /b 1)
set "NSIS=makensis.exe"
for %%p in ("%ProgramFiles(x86)%\NSIS\makensis.exe" "%LOCALAPPDATA%\tauri\NSIS-3.13\makensis.exe") do if exist %%p set "NSIS=%%~p"
"%NSIS%" /V2 %D% /INPUTCHARSET UTF8 app\instalador.nsi
