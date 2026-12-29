@echo off
setlocal
title JARVIS - Legacy Python
cd /d "%~dp0"
if not exist ".venv\Scripts\python.exe" (
    echo [ERROR] The JARVIS Python virtual environment is missing.
    pause
    exit /b 1
)
.venv\Scripts\python.exe brain\run.py %*
set "APP_EXIT=%ERRORLEVEL%"
if not "%APP_EXIT%"=="0" pause
exit /b %APP_EXIT%
