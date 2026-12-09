@echo off
setlocal

rem Release build with the frontend embedded. Output: D:\diary-target\release\diary.exe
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
echo [build] repo root: %CD%
echo [build] running: npx tauri build --no-bundle
call npx tauri build --no-bundle
set "RC=%ERRORLEVEL%"
popd

if not "%RC%"=="0" goto :failed

echo.
echo [build] OK
if exist "D:\diary-target\release\diary.exe" (
  echo [build] exe: D:\diary-target\release\diary.exe
) else (
  echo [WARN] expected exe not found: D:\diary-target\release\diary.exe
  echo [WARN] check [build] target-dir in src-tauri\.cargo\config.toml
)
exit /b 0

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

:failed
echo.
echo [ERROR] build failed (exit code %RC%)
exit /b %RC%
