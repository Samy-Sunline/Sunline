@echo off
setlocal
chcp 65001 >nul
title Sunline - build Sunline Engine 5.0 (for the Sunline release)
rem Builds Sunline Engine 5.0 from its source with our fixes, beside Sunline Engine 4.0 in the engines'
rem folder: both use the runtimes and the mods folder there (setup-engine.bat brings the runtimes).
rem Sunline itself never runs this: the engine comes built inside the Sunline download. Git, Rust, the
rem Windows SDK (dxc.exe) are needed here, and the engine's source as a zip:
rem   setup-engine5.bat [the engines' folder] [source zip]
rem With no zip named it is looked for in "Engine Source", beside the Script folder or beside Sunline.
set "ROOT=%~dp0.."
set "REPO=%ROOT%\Vodka2"
if not "%~1"=="" set "REPO=%~1"
set "NAME=Sunline-Engine-5.0-source"
rem What Sunline looks for in sunline-build5.txt: this very source with this patch.
set "MARK=tequila-1.1.0 s1"
set "SRCZIP=%~2"
if "%SRCZIP%"=="" for %%d in ("%ROOT%\Engine Source" "%ROOT%\..\Engine Source") do if exist "%%~d\%NAME%.zip" set "SRCZIP=%%~d\%NAME%.zip"
set "SHA=dff5c6c78b033742e4086ea7b1b826cb63f3f957fa8783c95999098cc88f3224"
set "PATCH=%ROOT%\patches\sunline-engine-5.patch"
set "LOGS=%ROOT%\logs"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin;C:\Program Files\Git\cmd"
if not exist "%LOGS%" mkdir "%LOGS%"
set "OUT=%LOGS%\engine5-setup.txt"
echo %DATE% %TIME% REPO=%REPO% SOURCE=%SRCZIP%> "%OUT%"
where git >nul 2>&1 || (echo Git is missing:   winget install Git.Git& echo git missing>> "%OUT%"& pause& exit /b 1)
where cargo >nul 2>&1 || (echo Rust is missing:  winget install Rustlang.Rustup   and Visual Studio Build Tools with C++& echo cargo missing>> "%OUT%"& pause& exit /b 1)
if not exist "%SRCZIP%" (echo The engine's source is missing: put %NAME%.zip in "Engine Source".& echo no source zip>> "%OUT%"& pause& exit /b 1)
certutil -hashfile "%SRCZIP%" SHA256 | find /i "%SHA%" >nul || (echo This is not the source zip our patch is made for.& echo wrong source zip>> "%OUT%"& pause& exit /b 1)
set "BIN=%REPO%\target\release"
if not exist "%BIN%\D3D12\D3D12Core.dll" (echo The runtimes are missing: run setup-engine.bat first.& echo no runtimes>> "%OUT%"& pause& exit /b 1)
rem The sources in "source5", kept apart from the built engine; "target" stays, so a second build is short.
set "SRC=%REPO%\source5"
if exist "%SRC%.new" rmdir /s /q "%SRC%.new"
mkdir "%SRC%.new"
tar -xf "%SRCZIP%" -C "%SRC%.new" --strip-components 1 2>> "%OUT%" || (echo Could not unpack the source& echo unpack failed>> "%OUT%"& pause& exit /b 1)
if exist "%SRC%\target" move "%SRC%\target" "%SRC%.new\target" >nul
if exist "%SRC%\native\target" move "%SRC%\native\target" "%SRC%.new\native\target" >nul
if exist "%SRC%" rmdir /s /q "%SRC%"
move "%SRC%.new" "%SRC%" >nul || (echo Could not place the source& echo move failed>> "%OUT%"& pause& exit /b 1)
pushd "%SRC%"
git init -q
git config core.autocrlf false
git apply --whitespace=nowarn "%PATCH%" 2>> "%OUT%" || (echo Patch failed& echo patch failed>> "%OUT%"& popd& pause& exit /b 1)
set "TEQUILA_BUILD_ID=1.1.0-sunline-s1"
set "RUSTFLAGS=-C target-cpu=x86-64-v3"
echo === Building Sunline Engine 5.0 - about 30-60 minutes the first time ===
rem Its Native first: the engine carries it. Library and program one after the other.
pushd native
set "CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1"
cargo build --release --locked -p tequila-game --lib 2> "%LOGS%\engine5-build.log" || (echo Native build failed - see logs\engine5-build.log& echo native build failed>> "%OUT%"& popd& popd& pause& exit /b 1)
cargo build --release --locked -p tequila-game --bin tequila-native 2>> "%LOGS%\engine5-build.log" || (echo Native build failed - see logs\engine5-build.log& echo native build failed>> "%OUT%"& popd& popd& pause& exit /b 1)
popd
set "TEQUILA_NATIVE_DIR=%SRC%\native\target\release"
set "TEQUILA_NATIVE_D3D12=%BIN%\D3D12\D3D12Core.dll"
cargo build --release --locked -p larp --features native-pack 2>> "%LOGS%\engine5-build.log" || (echo Build failed - see logs\engine5-build.log& echo build failed>> "%OUT%"& popd& pause& exit /b 1)
copy /y "%SRC%\target\release\tequila.exe" "%BIN%\" >nul || (echo tequila.exe is missing after the build& echo no exe>> "%OUT%"& popd& pause& exit /b 1)
copy /y "%SRC%\LICENSE" "%REPO%\LICENSE-5.0" >nul
copy /y "%SRC%\ATTRIBUTION.md" "%REPO%\ATTRIBUTION-5.0.md" >nul
rem Its replacement shaders beside it, under a name of their own: 4.0 has its own in shader-replace.
robocopy "%SRC%\target\shader-replace" "%BIN%\shader-replace5" /mir /njh /njs /nfl /ndl >nul
echo %MARK%> "%REPO%\sunline-build5.txt"
echo built>> "%OUT%"
popd
echo === Done. Open Sunline and press PLAY ===
pause
rem Success: robocopy's 1 (files copied) must not reach the caller as a failure.
exit /b 0
