<#
.SYNOPSIS
Packages a Kelvaroq script-hook build of VISE for Windows x64.

.DESCRIPTION
Builds <OutDir>\VISE-Kelvaroq-<Version>-windows-x64.zip containing
vise_kelvaroq_hook.dll (the script hook exporting kelvaroq_on_title_mapped),
vise_core.dll, profiles, built-in plugins, Luau scripts, default vise.ini,
licenses, README and SHA256SUMS.txt. There is no xinput1_4.dll or
Install-VISE.cmd: Kelvaroq loads the hook and ignores game-folder proxies.
#>
[CmdletBinding()]
param(
    [string]$BuildDir = 'build',
    [ValidateSet('Debug', 'Release')]
    [string]$Config = 'Release',
    [string]$OutDir = 'build/dist',
    [string]$Version = '0.6.1'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Use the runner inventory, PE checks and ZIP verification for both Windows builds.
& (Join-Path $PSScriptRoot 'package-runner-bundle.ps1') -Kelvaroq `
    -BuildDir $BuildDir -Config $Config -OutDir $OutDir -Version $Version
