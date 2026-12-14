@echo off
setlocal
chcp 65001 >nul
title Sunline - build Vodka for AMD Radeon (for the Sunline release)
rem Builds Vodka (skuza-oss/vodka) v0.7.2 for AMD Radeon cards, with our fixes, beside Sunline in
rem Vodka-AMD (Sunline runs it on a Radeon; NVIDIA cards keep Vodka v0.7.0). Sunline itself never
rem runs this: the engines come built inside the Sunline download. Git and Rust are needed here.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\Vodka-AMD"
if not "%~1"=="" set "REPO=%~1"
set "DARNER=%ROOT%\Darner"
if not exist "%DARNER%\target\release\D3D12" set "DARNER=%ROOT%\VIctory-NVIDIA"
rem %2: the Darner folder Sunline uses (its D3D12 runtime is shared).
if not "%~2"=="" set "DARNER=%~2"
set "COMMIT=eeb86aeed707beb080e1be68b2aec411ac8d9cbd"
set "PATCH=%ROOT%\patches\vodka-amd-ours.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
set "OUT=%LOGS%\vodka-amd-setup.txt"
echo %DATE% %TIME% REPO=%REPO% DARNER=%DARNER%> "%OUT%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& echo git missing>> "%OUT%"& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& echo cargo missing>> "%OUT%"& pause& exit /b 1)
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
echo === Building Vodka for AMD - about 20-40 minutes the first time ===
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\setup\build-progress.ps1" -Repo "%REPO%" -Log "%LOGS%\vodka-amd-build.log" -Package larp || (echo Build failed - see logs\vodka-amd-build.log& echo build failed>> "%OUT%"& popd& pause& exit /b 1)
set "BIN=%REPO%\target\release"
rem The replacement shaders beside vodka.exe, where it looks for them (as in its release zip), with
rem every file of each (v0.7.2's .cbvs, .srvs, .tsrvs and .tuavs binding files among them).
if exist "%REPO%\target\shader-replace" robocopy "%REPO%\target\shader-replace" "%BIN%\shader-replace" /mir /njh /njs /nfl /ndl >nul
rem Its runtimes for a Radeon: Microsoft's D3D12 1.620 and AMD's FidelityFX SDK 2.4.0 (FSR upscaling and
rem frame generation, in fsr\). Taken by Vodka's own script from their publishers, each checked by its
rem hash and signature. No NVIDIA files: DLSS and Streamline are of no use on a Radeon.
if exist "%BIN%\D3D12" rmdir /s /q "%BIN%\D3D12"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%REPO%\scripts\get-runtimes.ps1' -Destination '%BIN%' -Components D3D12,FSR" >> "%OUT%" 2>&1 || (echo Runtime download failed& echo runtimes failed>> "%OUT%"& popd& pause& exit /b 1)
if not exist "%BIN%\vodka.exe" (echo vodka.exe is missing after the build& echo no exe>> "%OUT%"& popd& pause& exit /b 1)
echo %COMMIT% a1> sunline-build.txt
echo built>> "%OUT%"
popd
echo === Done. On a Radeon, Sunline runs this Vodka ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
