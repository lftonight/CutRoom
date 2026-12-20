@echo off
if exist "%~dp0cutroom.exe" (
    start "" "%~dp0cutroom.exe" %*
) else if exist "%~dp0src-tauri\target\release\cutroom.exe" (
    start "" "%~dp0src-tauri\target\release\cutroom.exe" %*
) else (
    echo CutRoom executable not found. Build with: scripts\build.ps1 -Mode release
    pause
)
