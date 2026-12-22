@echo off
setlocal
chcp 65001 >nul
title Sunline - build Vodka 2.0 (for the Sunline release)
rem Builds Vodka 2.0: Vodka (skuza-oss/vodka) v0.9.0-rc.4 with our fixes, beside Sunline in Vodka2, for
rem NVIDIA and AMD Radeon cards alike (Sunline's only Vodka). Sunline itself
rem never runs this: the engines come built inside the Sunline download. Git and Rust are needed here.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\Vodka2"
if not "%~1"=="" set "REPO=%~1"
set "DARNER=%ROOT%\Darner"
if not exist "%DARNER%\target\release\D3D12" set "DARNER=%ROOT%\VIctory-NVIDIA"
rem %2: the Darner folder Sunline uses (its D3D12 runtime is shared).
if not "%~2"=="" set "DARNER=%~2"
set "COMMIT=2c103816123d2fb1e4d79acba11674e3e5d9d4dc"
set "PATCH=%ROOT%\patches\vodka2-ours.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
set "OUT=%LOGS%\vodka2-setup.txt"
echo %DATE% %TIME% REPO=%REPO% DARNER=%DARNER%> "%OUT%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& echo git missing>> "%OUT%"& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& echo cargo missing>> "%OUT%"& pause& exit /b 1)
if exist "%REPO%\.git" git -C "%REPO%" fetch -q --tags origin
git -C "%REPO%" cat-file -e %COMMIT% >nul 2>&1 || (
  if exist "%REPO%" rd /s /q "%REPO%"
  git -c core.autocrlf=false clone https://github.com/skuza-oss/vodka "%REPO%" 2>> "%OUT%" || (echo Download failed& echo clone failed>> "%OUT%"& pause& exit /b 1)
)
pushd "%REPO%"
git config core.autocrlf false
git reset -q --hard %COMMIT% 2>> "%OUT%" || (echo Checkout failed& echo checkout failed>> "%OUT%"& popd& pause& exit /b 1)
git clean -fdq -e target
git apply "%PATCH%" 2>> "%OUT%" || (echo Patch failed& echo patch failed>> "%OUT%"& popd& pause& exit /b 1)
echo === Building Vodka 2.0 - about 20-40 minutes the first time ===
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\setup\build-progress.ps1" -Repo "%REPO%" -Log "%LOGS%\vodka2-build.log" -Package larp || (echo Build failed - see logs\vodka2-build.log& echo build failed>> "%OUT%"& popd& pause& exit /b 1)
set "BIN=%REPO%\target\release"
rem The replacement shaders beside vodka.exe, where it looks for them (as in its release zip), with
rem every file of each (v0.7.2's .cbvs, .srvs, .tsrvs and .tuavs binding files among them).
if exist "%REPO%\target\shader-replace" robocopy "%REPO%\target\shader-replace" "%BIN%\shader-replace" /mir /njh /njs /nfl /ndl >nul
rem Its runtimes for both makes of card: Microsoft's D3D12 1.620, NVIDIA's Streamline and DLSS (in
rem streamline\ and dlss\), AMD's FidelityFX SDK (FSR upscaling and frame generation, in fsr\) and
rem SDL3.dll (DualSense and DualShock 4 pads).
rem Taken by Vodka's own script from their publishers, each checked by its hash and signature.
if exist "%BIN%\D3D12" rmdir /s /q "%BIN%\D3D12"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%REPO%\scripts\get-runtimes.ps1' -Destination '%BIN%' -Components D3D12,DLSS,Streamline,FSR,SDL3" >> "%OUT%" 2>&1 || (echo Runtime download failed& echo runtimes failed>> "%OUT%"& popd& pause& exit /b 1)
if not exist "%BIN%\vodka.exe" (echo vodka.exe is missing after the build& echo no exe>> "%OUT%"& popd& pause& exit /b 1)
echo %COMMIT% v2e> sunline-build.txt
echo built>> "%OUT%"
popd
echo === Done. Choose Vodka 2.0 in Sunline and press PLAY ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
