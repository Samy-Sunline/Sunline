<#
.SYNOPSIS
  Builds mandy-voice (release cdylib) on this machine.

.DESCRIPTION
  Rust here is the x86_64-pc-windows-gnu toolchain installed by rustup. windows-sys needs a
  dlltool.exe to make import libraries; the GNU toolchain does not ship one, so this script puts
  the local zig-based shim (E:\GAME\GTA6\_downloads\_toolchain\bin) on PATH when present.
  Any real mingw-w64 or LLVM dlltool works as well.
#>
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$crate = Join-Path $root 'mandy-voice'

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$shimBin = 'E:\GAME\GTA6\_downloads\_toolchain\bin'
$env:PATH = (@($cargoBin, $shimBin, $env:PATH) -join ';')

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found. Install Rust (rustup) or add $cargoBin to PATH."
}
if (-not (Get-Command dlltool -ErrorAction SilentlyContinue)) {
    Write-Warning 'dlltool.exe not found on PATH; windows-sys may fail to link. See README Build.'
}

Push-Location $crate
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
} finally {
    Pop-Location
}

$dll = Join-Path $crate 'target\release\mandy_voice.dll'
if (-not (Test-Path $dll)) { throw "build reported success but $dll is missing" }
$size = [math]::Round((Get-Item $dll).Length / 1MB, 1)
Write-Host "built $dll ($size MB)"
