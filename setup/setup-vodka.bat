@echo off
setlocal
chcp 65001 >nul
title Sunline - build Vodka (for the Sunline release)
rem Builds Vodka (skuza-oss/vodka) with our fixes beside Sunline. Sunline itself never runs this:
rem the engines come built inside the Sunline download. Git and Rust are needed here.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\Vodka"
if not "%~1"=="" set "REPO=%~1"
set "DARNER=%ROOT%\Darner"
if not exist "%DARNER%\target\release\D3D12" set "DARNER=%ROOT%\VIctory-NVIDIA"
rem %2: the Darner folder Sunline uses (its D3D12 runtime is shared).
if not "%~2"=="" set "DARNER=%~2"
set "COMMIT=ad61e45734ef790fe2de3f16e425eb566e48fc2d"
set "PATCH=%ROOT%\patches\vodka-ours.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
set "OUT=%LOGS%\vodka-setup.txt"
echo %DATE% %TIME% REPO=%REPO% DARNER=%DARNER%> "%OUT%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& echo git missing>> "%OUT%"& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& echo cargo missing>> "%OUT%"& pause& exit /b 1)
taskkill /f /im vodka.exe >nul 2>&1
if exist "%REPO%\.git" git -C "%REPO%" fetch -q origin
git -C "%REPO%" cat-file -e %COMMIT% >nul 2>&1 || (
  if exist "%REPO%" rd /s /q "%REPO%"
  git -c core.autocrlf=false clone https://github.com/skuza-oss/vodka "%REPO%" 2>> "%OUT%" || (echo Download failed& echo clone failed>> "%OUT%"& pause& exit /b 1)
)
pushd "%REPO%"
git config core.autocrlf false
git reset -q --hard %COMMIT% 2>> "%OUT%" || (echo Checkout failed& echo checkout failed>> "%OUT%"& popd& pause& exit /b 1)
git clean -fdq -e target
git apply "%PATCH%" 2>> "%OUT%" || (echo Patch failed& echo patch failed>> "%OUT%"& popd& pause& exit /b 1)
echo === Building Vodka - about 20-40 minutes the first time ===
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\setup\build-progress.ps1" -Repo "%REPO%" -Log "%LOGS%\vodka-build.log" -Package larp || (echo Build failed - see logs\vodka-build.log& echo build failed>> "%OUT%"& popd& pause& exit /b 1)
rem NVIDIA's Streamline and DLSS files stay in Darner's folder: Sunline points Vodka to them.
set "BIN=%REPO%\target\release"
rem The replacement shaders beside vodka.exe, where it looks for them (as in its release zip).
if exist "%REPO%\target\shader-replace" robocopy "%REPO%\target\shader-replace" "%BIN%\shader-replace" /mir /njh /njs /nfl /ndl >nul
rem Vodka needs its own runtimes: Microsoft's D3D12 1.620 (Darner's 1.614 lacks the buffer views it makes),
rem NVIDIA's Streamline 2.14.16 and DLSS 310.9.16 (Darner's older ones made the card stop once DLSS started).
rem Taken by Vodka's own script from their publishers, each checked by its hash and signature.
if exist "%BIN%\D3D12" rmdir /s /q "%BIN%\D3D12"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%REPO%\scripts\get-runtimes.ps1' -Destination '%BIN%' -Components D3D12,DLSS,Streamline" >> "%OUT%" 2>&1 || (echo Runtime download failed& echo runtimes failed>> "%OUT%"& popd& pause& exit /b 1)
if not exist "%BIN%\vodka.exe" (echo vodka.exe is missing after the build& echo no exe>> "%OUT%"& popd& pause& exit /b 1)
echo %COMMIT% v7> sunline-build.txt
echo built>> "%OUT%"
popd
echo === Done. Choose Vodka in Sunline and press PLAY ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
