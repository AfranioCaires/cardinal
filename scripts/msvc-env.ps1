# Puts the MSVC build tools (cl, link, rc) on the environment of the following GitHub Actions
# steps, like opening a "Developer Command Prompt" would. Replaces ilammy/msvc-dev-cmd, which is
# stuck on a deprecated Node runtime.
#
# Usage: scripts/msvc-env.ps1 <vcvarsall arch>   e.g. amd64, amd64_x86, amd64_arm64
param([Parameter(Mandatory = $true)][string]$Arch)

$ErrorActionPreference = 'Stop'

# vswhere ships with every Visual Studio installer, at a fixed path.
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$install = & $vswhere -latest -products * `
    -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
    -property installationPath
if (-not $install) { throw 'No Visual Studio installation with the C++ tools was found.' }

$vcvars = Join-Path $install 'VC\Auxiliary\Build\vcvarsall.bat'
if (-not (Test-Path $vcvars)) { throw "vcvarsall.bat not found at $vcvars" }

# Run vcvarsall in cmd and dump the resulting environment with `set`.
$lines = & cmd.exe /d /c "`"$vcvars`" $Arch >nul && set"
if ($LASTEXITCODE -ne 0) { throw "vcvarsall.bat $Arch failed" }

# Export only what vcvarsall added or changed. Some variables (NODE_OPTIONS, GITHUB_*) cannot be
# set through GITHUB_ENV, and the runner already has the rest.
$exported = 0
foreach ($line in $lines) {
    if ($line -notmatch '^([^=]+)=(.*)$') { continue }
    $name = $Matches[1]
    $value = $Matches[2]
    if ($name -like 'GITHUB_*' -or $name -eq 'NODE_OPTIONS') { continue }
    if ([Environment]::GetEnvironmentVariable($name) -eq $value) { continue }
    "$name=$value" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
    $exported++
}
Write-Host "MSVC $Arch environment from $install ($exported variables)"
