@echo off
setlocal

rem Desktop dev mode: tauri starts `npm run dev` (Vite on port 1420) and opens the app window.
rem Repo root = parent folder of this script (%~dp0 ends with a backslash).

set "ROOT=%~dp0.."

rem Rust lives on D: with the GNU toolchain (no MSVC).
set "RUSTUP_HOME=D:\rustup"
set "CARGO_HOME=D:\cargo"
set "PATH=D:\cargo\bin;D:\msys2\ucrt64\bin;%PATH%"

if not exist "D:\cargo\bin\cargo.exe" goto :nocargo
if not exist "%~dp0..\node_modules" goto :nonpm
where npx >nul 2>nul
if errorlevel 1 goto :nonpx

pushd "%ROOT%"
echo [dev] repo root: %CD%
echo [dev] running: npx tauri dev   (Vite: http://localhost:1420)
echo [dev] press Ctrl+C to stop
call npx tauri dev
set "RC=%ERRORLEVEL%"
popd

exit /b %RC%

:nocargo
echo [ERROR] cargo not found: D:\cargo\bin\cargo.exe
echo.
echo Install the Rust GNU toolchain under D:\cargo, or edit RUSTUP_HOME / CARGO_HOME / PATH
echo at the top of this script.
exit /b 1

:nonpm
echo [ERROR] dependencies not installed: %~dp0..\node_modules
echo.
echo Run "npm install" in the repo root first.
exit /b 1

:nonpx
echo [ERROR] npx not found in PATH.
echo.
echo Install Node.js, or add its bin directory to PATH before running this script.
exit /b 1
