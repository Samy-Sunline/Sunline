@echo off
chcp 65001 >nul
rem Sunline performance lab: %1 repo, %2 game exe, %3 cache folder, %4 quick
set "Q="
if /i "%~4"=="quick" set "Q=-Quick"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0lab.ps1" -Repo "%~1" -Exe "%~2" -Cache "%~3" %Q%
