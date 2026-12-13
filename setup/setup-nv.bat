@echo off
setlocal
chcp 65001 >nul
title Sunline - set up Darner
rem Builds Darner (formerly VIctory-NVIDIA: DLSS, frame generation) with our fixes beside Sunline: Git and Rust are needed.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\Darner"
rem Sunline passes the folder set in its settings
if not "%~1"=="" set "REPO=%~1"
if defined SUNLINE_ARG1 set "REPO=%SUNLINE_ARG1%"
set "COMMIT=aed329fad64cbb6f27219affd465728a5af74adf"
set "PATCH=%ROOT%\patches\darner-ours.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& pause& exit /b 1)
taskkill /f /im darner.exe >nul 2>&1
if exist "%REPO%\.git" git -C "%REPO%" fetch -q origin
git -C "%REPO%" cat-file -e %COMMIT% >nul 2>&1 || (
  if exist "%REPO%" rd /s /q "%REPO%"
  git -c core.autocrlf=false clone https://github.com/tyr0nsur/Darner "%REPO%" || (echo Download failed& pause& exit /b 1)
)
pushd "%REPO%"
git config core.autocrlf false
git reset -q --hard %COMMIT% || (echo Checkout failed& popd& pause& exit /b 1)
git clean -fdq -e nvidia-sdk -e mfg-unlocker -e target
git apply "%PATCH%" || (echo Patch failed& popd& pause& exit /b 1)
echo === Building - about 15-30 minutes the first time ===
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\setup\build-progress.ps1" -Repo "%REPO%" -Log "%LOGS%\darner-build.log" -Package darner || (echo Build failed - see logs\darner-build.log& popd& pause& exit /b 1)
echo %COMMIT% p16g> sunline-build.txt
popd
echo === Done. Press PLAY in Sunline ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
