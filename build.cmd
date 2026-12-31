@echo off
rem Needs Rust: https://rustup.rs  (no Visual Studio required with the x86_64-pc-windows-gnu toolchain)
cd /d "%~dp0"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
cargo build --release || exit /b 1
copy /y target\release\TaskbarStats.exe TaskbarStats.exe >nul
