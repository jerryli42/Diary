@echo off
setlocal
set "APP=D:\diary-target\release\diary.exe"

if not exist "%APP%" goto missing

start "" "%APP%"
exit /b 0

:missing
echo [ERROR] Not found: %APP%
echo.
echo Build it first:
echo   cd /d "%~dp0src-tauri"
echo   set RUSTUP_HOME=D:\rustup
echo   set CARGO_HOME=D:\cargo
echo   set PATH=D:\cargo\bin;D:\msys2\ucrt64\bin;%%PATH%%
echo   cargo build --release
echo.
pause
exit /b 1
