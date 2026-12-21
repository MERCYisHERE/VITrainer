<#
.SYNOPSIS
Stages or cleans VISE runtime files in a compatible Windows x64 runner directory.

.DESCRIPTION
Copies the built xinput1_4.dll proxy adapter, vise_core.dll, build profile,
sample plugins, optional Luau plugin and starter script, and default vise.ini
into StageDir, recording exact relative paths and SHA-256 hashes in
.vise-stage-manifest.json so -Clean removes only VISE-staged files and empty
VISE directories.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$StageDir,

    [string]$BuildDir = 'build/luau-x64',

    [ValidateSet('Debug', 'Release')]
    [string]$Config = 'Release',

    [switch]$IncludeLuau,

    [switch]$IncludeMenu,

    [switch]$Clean,

    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$ManifestFileName = '.vise-stage-manifest.json'
$ManifestSchema = 'vise.stage-manifest.v1'
$Utf8NoBom = [System.Text.UTF8Encoding]::new($false)

function Normalize-RelativePath {
    param([Parameter(Mandatory = $true)][string]$RelativePath)

    $normalized = $RelativePath.Replace('\', '/').Trim()
    if ([string]::IsNullOrWhiteSpace($normalized)) {
        throw 'Manifest relative path cannot be empty.'
    }
    if ([System.IO.Path]::IsPathRooted($normalized) -or $normalized.StartsWith('/')) {
        throw "Manifest path must be relative: '$RelativePath'"
    }
    $segments = $normalized.Split('/')
    foreach ($segment in $segments) {
        if ($segment -eq '' -or $segment -eq '.' -or $segment -eq '..') {
            throw "Manifest path contains invalid segment: '$RelativePath'"
        }
    }
    return ($segments -join '/')
}

function Resolve-PathUnderRoot {
    param(
        [Parameter(Mandatory = $true)][string]$RootPath,
        [Parameter(Mandatory = $true)][string]$RelativePath
    )

    $safeRel = Normalize-RelativePath -RelativePath $RelativePath
    $fullRoot = [System.IO.Path]::GetFullPath($RootPath)
    $rootWithSep = if ($fullRoot.EndsWith([System.IO.Path]::DirectorySeparatorChar) -or
                       $fullRoot.EndsWith([System.IO.Path]::AltDirectorySeparatorChar)) {
        $fullRoot
    } else {
        $fullRoot + [System.IO.Path]::DirectorySeparatorChar
    }

    $candidate = [System.IO.Path]::GetFullPath((Join-Path $fullRoot ($safeRel.Replace('/', [System.IO.Path]::DirectorySeparatorChar))))
    if (-not $candidate.StartsWith($rootWithSep, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Resolved path escapes StageDir: '$RelativePath'"
    }
    return $candidate
}

function Get-LowerSha256Hex {
    param([Parameter(Mandatory = $true)][string]$LiteralPath)
    return (Get-FileHash -LiteralPath $LiteralPath -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-BytesSha256Hex {
    param([Parameter(Mandatory = $true)][byte[]]$Bytes)

    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $hashBytes = $sha.ComputeHash($Bytes)
        return ([System.BitConverter]::ToString($hashBytes)).Replace('-', '').ToLowerInvariant()
    } finally {
        $sha.Dispose()
    }
}

function Read-StageManifest {
    param([Parameter(Mandatory = $true)][string]$ManifestPath)

    if (-not (Test-Path -LiteralPath $ManifestPath -PathType Leaf)) {
        return $null
    }

    $raw = [System.IO.File]::ReadAllText($ManifestPath, [System.Text.Encoding]::UTF8)
    $parsed = $raw | ConvertFrom-Json
    if ($null -eq $parsed -or
        $null -eq $parsed.PSObject.Properties['schema'] -or
        $parsed.schema -ne $ManifestSchema) {
        throw "Unsupported or corrupted VISE stage manifest at '$ManifestPath'."
    }
    return $parsed
}

function Get-OptionalPropertyValue {
    param(
        [Parameter(Mandatory = $true)]$Object,
        [Parameter(Mandatory = $true)][string]$Name
    )

    $prop = $Object.PSObject.Properties[$Name]
    if ($null -eq $prop) {
        return $null
    }
    return $prop.Value
}

function Invoke-CleanStage {
    param(
        [Parameter(Mandatory = $true)][string]$StageRoot,
        [Parameter(Mandatory = $true)][bool]$IsDryRun
    )

    if (-not (Test-Path -LiteralPath $StageRoot -PathType Container)) {
        throw "StageDir does not exist: '$StageRoot'"
    }

    $manifestPath = Join-Path $StageRoot $ManifestFileName
    if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
        Write-Output "No $ManifestFileName found in '$StageRoot'; nothing to clean."
        return
    }

    $manifest = Read-StageManifest -ManifestPath $manifestPath
    $filesProp = Get-OptionalPropertyValue -Object $manifest -Name 'files'
    $files = if ($null -ne $filesProp) { @($filesProp) } else { @() }
    $dirsProp = Get-OptionalPropertyValue -Object $manifest -Name 'directories'
    $directories = if ($null -ne $dirsProp) { @($dirsProp) } else { @() }

    # Validate every entry up front before deleting anything.
    $validatedFiles = @()
    foreach ($entry in $files) {
        $rel = Normalize-RelativePath -RelativePath ([string]$entry.path)
        $expectedHash = ([string]$entry.sha256).Trim().ToLowerInvariant()
        if ($expectedHash -notmatch '^[0-9a-f]{64}$') {
            throw "Invalid SHA-256 hash in manifest for '$rel'."
        }
        $fullPath = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath $rel
        $validatedFiles += [PSCustomObject]@{
            RelPath      = $rel
            FullPath     = $fullPath
            ExpectedHash = $expectedHash
        }
    }

    $validatedDirs = @()
    foreach ($dirRel in $directories) {
        $rel = Normalize-RelativePath -RelativePath ([string]$dirRel)
        $fullPath = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath $rel
        $validatedDirs += [PSCustomObject]@{
            RelPath  = $rel
            FullPath = $fullPath
            Depth    = $rel.Split('/').Count
        }
    }

    # Guard xinput1_4.dll strictly before touching anything.
    foreach ($item in $validatedFiles) {
        if ($item.RelPath.Equals('xinput1_4.dll', [System.StringComparison]::OrdinalIgnoreCase) -and
            (Test-Path -LiteralPath $item.FullPath -PathType Leaf)) {
            $actualHash = Get-LowerSha256Hex -LiteralPath $item.FullPath
            if ($actualHash -ne $item.ExpectedHash) {
                throw "Refusing to remove '$($item.FullPath)': file SHA-256 does not match $ManifestFileName (non-VISE or modified xinput1_4.dll)."
            }
        }
    }

    $removedFiles = 0
    $skippedModified = @()

    foreach ($item in $validatedFiles) {
        if (-not (Test-Path -LiteralPath $item.FullPath -PathType Leaf)) {
            Write-Output "Already absent: $($item.RelPath)"
            continue
        }

        $actualHash = Get-LowerSha256Hex -LiteralPath $item.FullPath
        if ($actualHash -ne $item.ExpectedHash) {
            Write-Warning "Skipping modified staged file '$($item.RelPath)' (SHA-256 differs from $ManifestFileName)."
            $skippedModified += $item
            continue
        }

        if ($IsDryRun) {
            Write-Output "[dry-run] Would remove file: $($item.RelPath)"
        } else {
            Remove-Item -LiteralPath $item.FullPath -Force
            Write-Output "Removed file: $($item.RelPath)"
        }
        $removedFiles++
    }

    $removedDirs = 0
    foreach ($dirItem in ($validatedDirs | Sort-Object -Property Depth -Descending)) {
        if (-not (Test-Path -LiteralPath $dirItem.FullPath -PathType Container)) {
            continue
        }

        if ($IsDryRun) {
            $remaining = @(Get-ChildItem -LiteralPath $dirItem.FullPath -Force | Where-Object {
                $childFull = $_.FullName
                $wouldBeRemoved = $false
                foreach ($f in $validatedFiles) {
                    if ($f.FullPath.Equals($childFull, [System.StringComparison]::OrdinalIgnoreCase)) {
                        $isSkipped = $false
                        foreach ($s in $skippedModified) {
                            if ($s.FullPath.Equals($childFull, [System.StringComparison]::OrdinalIgnoreCase)) {
                                $isSkipped = $true
                                break
                            }
                        }
                        if (-not $isSkipped) {
                            $wouldBeRemoved = $true
                        }
                        break
                    }
                }
                -not $wouldBeRemoved
            })
            if ($remaining.Count -eq 0) {
                Write-Output "[dry-run] Would remove empty directory: $($dirItem.RelPath)"
                $removedDirs++
            } else {
                Write-Output "[dry-run] Keeping non-empty directory: $($dirItem.RelPath)"
            }
        } else {
            $remaining = @(Get-ChildItem -LiteralPath $dirItem.FullPath -Force)
            if ($remaining.Count -eq 0) {
                Remove-Item -LiteralPath $dirItem.FullPath -Force
                Write-Output "Removed empty directory: $($dirItem.RelPath)"
                $removedDirs++
            } else {
                Write-Output "Keeping non-empty directory: $($dirItem.RelPath)"
            }
        }
    }

    if ($skippedModified.Count -eq 0) {
        if ($IsDryRun) {
            Write-Output "[dry-run] Would remove manifest: $ManifestFileName"
        } else {
            Remove-Item -LiteralPath $manifestPath -Force
            Write-Output "Removed manifest: $ManifestFileName"
        }
    } else {
        Write-Warning "Kept $ManifestFileName because $($skippedModified.Count) modified file(s) were skipped."
    }

    if ($IsDryRun) {
        Write-Output "[dry-run] Clean complete: $removedFiles file(s), $removedDirs empty director(y/ies) planned for removal."
    } else {
        Write-Output "Clean complete: removed $removedFiles file(s) and $removedDirs empty director(y/ies)."
    }
}

$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$StageRoot = [System.IO.Path]::GetFullPath($StageDir)

if ($Clean) {
    Invoke-CleanStage -StageRoot $StageRoot -IsDryRun ([bool]$DryRun)
    exit 0
}

$BuildRoot = if ([System.IO.Path]::IsPathRooted($BuildDir)) {
    [System.IO.Path]::GetFullPath($BuildDir)
} else {
    [System.IO.Path]::GetFullPath((Join-Path $RepoRoot $BuildDir))
}

$viseIniText = @(
    '[vise]'
    'tick_hz = 60'
    'game_tick = frame'
    'log_level = info'
    'enable_luau_watch = true'
) -join "`n"
$viseIniText += "`n"
$viseIniBytes = $Utf8NoBom.GetBytes($viseIniText)

$plan = [System.Collections.Generic.List[object]]::new()
$plan.Add([PSCustomObject]@{
    RelPath    = 'xinput1_4.dll'
    SourcePath = Join-Path $BuildRoot "adapters/xinput1_4/$Config/xinput1_4.dll"
    Bytes      = $null
})
$plan.Add([PSCustomObject]@{
    RelPath    = 'vise_core.dll'
    SourcePath = Join-Path $BuildRoot "core/$Config/vise_core.dll"
    Bytes      = $null
})
$plan.Add([PSCustomObject]@{
    RelPath    = 'profiles/1.0.2.1.json'
    SourcePath = Join-Path $RepoRoot 'profiles/1.0.2.1.json'
    Bytes      = $null
})
$plan.Add([PSCustomObject]@{
    RelPath    = 'profiles/natives.1.0.2.1.json'
    SourcePath = Join-Path $RepoRoot 'profiles/natives.1.0.2.1.json'
    Bytes      = $null
})
$plan.Add([PSCustomObject]@{
    RelPath    = 'plugins/hello.asi'
    SourcePath = Join-Path $BuildRoot "plugins/hello-asi/$Config/hello.asi"
    Bytes      = $null
})
if ($IncludeLuau) {
    $plan.Add([PSCustomObject]@{
        RelPath    = 'plugins/vise-luau.asi'
        SourcePath = Join-Path $BuildRoot "plugins/luau/$Config/vise-luau.asi"
        Bytes      = $null
    })
    $plan.Add([PSCustomObject]@{
        RelPath    = 'scripts/reminder.luau'
        SourcePath = Join-Path $RepoRoot 'hosts/offline-demo/reminder.luau'
        Bytes      = $null
    })
    $plan.Add([PSCustomObject]@{
        RelPath    = 'scripts/vise_trainer.luau'
        SourcePath = Join-Path $RepoRoot 'scripts/examples/vise_trainer.luau'
        Bytes      = $null
    })
}
if ($IncludeMenu) {
    $plan.Add([PSCustomObject]@{
        RelPath    = 'plugins/vise-menu.asi'
        SourcePath = Join-Path $BuildRoot "plugins/vise-menu/$Config/vise-menu.asi"
        Bytes      = $null
    })
}
$plan.Add([PSCustomObject]@{
    RelPath    = 'vise.ini'
    SourcePath = $null
    Bytes      = $viseIniBytes
})

$plannedDirs = [System.Collections.Generic.List[string]]::new()
$plannedDirs.Add('profiles')
$plannedDirs.Add('plugins')
if ($IncludeLuau) {
    $plannedDirs.Add('scripts')
}

# Verify all source artifacts exist before touching StageDir.
$missingSources = @()
foreach ($item in $plan) {
    if ($null -ne $item.SourcePath -and -not (Test-Path -LiteralPath $item.SourcePath -PathType Leaf)) {
        $missingSources += "$($item.RelPath) (expected at '$($item.SourcePath)')"
    }
}
if ($missingSources.Count -gt 0) {
    $detail = $missingSources -join '; '
    throw "Missing build or repository artifact(s) for Config='$Config' BuildDir='$BuildRoot': $detail"
}

# Load any existing VISE manifest and enforce the xinput1_4.dll safety guard.
$manifestPath = Join-Path $StageRoot $ManifestFileName
$existingManifest = Read-StageManifest -ManifestPath $manifestPath
$existingFileHashes = @{}
$existingDirs = @()
if ($null -ne $existingManifest) {
    $existingFilesProp = Get-OptionalPropertyValue -Object $existingManifest -Name 'files'
    if ($null -ne $existingFilesProp) {
        foreach ($entry in @($existingFilesProp)) {
            $rel = Normalize-RelativePath -RelativePath ([string]$entry.path)
            $existingFileHashes[$rel.ToLowerInvariant()] = ([string]$entry.sha256).Trim().ToLowerInvariant()
        }
    }
    $existingDirsProp = Get-OptionalPropertyValue -Object $existingManifest -Name 'directories'
    if ($null -ne $existingDirsProp) {
        foreach ($d in @($existingDirsProp)) {
            $existingDirs += Normalize-RelativePath -RelativePath ([string]$d)
        }
    }
}

$destXInput = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath 'xinput1_4.dll'
if (Test-Path -LiteralPath $destXInput -PathType Leaf) {
    $expectedXInputHash = $existingFileHashes['xinput1_4.dll']
    $actualXInputHash = Get-LowerSha256Hex -LiteralPath $destXInput
    if ([string]::IsNullOrEmpty($expectedXInputHash) -or $actualXInputHash -ne $expectedXInputHash) {
        throw "Refusing to overwrite existing non-VISE xinput1_4.dll at '$destXInput'. Back it up or remove it manually before staging."
    }
}

if (-not (Test-Path -LiteralPath $StageRoot -PathType Container)) {
    if ($DryRun) {
        Write-Output "[dry-run] Would create stage directory: $StageRoot"
    } else {
        New-Item -ItemType Directory -Path $StageRoot -Force | Out-Null
    }
}

foreach ($relDir in $plannedDirs) {
    $destDir = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath $relDir
    if (-not (Test-Path -LiteralPath $destDir -PathType Container)) {
        if ($DryRun) {
            Write-Output "[dry-run] Would create directory: $relDir"
        } else {
            New-Item -ItemType Directory -Path $destDir -Force | Out-Null
        }
    }
}

$manifestFilesMap = [ordered]@{}
# Preserve any still-present entries from a prior VISE manifest so a subsequent -Clean
# never orphans files when re-staging with different flags (e.g., without -IncludeLuau).
foreach ($priorKey in ($existingFileHashes.Keys | Sort-Object)) {
    $priorFull = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath $priorKey
    if (Test-Path -LiteralPath $priorFull -PathType Leaf) {
        $priorActual = Get-LowerSha256Hex -LiteralPath $priorFull
        if ($priorActual -eq $existingFileHashes[$priorKey]) {
            $manifestFilesMap[$priorKey] = [ordered]@{
                path   = $priorKey
                sha256 = $priorActual
            }
        }
    }
}

foreach ($item in $plan) {
    $rel = Normalize-RelativePath -RelativePath $item.RelPath
    $destPath = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath $rel

    if ($null -ne $item.SourcePath) {
        $hash = Get-LowerSha256Hex -LiteralPath $item.SourcePath
        if ($DryRun) {
            Write-Output "[dry-run] Would copy: $($item.SourcePath) -> $rel (sha256=$hash)"
        } else {
            Copy-Item -LiteralPath $item.SourcePath -Destination $destPath -Force
            Write-Output "Staged file: $rel"
        }
    } else {
        $hash = Get-BytesSha256Hex -Bytes $item.Bytes
        if ($DryRun) {
            Write-Output "[dry-run] Would write generated file: $rel (sha256=$hash)"
        } else {
            [System.IO.File]::WriteAllBytes($destPath, $item.Bytes)
            Write-Output "Staged file: $rel"
        }
    }

    $manifestFilesMap[$rel.ToLowerInvariant()] = [ordered]@{
        path   = $rel
        sha256 = $hash
    }
}

$allDirsSet = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
foreach ($d in $existingDirs) {
    $fullD = Resolve-PathUnderRoot -RootPath $StageRoot -RelativePath $d
    if (Test-Path -LiteralPath $fullD -PathType Container) {
        [void]$allDirsSet.Add($d)
    }
}
foreach ($d in $plannedDirs) {
    [void]$allDirsSet.Add($d)
}

$manifestObject = [ordered]@{
    schema        = $ManifestSchema
    staged_at_utc = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    config        = $Config
    include_luau  = [bool]$IncludeLuau
    files         = @($manifestFilesMap.Values)
    directories   = @($allDirsSet | Sort-Object)
}

if ($DryRun) {
    Write-Output "[dry-run] Would write manifest: $ManifestFileName ($($manifestObject.files.Count) files)"
    Write-Output "[dry-run] Stage complete (no files written)."
} else {
    $manifestJson = ($manifestObject | ConvertTo-Json -Depth 5) + "`n"
    [System.IO.File]::WriteAllText($manifestPath, $manifestJson, $Utf8NoBom)
    Write-Output "Wrote manifest: $ManifestFileName ($($manifestObject.files.Count) files)"
    Write-Output "Stage complete in '$StageRoot'."
}
