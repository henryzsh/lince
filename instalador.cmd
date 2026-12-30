@echo off
rem Gera o instalador em target\release\bundle\nsis. Precisa de Rust, Node e Build Tools da Microsoft.
cd /d "%~dp0"
cargo build --release -p destoa-agente || exit /b 1
cd app
npx --yes @tauri-apps/cli@2 build --config tauri.instalador.conf.json
