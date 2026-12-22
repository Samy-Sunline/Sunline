@echo off
rem Builds BetterSpeedometer.asi. Copy it next to Kerosene.asi in the mods folder. Uses the ViceHook SDK in
rem ..\..\Kerosene\sdk\vicehook unless VICEHOOK_SDK points at another folder with inc\natives.h.
setlocal
cd /d "%~dp0"
echo %CMDCMDLINE% | findstr /I /C:"/c " >nul && set "PAUSE_AT_END=1"
where cl >nul 2>&1 && goto have_cl
set "VCVARS="
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" goto no_vswhere
setlocal EnableDelayedExpansion
for /f "usebackq delims=" %%I in (`""!VSWHERE!" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath"`) do if exist "%%I\VC\Auxiliary\Build\vcvars64.bat" set "VCVARS=%%I\VC\Auxiliary\Build\vcvars64.bat"
endlocal & set "VCVARS=%VCVARS%"
:no_vswhere
if not defined VCVARS (echo Visual Studio's C++ compiler was not found. & goto fail)
call "%VCVARS%" >nul
:have_cl
if "%VICEHOOK_SDK%"=="" set "VICEHOOK_SDK=%~dp0..\..\Kerosene\sdk\vicehook"
if "%KEROSENE_INCLUDE%"=="" set "KEROSENE_INCLUDE=%~dp0..\..\Kerosene\include"
if not exist "%VICEHOOK_SDK%\inc\natives.h" (echo Can't find %VICEHOOK_SDK%\inc\natives.h & goto fail)
lib /nologo /machine:x64 /def:"%VICEHOOK_SDK%\ViceHook.def" /out:ViceHook.lib >nul || goto fail
cl /nologo /std:c++17 /O2 /EHsc /MT /LD /utf-8 /D_CRT_SECURE_NO_WARNINGS /I"%KEROSENE_INCLUDE%" /I"%VICEHOOK_SDK%\inc" better_speedometer.cpp gearbox.cpp speedfx.cpp /Fe:BetterSpeedometer.asi /link /NOLOGO ViceHook.lib user32.lib ole32.lib windowscodecs.lib
if errorlevel 1 goto fail
del *.obj BetterSpeedometer.exp BetterSpeedometer.lib ViceHook.lib 2>nul
echo Built BetterSpeedometer.asi
goto done
:fail
echo Build stopped.
set "FAILED=1"
:done
if defined PAUSE_AT_END pause
if defined FAILED exit /b 1
exit /b 0
