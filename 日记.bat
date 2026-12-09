@echo off
setlocal
set "APP=D:\diary-target\release\diary.exe"

if not exist "%APP%" goto missing

start "" "%APP%"
exit /b 0

:missing
echo [ERROR] Not found: %APP%
echo.
echo Build it first, from the repo root:
echo   scripts\build.bat
echo.
echo That runs: npx tauri build --no-bundle
echo and writes the exe to D:\diary-target\release\
echo.
pause
exit /b 1
