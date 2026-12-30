@echo off
rem Gera target\release\Lince_VERSAO_x64-setup.exe. Precisa de Rust, Build Tools da Microsoft e NSIS 3 (nsis.sourceforge.io).
setlocal
cd /d "%~dp0"
cargo build --release -p lince -p lince-agente || exit /b 1
set "NSIS=makensis.exe"
for %%p in ("%ProgramFiles(x86)%\NSIS\makensis.exe" "%LOCALAPPDATA%\tauri\NSIS-3.13\makensis.exe") do if exist %%p set "NSIS=%%~p"
"%NSIS%" /V2 /INPUTCHARSET UTF8 app\instalador.nsi
