@echo off
setlocal
chcp 65001 >nul
title Sunline - build Sunline Engine 4.0 (for the Sunline release)
rem Builds Sunline Engine 4.0 from its source with our fixes, beside Sunline in the engine's folder, for
rem NVIDIA and AMD Radeon cards alike. Sunline itself never runs this: the engine comes built inside the
rem Sunline download. Git and Rust are needed here, and the engine's source as a zip:
rem   setup-engine.bat [the engine's folder] [source zip]
rem With no zip named it is looked for in "Engine Source", beside the Script folder or beside Sunline.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\Vodka2"
if not "%~1"=="" set "REPO=%~1"
set "NAME=Sunline-Engine-4.0-source"
rem What Sunline looks for in sunline-build.txt: this very source with this patch.
set "MARK=vodka-continued-1.1.6-beta.1 v3b"
set "SRCZIP=%~2"
if "%SRCZIP%"=="" for %%d in ("%ROOT%\Engine Source" "%ROOT%\..\Engine Source") do if exist "%%~d\%NAME%.zip" set "SRCZIP=%%~d\%NAME%.zip"
set "SHA=7ca92a023a9426d54b02662dd0f221bc9bde7acd4cc60d6921fbdb16ab14b5ce"
set "PATCH=%ROOT%\patches\sunline-engine.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
set "OUT=%LOGS%\engine-setup.txt"
echo %DATE% %TIME% REPO=%REPO% SOURCE=%SRCZIP%> "%OUT%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& echo git missing>> "%OUT%"& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& echo cargo missing>> "%OUT%"& pause& exit /b 1)
if not exist "%SRCZIP%" (echo The engine's source is missing: put %NAME%.zip in "Engine Source".& echo no source zip>> "%OUT%"& pause& exit /b 1)
certutil -hashfile "%SRCZIP%" SHA256 | find /i "%SHA%" >nul || (echo This is not the source zip our patch is made for.& echo wrong source zip>> "%OUT%"& pause& exit /b 1)
rem The sources in "source", kept apart from the built engine; "target" stays, so a second build is short.
set "SRC=%REPO%\source"
if exist "%SRC%.new" rmdir /s /q "%SRC%.new"
mkdir "%SRC%.new"
tar -xf "%SRCZIP%" -C "%SRC%.new" --strip-components 1 2>> "%OUT%" || (echo Could not unpack the source& echo unpack failed>> "%OUT%"& pause& exit /b 1)
if exist "%SRC%\target" move "%SRC%\target" "%SRC%.new\target" >nul
if exist "%SRC%" rmdir /s /q "%SRC%"
move "%SRC%.new" "%SRC%" >nul || (echo Could not place the source& echo move failed>> "%OUT%"& pause& exit /b 1)
pushd "%SRC%"
git init -q
git config core.autocrlf false
git apply --whitespace=nowarn "%PATCH%" 2>> "%OUT%" || (echo Patch failed& echo patch failed>> "%OUT%"& popd& pause& exit /b 1)
rem AMD's 13 shader files the frame generation fixes are built from, each checked by its hash.
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\fetch-ffx.ps1 >> "%OUT%" 2>&1 || (echo AMD's files could not be downloaded& echo ffx failed>> "%OUT%"& popd& pause& exit /b 1)
set "VODKA_BUILD_ID=1.1.6-sunline-v3b"
set "RUSTFLAGS=-C target-cpu=x86-64-v3"
echo === Building Sunline Engine 4.0 - about 20-40 minutes the first time ===
powershell -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\setup\build-progress.ps1" -Repo "%SRC%" -Log "%LOGS%\engine-build.log" -Package larp || (echo Build failed - see logs\engine-build.log& echo build failed>> "%OUT%"& popd& pause& exit /b 1)
set "BIN=%REPO%\target\release"
rem Its other renderer, Native: a workspace of its own, for any 64-bit processor as its makers build it.
set "RUSTFLAGS="
set "HUSTLER_BUILD_ID=%VODKA_BUILD_ID%"
pushd native
cargo build --release --locked -p hustler-game -p hustler-shadermaker -p hustler-packtool -p vodka-native 2>> "%LOGS%\engine-build.log" || (echo Native build failed - see logs\engine-build.log& echo native build failed>> "%OUT%"& popd& popd& pause& exit /b 1)
popd
rem The replacement shaders beside the engine, where it looks for them (as in its release zip), with
rem every file of each (v0.7.2's .cbvs, .srvs, .tsrvs and .tuavs binding files among them).
if not exist "%BIN%" mkdir "%BIN%"
copy /y "%SRC%\target\release\vodka.exe" "%BIN%\" >nul || (echo vodka.exe is missing after the build& echo no exe>> "%OUT%"& popd& pause& exit /b 1)
copy /y "%SRC%\LICENSE" "%REPO%\LICENSE" >nul
if not exist "%BIN%\native" mkdir "%BIN%\native"
for %%f in (vodka-native.exe hustler.exe hustler_game.dll shadermaker.exe packtool.exe) do copy /y "%SRC%\native\target\release\%%f" "%BIN%\native\" >nul
for %%f in (NOTICE.md CREDITS.md THIRD-PARTY-LICENSES.txt) do copy /y "%SRC%\native\%%f" "%BIN%\native\" >nul
robocopy "%SRC%\target\shader-replace" "%BIN%\shader-replace" /mir /njh /njs /nfl /ndl >nul
rem Its runtimes for both makes of card: Microsoft's D3D12 1.620, NVIDIA's Streamline and DLSS (in
rem streamline\ and dlss\), AMD's FidelityFX SDK (FSR upscaling and frame generation, in fsr\) and
rem SDL3.dll (DualSense and DualShock 4 pads).
rem Taken by the engine's own script from their publishers, each checked by its hash and signature.
if exist "%BIN%\D3D12" rmdir /s /q "%BIN%\D3D12"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '%SRC%\scripts\get-runtimes.ps1' -Destination '%BIN%' -Components D3D12,DLSS,Streamline,FSR,SDL3" >> "%OUT%" 2>&1 || (echo Runtime download failed& echo runtimes failed>> "%OUT%"& popd& pause& exit /b 1)
if not exist "%BIN%\vodka.exe" (echo vodka.exe is missing after the build& echo no exe>> "%OUT%"& popd& pause& exit /b 1)
echo %MARK%> "%REPO%\sunline-build.txt"
echo built>> "%OUT%"
popd
echo === Done. Open Sunline and press PLAY ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
