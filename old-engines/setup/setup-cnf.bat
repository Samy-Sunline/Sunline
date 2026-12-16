@echo off
setlocal
chcp 65001 >nul
title Sunline - set up CNF
rem Builds CNF (larp, gamingwithhomie) with our fixes beside Sunline: Git and Rust are needed.
rem %1: the CNF folder Sunline uses; %2: the Darner folder, whose D3D12 runtime and NVIDIA files are shared.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\CNF"
if not "%~1"=="" set "REPO=%~1"
if defined SUNLINE_ARG1 set "REPO=%SUNLINE_ARG1%"
set "DARNER=%ROOT%\Darner"
if not "%~2"=="" set "DARNER=%~2"
if defined SUNLINE_ARG2 set "DARNER=%SUNLINE_ARG2%"
set "COMMIT=01a5913403c77f5f86823079791e963f92998daf"
set "PATCH=%ROOT%\patches\cnf-ours.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
set "OUT=%LOGS%\cnf-setup.txt"
echo %DATE% %TIME% REPO=%REPO% DARNER=%DARNER%> "%OUT%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& echo git missing>> "%OUT%"& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& echo cargo missing>> "%OUT%"& pause& exit /b 1)
taskkill /f /im larp.exe >nul 2>&1
if exist "%REPO%\.git" git -C "%REPO%" fetch -q origin
git -C "%REPO%" cat-file -e %COMMIT% >nul 2>&1 || (
  if exist "%REPO%" rd /s /q "%REPO%"
  git -c core.autocrlf=false clone https://github.com/gamingwithhomie/larp "%REPO%" 2>> "%OUT%" || (echo Download failed& echo clone failed>> "%OUT%"& pause& exit /b 1)
)
pushd "%REPO%"
git config core.autocrlf false
git reset -q --hard %COMMIT% 2>> "%OUT%" || (echo Checkout failed& echo checkout failed>> "%OUT%"& popd& pause& exit /b 1)
git clean -fdq -e target
if exist "%PATCH%" (git apply "%PATCH%" 2>> "%OUT%" || (echo Patch failed& echo patch failed>> "%OUT%"& popd& pause& exit /b 1))
echo === Building CNF - about 15-30 minutes the first time ===
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\setup\build-progress.ps1" -Repo "%REPO%" -Log "%LOGS%\cnf-build.log" -Package larp || (echo Build failed - see logs\cnf-build.log& echo build failed>> "%OUT%"& popd& pause& exit /b 1)
rem Microsoft's D3D12 runtime and NVIDIA's DLSS / frame generation files, from the Darner folder (nothing is downloaded).
set "BIN=%REPO%\target\release"
if exist "%DARNER%\target\release\D3D12" robocopy "%DARNER%\target\release\D3D12" "%BIN%\D3D12" /e /njh /njs /nfl /ndl >nul
if exist "%DARNER%\nvidia-sdk\Streamline\bin\x64" robocopy "%DARNER%\nvidia-sdk\Streamline\bin\x64" "%BIN%\dlss" /e /njh /njs /nfl /ndl >nul
echo %COMMIT% c11> sunline-build.txt
echo built>> "%OUT%"
popd
echo === Done. Press PLAY in Sunline ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
