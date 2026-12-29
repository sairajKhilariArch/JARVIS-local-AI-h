@echo off
setlocal EnableExtensions DisableDelayedExpansion
title JARVIS - Rust HUD
cd /d "%~dp0"
if errorlevel 1 goto folder_error
set "ROOT=%CD%"
set "MANIFEST=%ROOT%\gui\Cargo.toml"
set "CARGO_TARGET_DIR=%ROOT%\gui\target"
set "JARVIS_EXE=%CARGO_TARGET_DIR%\release\jarvis-gui.exe"

echo.
echo ==========================================
echo        JARVIS - RUST HUD LAUNCHER
echo ==========================================
echo.

if not exist "%MANIFEST%" goto missing_gui

where cargo >nul 2>&1
if not errorlevel 1 goto build

if exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    goto build
)

where rustup >nul 2>&1
if not errorlevel 1 goto setup_rust

echo [SETUP] Rust is missing. Attempting automatic installation...
where winget >nul 2>&1
if errorlevel 1 goto missing_winget
call winget install --id Rustlang.Rustup --exact --accept-package-agreements --accept-source-agreements
if errorlevel 1 goto rust_install_failed

set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where rustup >nul 2>&1
if errorlevel 1 goto restart_required

:setup_rust
echo [SETUP] Preparing the stable Rust toolchain...
call rustup default stable
if errorlevel 1 goto rust_install_failed
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo >nul 2>&1
if errorlevel 1 goto restart_required

:build
where cargo >nul 2>&1
if errorlevel 1 goto restart_required
echo [BUILD] Building the local Rust Body...
call cargo build --manifest-path "%ROOT%\body\Cargo.toml"
if errorlevel 1 goto build_failed

echo [BUILD] Building the latest local Rust HUD...
echo First launch can take several minutes. Later launches reuse the build cache.
call cargo build --release --manifest-path "%MANIFEST%"
if errorlevel 1 goto build_failed
if not exist "%JARVIS_EXE%" goto missing_exe

echo.
echo [START] Launching JARVIS...
echo.
"%JARVIS_EXE%" %*
set "APP_EXIT=%ERRORLEVEL%"
if not "%APP_EXIT%"=="0" goto app_failed
exit /b 0

:folder_error
echo [ERROR] Could not open the JARVIS project directory.
goto fail

:missing_gui
echo [ERROR] The Rust GUI is not present at:
echo %MANIFEST%
echo Update this checkout from the correct JARVIS repository and try again.
goto fail

:missing_winget
echo [ERROR] Rust is missing and Windows Package Manager is unavailable.
echo Install Rust from https://rustup.rs/ and run this BAT file again.
goto fail

:rust_install_failed
echo [ERROR] Rust installation or toolchain setup failed.
echo Check the output above. A Windows C++ build tools installation may also be required.
goto fail

:restart_required
echo [ERROR] Rust was installed but is not available in this terminal yet.
echo Close this terminal and run start_jarvis.bat again.
goto fail

:build_failed
echo.
echo [ERROR] The Rust HUD build failed. JARVIS was not started.
echo Check the compiler output above. Do not close this window until you read it.
goto fail

:missing_exe
echo [ERROR] The build completed but the JARVIS executable was not found:
echo %JARVIS_EXE%
goto fail

:app_failed
echo.
echo [ERROR] JARVIS exited with code %APP_EXIT%.
echo Check the application output above.
goto fail

:fail
echo.
pause
exit /b 1
