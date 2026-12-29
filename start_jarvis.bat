@echo off
title JARVIS - Starting Python brain
py -3 brain/main.py config.toml
timeout /t 5 /nobreak > nul
echo.
title Starting Rust body
body\target\debug\jarvis-body.exe --config config.toml