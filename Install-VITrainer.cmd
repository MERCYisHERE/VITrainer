@echo off
setlocal EnableExtensions DisableDelayedExpansion
title VITrainer 1-Click Installer
set "VITRAINER_SCRIPT_PATH=%~f0"
set "VITRAINER_BUNDLE_DIR=%~dp0"
set "VITRAINER_ARG1=%~1"
set "VITRAINER_ARG2=%~2"
set "VITRAINER_ARG3=%~3"
set "VITRAINER_NONINTERACTIVE=0"
if /I "%~1"=="/install" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="--install" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="-install" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="/uninstall" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="/uninstall-mods" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="--uninstall-mods" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="--uninstall" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="-uninstall" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="/help" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="--help" set "VITRAINER_NONINTERACTIVE=1"
if /I "%~1"=="-h" set "VITRAINER_NONINTERACTIVE=1"
if "%~1"=="/?" set "VITRAINER_NONINTERACTIVE=1"
set "PS_EXE=%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe"
if not exist "%PS_EXE%" set "PS_EXE=powershell.exe"
rem Clear PSModulePath so Windows PowerShell 5.1 never loads incompatible PowerShell 7 modules when launched from pwsh.
set "PSModulePath="
"%PS_EXE%" -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; $p=$env:VITRAINER_SCRIPT_PATH; $src=[System.IO.File]::ReadAllText($p); $m='#__VITRAINER_'+'PS_START__'; $i=$src.IndexOf($m); if($i -lt 0){throw 'Installer payload marker not found.'}; $code=$src.Substring($i+$m.Length); & ([scriptblock]::Create($code))"
set "VITRAINER_EXIT=%ERRORLEVEL%"
if not "%VITRAINER_EXIT%"=="0" (
    if "%VITRAINER_NONINTERACTIVE%"=="0" (
        echo.
        echo [ERROR] VITrainer Installer exited with code %VITRAINER_EXIT%.
        pause
    )
)
exit /b %VITRAINER_EXIT%
#__VITRAINER_PS_START__

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# ---------------------------------------------------------------------------
# Constants & Configuration
# ---------------------------------------------------------------------------
$PRIMARY_RUNNER_EXES = @(
    'larp.exe',
    'larp-znver5.exe',
    'larpcity.exe',
    'larp-city.exe',
    'larp-dilih.exe',
    'larpslop.exe',
    'dilih.exe',
    'vodka.exe',
    'vodka-amd.exe',
    'vodka_amd.exe',
    'whiskey.exe',
    'minixs.exe',
    'jaxe.exe',
    'jaxe-cli.exe',
    'vesper.exe',
    'victory.exe',
    'revictory.exe',
    'foxhound.exe',
    'darner.exe',
    'oceandrive.exe',
    'gimzzy.exe',
    'ditto.exe',
    'xmem.exe',
    'xmem-win.exe',
    'vice.exe',
    'scarlett.exe'
)
$RUNNER_EXES = @($PRIMARY_RUNNER_EXES + @('game_scarlett_master.exe'))
$RUNNER_PROCS = @(
    'larp',
    'larp-znver5',
    'larpcity',
    'larp-city',
    'larp-dilih',
    'larpslop',
    'dilih',
    'vodka',
    'vodka-amd',
    'vodka_amd',
    'whiskey',
    'minixs',
    'jaxe',
    'jaxe-cli',
    'vesper',
    'victory',
    'revictory',
    'foxhound',
    'darner',
    'oceandrive',
    'gimzzy',
    'ditto',
    'xmem',
    'xmem-win',
    'vice',
    'scarlett',
    'game_scarlett_master'
)

$MANIFEST_NAME = '.vitrainer-install-manifest.json'

$CLI_MANIFEST_NAME = '.vise-manage-manifest.json'
$UTF8_NO_BOM   = [System.Text.UTF8Encoding]::new($false)

# User config files inside plugins/ that must NEVER be overwritten on upgrade or removed on uninstall.
$PRESERVED_PLUGIN_FILES = @(
    'plugins/vitrainer-menu-settings.json',
    'plugins/vise-menu-settings.json',
    'plugins/vise-mnk.ini',
    'plugins/vise-vfs.ini',
    'plugins/ManualTransmission.ini',
    'plugins/NativeFirstPerson.ini',
    'plugins/VITrainer-NativeFirstPerson.ini',
    'plugins/lucia_emotes/config.json',
    'tools/discord-rpc/config.json'
)

$DEFAULT_VITRAINER_INI = @(
    '[vise]'
    'tick_hz = 60'
    'log_level = info'
    'enable_luau_watch = true'
) -join "`n"
$DEFAULT_VITRAINER_INI += "`n"

$DEFAULT_MODS_README = "Drop loose override files into subfolders matching RAGE mounts:`r`n" +
    "  mods/common/data/handling.meta  ->  common:/data/handling.meta`r`n" +
    "  mods/platform/data/...          ->  platform:/data/...`r`n" +
    "  mods/g/common.rpf               ->  g:/common.rpf`r`n`r`n" +
    "For single-file streaming overrides and brand-new add-on assets (zero .rpf copying), drop files into mods/stream/ (see mods/stream/README.txt).`r`n"

$DEFAULT_STREAM_README = "VITrainer Layer 2 Streaming Overrides & Add-Ons (mods/stream/)`r`n" +
    "=========================================================`r`n" +
    "Drop individual RAGE9 streaming files (.zft, .zdr, .ztd, .zcd, .zdd, .zbn, .zmap, .ztyp, .zmt, etc.) directly into this folder (or any subfolder) to override stock streaming assets or register brand-new add-on assets without copying .rpf archives.`r`n`r`n" +
    "Examples:`r`n" +
    "  mods/stream/adder.zdr              -> overrides existing streaming drawable`r`n" +
    "  mods/stream/my_pack/custom.ztd     -> registers brand-new add-on texture dictionary`r`n`r`n" +
    "Notes:`r`n" +
    "- Subfolders are scanned recursively.`r`n" +
    "- README.txt, .txt, .md, and .ini files are ignored.`r`n" +
    "- Symlinks, '..' traversal, and paths longer than 250 bytes are rejected.`r`n"

# Resolve bundle directory from %~dp0 so CWD never matters.
$BundleDir = [System.IO.Path]::GetFullPath($env:VITRAINER_BUNDLE_DIR).TrimEnd('\')
if ($BundleDir -match '^[A-Za-z]:$') {
    $BundleDir += '\'
}
$BundleFolderName = Split-Path -Leaf $BundleDir

# ---------------------------------------------------------------------------
# Console & UI Helpers
# ---------------------------------------------------------------------------
function Test-IsInteractiveConsole {
    try {
        return (-not [Console]::IsInputRedirected) -and (-not [Console]::IsOutputRedirected)
    } catch {
        return $false
    }
}

function Clear-ScreenSafe {
    if (Test-IsInteractiveConsole) {
        try { Clear-Host } catch {}
    }
}

function Read-PromptLine {
    param([string]$PromptText)
    Write-Host -NoNewline $PromptText -ForegroundColor White
    try {
        $line = [Console]::ReadLine()
        return $line
    } catch {
        return $null
    }
}

function Wait-ForEnter {
    param([string]$Message = 'Press Enter to return to the menu...')
    Write-Host ''
    $null = Read-PromptLine "  $Message"
}

function Show-Banner {
    Clear-ScreenSafe
    try { $Host.UI.RawUI.WindowTitle = 'VITrainer 1-Click Installer' } catch {}
    Write-Host ''
    Write-Host '  ======================================================================' -ForegroundColor Cyan
    Write-Host '   V   V  III  TTTTT  RRRR    AAA   III  N   N  EEEEE  RRRR ' -ForegroundColor Cyan
    Write-Host '   V   V   I     T    R   R  A   A   I   NN  N  E      R   R' -ForegroundColor Cyan
    Write-Host '   V   V   I     T    RRRR   AAAAA   I   N N N  EEEE   RRRR ' -ForegroundColor Cyan
    Write-Host '    V V    I     T    R  R   A   A   I   N  NN  E      R  R ' -ForegroundColor Cyan
    Write-Host '     V    III    T    R   R  A   A  III  N   N  EEEEE  R   R' -ForegroundColor Cyan
    Write-Host ''
    Write-Host '         VITrainer 1-Click Installer | GitHub Updates' -ForegroundColor White
    Write-Host '  ======================================================================' -ForegroundColor Cyan
    Write-Host "  Bundle : $BundleDir" -ForegroundColor DarkGray
    Write-Host ''
}

function Write-Info {
    param([string]$Text)
    Write-Host "  [*] $Text" -ForegroundColor Cyan
}

function Write-Ok {
    param([string]$Text)
    Write-Host "  [OK] $Text" -ForegroundColor Green
}

function Write-Warn {
    param([string]$Text)
    Write-Host "  [!] $Text" -ForegroundColor Yellow
}

function Write-Err {
    param([string]$Text)
    Write-Host "  [ERROR] $Text" -ForegroundColor Red
}

# ---------------------------------------------------------------------------
# Path & File Helpers (wildcard-safe for spaces, parens, brackets, &, !)
# ---------------------------------------------------------------------------
function Normalize-DirPath {
    param([string]$Path)
    if ([string]::IsNullOrWhiteSpace($Path)) { return '' }
    try {
        $full = [System.IO.Path]::GetFullPath($Path)
        $trimmed = $full.TrimEnd('\')
        if ($trimmed -match '^[A-Za-z]:$') {
            return ($trimmed + '\')
        }
        return $trimmed
    } catch {
        return ''
    }
}

function Ensure-Directory {
    param([Parameter(Mandatory = $true)][string]$DirPath)
    if (-not [System.IO.Directory]::Exists($DirPath)) {
        [void][System.IO.Directory]::CreateDirectory($DirPath)
    }
}

# Stage each file beside its destination. Replace keeps the original in
# the same directory until the install manifest has committed.
function Write-InstallFile {
    param(
        [Parameter(Mandatory = $true)][string]$Destination,
        [Parameter(Mandatory = $true, ParameterSetName = 'File')][string]$Source,
        [Parameter(Mandatory = $true, ParameterSetName = 'Text')][AllowEmptyString()][string]$Text,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][System.Collections.Stack]$Journal
    )
    $parent = [System.IO.Path]::GetDirectoryName($Destination)
    Ensure-Directory -DirPath $parent
    if ([System.IO.Directory]::Exists($Destination)) {
        throw [System.UnauthorizedAccessException]::new("Destination is a directory: $Destination")
    }
    $temp = Join-Path $parent ('.vitrainer-new-' + [System.IO.Path]::GetRandomFileName())
    $backup = $null
    try {
        if ($PSCmdlet.ParameterSetName -eq 'File') {
            [System.IO.File]::Copy($Source, $temp, $false)
        } else {
            [System.IO.File]::WriteAllText($temp, $Text, $UTF8_NO_BOM)
        }
        if ([System.IO.File]::Exists($Destination)) {
            $backup = Join-Path $parent ('.vitrainer-old-' + [System.IO.Path]::GetRandomFileName())
            [System.IO.File]::Replace($temp, $Destination, $backup)
        } else {
            [System.IO.File]::Move($temp, $Destination)
        }
        $Journal.Push(@{ Path = $Destination; Backup = $backup })
    } finally {
        if ([System.IO.File]::Exists($temp)) { [System.IO.File]::Delete($temp) }
    }
}

# Takes a file out of the way; it is deleted once the install commits, and put back if it doesn't.
function Remove-Retired {
    param(
        [Parameter(Mandatory = $true)][string]$LiteralPath,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][System.Collections.Stack]$Journal
    )
    $retired = Join-Path ([System.IO.Path]::GetDirectoryName($LiteralPath)) ('.vitrainer-old-' + [System.IO.Path]::GetRandomFileName())
    [System.IO.File]::Move($LiteralPath, $retired)
    $Journal.Push(@{ Path = $LiteralPath; Backup = $retired })
}

# Moves an older VISE install over to VITrainer: its settings keep working under their new names,
function Invoke-CanonicalMigration {
    param([string]$TargetDir, [hashtable]$Record, [System.Collections.Stack]$Journal)

    $configMoves = @(
        @{ Old = 'vitrainer.ini'; New = 'vise.ini'; Section = @('vitrainer', 'vise') }
        @{ Old = 'plugins/vitrainer-mnk.ini'; New = 'plugins/vise-mnk.ini'; Section = @('vitrainer-mnk', 'vise-mnk') }
        @{ Old = 'plugins/vitrainer-vfs.ini'; New = 'plugins/vise-vfs.ini'; Section = @('vitrainer-vfs', 'vise-vfs') }
    )
    foreach ($move in $configMoves) {
        $oldPath = Join-Path $TargetDir $move.Old
        $newPath = Join-Path $TargetDir $move.New
        if ([System.IO.File]::Exists($oldPath) -and -not [System.IO.File]::Exists($newPath)) {
            $oldText = [System.IO.File]::ReadAllText($oldPath)
            $newText = [regex]::Replace($oldText, '(?im)^(\s*)\[' + [regex]::Escape($move.Section[0]) + '\]', '$1[' + $move.Section[1] + ']')
            Write-InstallFile -Destination $newPath -Text $newText -Journal $Journal
        }
    }
    foreach ($suffix in @('luau', 'mnk', 'vfs', 'menu')) {
        foreach ($dir in @('plugins', 'plugins/.disabled')) {
            $oldRel = "$dir/vitrainer-$suffix.asi"
            $newRel = "$dir/vise-$suffix.asi"
            $oldPath = Join-Path $TargetDir $oldRel
            $newPath = Join-Path $TargetDir $newRel
            if (-not [System.IO.File]::Exists($oldPath)) { continue }
            $null = Backup-PreVITrainer -LiteralPath $oldPath
            if ($dir -eq 'plugins/.disabled' -and $suffix -ne 'menu' -and
                -not [System.IO.File]::Exists($newPath) -and
                -not [System.IO.File]::Exists((Join-Path $TargetDir "plugins/vise-$suffix.asi"))) {
                Write-InstallFile -Source $oldPath -Destination $newPath -Journal $Journal
            }
            Remove-Retired -LiteralPath $oldPath -Journal $Journal
        }
    }
    $legacyCore = Join-Path $TargetDir 'vitrainer_core.dll'
    if ([System.IO.File]::Exists($legacyCore)) {
        $null = Backup-PreVITrainer -LiteralPath $legacyCore
        Remove-Retired -LiteralPath $legacyCore -Journal $Journal
    }
    $inactiveMenu = Join-Path $TargetDir 'plugins/.disabled/vise-menu.asi'
    if ([System.IO.File]::Exists($inactiveMenu)) {
        $null = Backup-PreVITrainer -LiteralPath $inactiveMenu
        Remove-Retired -LiteralPath $inactiveMenu -Journal $Journal
    }
}

function Remove-EmptyViseFolders {
    param([Parameter(Mandatory = $true)][string]$TargetDir)
    $local = [Environment]::GetFolderPath('LocalApplicationData')
    if ($local) {
        $oldData = Join-Path $local 'VISE'
        if ([System.IO.Directory]::Exists($oldData)) {
            foreach ($d in @(Get-ChildItem -LiteralPath $oldData -Directory -Recurse -Force -ErrorAction SilentlyContinue | Sort-Object { $_.FullName.Length } -Descending)) {
                try { if (-not @(Get-ChildItem -LiteralPath $d.FullName -Force).Count) { [System.IO.Directory]::Delete($d.FullName) } } catch {}
            }
            try { if (-not @(Get-ChildItem -LiteralPath $oldData -Force).Count) { [System.IO.Directory]::Delete($oldData) } } catch {}
        }
    }
}

function Complete-InstallJournal {
    param(
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][System.Collections.Stack]$Journal,
        [Parameter(Mandatory = $true)][bool]$Committed
    )
    if (-not $Committed -and $Journal.Count) { Write-Warn 'Rolling back installer changes.' }
    while ($Journal.Count) {
        $entry = $Journal.Pop()
        try {
            if ($Committed) {
                if ($entry.Backup) { [System.IO.File]::Delete($entry.Backup) }
            } elseif (-not $entry.Backup) {
                [System.IO.File]::Delete($entry.Path)
            } elseif ([System.IO.File]::Exists($entry.Path)) {
                [System.IO.File]::Replace($entry.Backup, $entry.Path, [NullString]::Value)
            } else {
                [System.IO.File]::Move($entry.Backup, $entry.Path)
            }
        } catch {
            Write-Warn "Could not finish recovery for $($entry.Path): $($_.Exception.Message)"
            if ($entry.Backup -and [System.IO.File]::Exists($entry.Backup)) {
                Write-Warn "Original retained at $($entry.Backup)"
            }
        }
    }
}

function Sanitize-UserPath {
    param([string]$Raw)
    if ([string]::IsNullOrWhiteSpace($Raw)) { return '' }
    $p = $Raw.Trim()
    # Handle terminals that paste "& 'C:\path'" on drag-and-drop.
    if ($p.StartsWith('& ')) {
        $p = $p.Substring(2).Trim()
    }
    while ($p.Length -ge 2 -and (
        ($p.StartsWith('"') -and $p.EndsWith('"')) -or
        ($p.StartsWith("'") -and $p.EndsWith("'"))
    )) {
        $p = $p.Substring(1, $p.Length - 2).Trim()
    }
    $p = $p.Trim('"', "'").Trim()
    return $p
}

function Test-BundleReady {
    $xinputPath = Join-Path $BundleDir 'xinput1_4.dll'
    $corePath   = Join-Path $BundleDir 'vise_core.dll'
    return ([System.IO.File]::Exists($xinputPath)) -and ([System.IO.File]::Exists($corePath))
}

function Test-LooksLikeTempZip {
    return ($BundleDir -match '\\Temp[0-9A-Za-z_]*_.*\.zip(\\|$)')
}

function Show-MissingPayloadMessage {
    Write-Err 'Required VITrainer files (xinput1_4.dll / vise_core.dll) were not found next to Install-VITrainer.cmd!'
    Write-Host ''
    if (Test-LooksLikeTempZip) {
        Write-Host '  It looks like you double-clicked Install-VITrainer.cmd directly inside the ZIP archive.' -ForegroundColor Yellow
    } else {
        Write-Host '  Did you double-click Install-VITrainer.cmd directly inside the ZIP archive,' -ForegroundColor Yellow
        Write-Host '  or move Install-VITrainer.cmd away from the rest of the extracted files?' -ForegroundColor Yellow
    }
    Write-Host '  Please right-click the ZIP file -> "Extract All...", open the extracted' -ForegroundColor Yellow
    Write-Host '  folder, and run Install-VITrainer.cmd from there.' -ForegroundColor Yellow
}

function Get-RunnerExesInDir {
    param(
        [Parameter(Mandatory = $true)][string]$Dir,
        [switch]$PrimaryOnly
    )
    $found = [System.Collections.Generic.List[string]]::new()
    if (-not [System.IO.Directory]::Exists($Dir)) {
        return @()
    }
    $list = if ($PrimaryOnly) { $PRIMARY_RUNNER_EXES } else { $RUNNER_EXES }
    foreach ($exe in $list) {
        $candidate = Join-Path $Dir $exe
        if ([System.IO.File]::Exists($candidate)) {
            $found.Add($exe)
        }
    }
    return @($found)
}

function Test-IsPureGameDataFolder {
    param([Parameter(Mandatory = $true)][string]$Dir)
    if (-not [System.IO.Directory]::Exists($Dir)) {
        return $false
    }
    $anyExe = @(Get-ChildItem -LiteralPath $Dir -Filter '*.exe' -File -ErrorAction SilentlyContinue | Select-Object -First 1)
    if ($anyExe.Count -gt 0) {
        return $false
    }
    try {
        $rpfFiles = @(Get-ChildItem -LiteralPath $Dir -Filter '*.rpf' -File -ErrorAction SilentlyContinue | Select-Object -First 1)
        if ($rpfFiles.Count -gt 0) {
            return $true
        }
    } catch {}
    return $false
}

function Test-HasVITrainerInstalled {
    param([Parameter(Mandatory = $true)][string]$Dir)
    if (-not [System.IO.Directory]::Exists($Dir)) {
        return $false
    }
    return (
        [System.IO.File]::Exists((Join-Path $Dir 'vise_core.dll')) -or
        [System.IO.File]::Exists((Join-Path $Dir $MANIFEST_NAME))
    )
}

function Get-FileSha256Lower {
    param([Parameter(Mandatory = $true)][string]$LiteralPath)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $fs = [System.IO.File]::OpenRead($LiteralPath)
        try {
            $hashBytes = $sha.ComputeHash($fs)
            return ([System.BitConverter]::ToString($hashBytes)).Replace('-', '').ToLowerInvariant()
        } finally {
            $fs.Dispose()
        }
    } finally {
        $sha.Dispose()
    }
}

# What the last install wrote: its file list and the SHA-256 of each file (absent in older manifests).
function Read-InstallRecord {
    param([Parameter(Mandatory = $true)][string]$Dir)
    $record = @{ Found = $false; Files = @(); Hashes = @{}; HasCli = $false }
    $path = Join-Path $Dir $MANIFEST_NAME
    if ([System.IO.File]::Exists($path)) {
        try {
            $data = [System.IO.File]::ReadAllText($path) | ConvertFrom-Json
            if ($data.PSObject.Properties['installed_files']) {
                $record.Files = @($data.installed_files | Where-Object { -not [string]::IsNullOrWhiteSpace($_) } | ForEach-Object { $_ -replace '\\', '/' })
            }
            if ($data.PSObject.Properties['file_hashes']) {
                foreach ($prop in $data.file_hashes.PSObject.Properties) { $record.Hashes[$prop.Name] = [string]$prop.Value }
            }
            $record.Found = $true
        } catch {
            Write-Warn "Could not parse $MANIFEST_NAME; falling back to standard VITrainer file list."
        }
    }

    # The latest installer owns overlapping paths. Keep older hashes for files
    # the CLI does not ship, including the bundled tools and README files.
    $cliPath = Join-Path $Dir $CLI_MANIFEST_NAME
    if ([System.IO.File]::Exists($cliPath)) {
        try {
            $cli = [System.IO.File]::ReadAllText($cliPath) | ConvertFrom-Json
            if ($cli.schema -cne 'vitrainer.manage-manifest.v1' -or $cli.platform -cne 'windows') {
                return $record
            }
            $hashes = @{}
            foreach ($entry in $cli.files) {
                $rel = [string]$entry.path
                if (-not (Test-ManagedPayload -Rel $rel) -or $hashes.ContainsKey($rel) -or
                    $entry.sha256 -notmatch '^[0-9a-f]{64}$') { throw 'Invalid CLI file entry' }
                $hashes[$rel] = $entry.sha256.ToLowerInvariant()
            }
            if (-not $hashes['vise_core.dll']) { throw 'Missing CLI core hash' }
            $latest = -not $record.Found -or
                [System.IO.File]::GetLastWriteTimeUtc($cliPath) -ge [System.IO.File]::GetLastWriteTimeUtc($path)
            foreach ($rel in $hashes.Keys) {
                if ($latest -or -not $record.Hashes[$rel]) { $record.Hashes[$rel] = $hashes[$rel] }
            }
            $record.Files = @($record.Files) + @($hashes.Keys)
            $record.HasCli = $true
            $record.Found = $true
        } catch {
            Write-Warn "Could not parse $CLI_MANIFEST_NAME; ignoring the CLI record."
        }
    }
    return $record
}

# Treat checksum names as lookup keys only, never as paths to open.
function Read-BundleChecksums {
    $list = Join-Path $BundleDir 'SHA256SUMS.txt'
    $expected = @{}
    if (-not [System.IO.File]::Exists($list)) { return $expected }
    foreach ($line in [System.IO.File]::ReadLines($list)) {
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        if ($line -notmatch '^([0-9a-fA-F]{64}) [ *](.+)$') {
            throw 'Invalid entry in SHA256SUMS.txt'
        }
        $rel = $Matches[2] -replace '\\', '/'
        if ($expected.ContainsKey($rel)) { throw "Duplicate SHA256SUMS.txt entry for $rel" }
        $expected[$rel] = $Matches[1].ToLowerInvariant()
    }
    return $expected
}

function Assert-BundleChecksums {
    if (-not [System.IO.File]::Exists((Join-Path $BundleDir 'SHA256SUMS.txt'))) { return }
    $expected = Read-BundleChecksums
    $retiredBundleFiles = @(
        'scripts/phone_mods.luau',
        'plugins/hello.asi',
        'scripts/vise_trainer.luau',
        'scripts/reminder.luau'
    )
    foreach ($file in Get-ChildItem -LiteralPath $BundleDir -File -Recurse -Force -ErrorAction Stop) {
        $rel = $file.FullName.Substring($BundleDir.Length).TrimStart('\', '/') -replace '\\', '/'
        if ($rel -ieq 'SHA256SUMS.txt') { continue }
        if ($expected.ContainsKey($rel)) {
            if ((Get-FileSha256Lower -LiteralPath $file.FullName) -ine $expected[$rel]) {
                throw "SHA256SUMS.txt mismatch for $rel"
            }
            $expected.Remove($rel)
        } elseif ($retiredBundleFiles -icontains $rel) {
            Remove-Item -LiteralPath $file.FullName -Force -ErrorAction SilentlyContinue
            Write-Ok "Cleaned up retired bundle file '$rel'"
            continue
        } elseif ($rel -match '^(xinput1_4\.dll$|vise_core\.dll$|ViceHook\.dll$|vise\.ini$|vitrainer-bundle\.json$|(profiles|plugins|scripts|mods|tools)/)') {
            throw "SHA256SUMS.txt has no checksum for $rel"
        }
    }
    if ($expected.Count) { throw "Missing files from SHA256SUMS.txt: $($expected.Keys -join ', ')" }
    Write-Ok 'Verified bundle SHA-256 checksums'
}

# Identify the native mod loader from its exported marker without loading the DLL.
function Test-BbcXinputLoader {
    param([Parameter(Mandatory = $true)][string]$LiteralPath)
    if (-not [System.IO.File]::Exists($LiteralPath)) { return $false }
    $file = [System.IO.FileInfo]::new($LiteralPath)
    if ($file.Length -lt 64 -or $file.Length -gt 16MB) { return $false }
    $bytes = [System.IO.File]::ReadAllBytes($LiteralPath)
    if ($bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) { return $false }
    $names = [System.Text.Encoding]::ASCII.GetString($bytes)
    return ($names.IndexOf("bbc_loader_active`0", [System.StringComparison]::Ordinal) -ge 0) -and
           ($names.IndexOf("vitrainer_xinput_set_virtual_pad`0", [System.StringComparison]::Ordinal) -lt 0)
}

# Where a file lives now: a plugin or script the user moved into .disabled/ stays there.
function Resolve-DisabledRel {
    param(
        [Parameter(Mandatory = $true)][string]$Dir,
        [Parameter(Mandatory = $true)][string]$Rel
    )
    if ($Rel -ieq 'xinput1_4.dll' -and [System.IO.File]::Exists((Join-Path $Dir 'xinput1_4.dll.off')) -and
        -not [System.IO.File]::Exists((Join-Path $Dir $Rel))) {
        return 'xinput1_4.dll.off'
    }
    if ($Rel -ieq 'mods/vitrainer-bootstrap.dll' -and [System.IO.File]::Exists((Join-Path $Dir "$Rel.off")) -and
        -not [System.IO.File]::Exists((Join-Path $Dir $Rel))) {
        return "$Rel.off"
    }
    if ($Rel -ieq 'scripts/.disabled/vi_emotes.luau' -and
        [System.IO.File]::Exists((Join-Path $Dir 'scripts/vi_emotes.luau'))) {
        return 'scripts/vi_emotes.luau'
    }
    if ($Rel -match '^(plugins|scripts)/([^/]+)$') {
        $disabled = "$($Matches[1])/.disabled/$($Matches[2])"
        if ([System.IO.File]::Exists((Join-Path $Dir $disabled)) -and -not [System.IO.File]::Exists((Join-Path $Dir $Rel))) {
            return $disabled
        }
    }
    return $Rel
}

# Copies a file to <name>.pre-vitrainer.bak[-N], never replacing a different earlier backup. Returns the backup name.
function Backup-PreVITrainer {
    param([Parameter(Mandatory = $true)][string]$LiteralPath)
    $base = "$LiteralPath.pre-vitrainer.bak"
    $hash = Get-FileSha256Lower -LiteralPath $LiteralPath
    $candidate = $base
    $n = 2
    while ([System.IO.File]::Exists($candidate)) {
        if ((Get-FileSha256Lower -LiteralPath $candidate) -ceq $hash) { return (Split-Path -Leaf $candidate) }
        $candidate = "$base-$n"
        $n++
    }
    [System.IO.File]::Copy($LiteralPath, $candidate, $false)
    if ((Get-FileSha256Lower -LiteralPath $candidate) -cne $hash -or
        (Get-FileSha256Lower -LiteralPath $LiteralPath) -cne $hash) {
        throw "File changed while backing up $LiteralPath"
    }
    return (Split-Path -Leaf $candidate)
}

function Get-RunningRunners {
    $results = [System.Collections.Generic.List[object]]::new()
    foreach ($procName in $RUNNER_PROCS) {
        $procs = @()
        try {
            $procs = @(Get-Process -Name $procName -ErrorAction SilentlyContinue)
        } catch {}
        foreach ($proc in $procs) {
            $exePath = $null
            try { $exePath = $proc.Path } catch {}
            if ([string]::IsNullOrWhiteSpace($exePath)) {
                try {
                    $cim = Get-CimInstance -ClassName Win32_Process -Filter "ProcessId=$($proc.Id)" -ErrorAction SilentlyContinue
                    if ($null -ne $cim -and -not [string]::IsNullOrWhiteSpace($cim.ExecutablePath)) {
                        $exePath = $cim.ExecutablePath
                    }
                } catch {}
            }
            $dirPath = if (-not [string]::IsNullOrWhiteSpace($exePath)) {
                Normalize-DirPath (Split-Path -Parent $exePath)
            } else {
                ''
            }
            $results.Add([PSCustomObject]@{
                Name    = $procName + '.exe'
                Pid     = $proc.Id
                ExePath = $exePath
                DirPath = $dirPath
            })
        }
    }
    return @($results)
}

function Resolve-SubfolderRedirect {
    param(
        [Parameter(Mandatory = $true)][string]$Dir,
        [Parameter(Mandatory = $true)][string]$Mode # 'install' or 'uninstall'
    )

    $primaryHere = @(Get-RunnerExesInDir -Dir $Dir -PrimaryOnly)
    if ($primaryHere.Count -gt 0) {
        return [PSCustomObject]@{
            DirPath    = $Dir
            RunnerExes = $primaryHere
            Redirected = $false
        }
    }

    # CRITICAL CNF-Larp / GIMZZY / Ignition rule: auto-redirect <root> -> <root>\bin\ when bin\ has a runner exe.
    $binDir = Join-Path $Dir 'bin'
    if ([System.IO.Directory]::Exists($binDir)) {
        $binExes = @(Get-RunnerExesInDir -Dir $binDir -PrimaryOnly)
        if ($binExes.Count -gt 0) {
            $normBin = Normalize-DirPath $binDir
            $verb = if ($Mode -eq 'uninstall') { 'uninstalling from' } else { 'installing into' }
            Write-Info "Detected CNF-Larp/GIMZZY bin\ folder -> $verb $normBin"
            return [PSCustomObject]@{
                DirPath    = $normBin
                RunnerExes = $binExes
                Redirected = $true
            }
        }
    }

    # Ignition / fork root folders: auto-redirect <root> -> <root>\<fork>\bin\ when present.
    foreach ($sub in @('larp\bin', 'vodka\bin', 'minixs\bin', 'jaxe\bin', 'dilih\bin')) {
        $forkBinDir = Join-Path $Dir $sub
        if ([System.IO.Directory]::Exists($forkBinDir)) {
            $forkBinExes = @(Get-RunnerExesInDir -Dir $forkBinDir -PrimaryOnly)
            if ($forkBinExes.Count -gt 0) {
                $normForkBin = Normalize-DirPath $forkBinDir
                $verb = if ($Mode -eq 'uninstall') { 'uninstalling from' } else { 'installing into' }
                Write-Info "Detected runner $sub\ folder -> $verb $normForkBin"
                return [PSCustomObject]@{
                    DirPath    = $normForkBin
                    RunnerExes = $forkBinExes
                    Redirected = $true
                }
            }
        }
    }

    # Rust runner repo roots (e.g. VIctory / ReVIctory): auto-redirect to target\release or target\diag.
    foreach ($sub in @('target\release', 'target\diag')) {
        $subDir = Join-Path $Dir $sub
        if ([System.IO.Directory]::Exists($subDir)) {
            $subExes = @(Get-RunnerExesInDir -Dir $subDir -PrimaryOnly)
            if ($subExes.Count -gt 0) {
                $normSub = Normalize-DirPath $subDir
                $verb = if ($Mode -eq 'uninstall') { 'uninstalling from' } else { 'installing into' }
                Write-Info "Detected runner in $sub\ -> $verb $normSub"
                return [PSCustomObject]@{
                    DirPath    = $normSub
                    RunnerExes = $subExes
                    Redirected = $true
                }
            }
        }
    }

    # Fallback: check full runner list including game_scarlett_master.exe directly in $Dir.
    $allHere = @(Get-RunnerExesInDir -Dir $Dir)
    return [PSCustomObject]@{
        DirPath    = $Dir
        RunnerExes = $allHere
        Redirected = $false
    }
}

function Find-CandidateRunnerFolders {
    $seen = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    $candidates = [System.Collections.Generic.List[object]]::new()
    $sw = [System.Diagnostics.Stopwatch]::StartNew()

    $addCandidate = {
        param([string]$Dir, [string]$ExeName, [bool]$IsRunning, [string]$Source)
        $norm = Normalize-DirPath $Dir
        if ([string]::IsNullOrWhiteSpace($norm)) { return }
        if (-not [System.IO.Directory]::Exists($norm)) { return }
        if ($seen.Add($norm)) {
            $candidates.Add([PSCustomObject]@{
                DirPath       = $norm
                ExeName       = $ExeName
                IsRunning     = $IsRunning
                VITrainerInstalled = (Test-HasVITrainerInstalled -Dir $norm)
                Source        = $Source
            })
        }
    }

    $inspectDir = {
        param([string]$Dir, [string]$Source)
        if ([string]::IsNullOrWhiteSpace($Dir)) { return }
        if (-not [System.IO.Directory]::Exists($Dir)) { return }
        $exes = @(Get-RunnerExesInDir -Dir $Dir -PrimaryOnly)
        if ($exes.Count -gt 0) {
            & $addCandidate $Dir $exes[0] $false $Source
        }
        # Check CNF-Larp/GIMZZY/fork bin\, Ignition <fork>\bin\, and Rust target\ folders.
        foreach ($sub in @('bin', 'larp\bin', 'vodka\bin', 'whiskey\bin', 'minixs\bin', 'jaxe\bin', 'dilih\bin', 'target\release', 'target\diag')) {
            $subDir = Join-Path $Dir $sub
            if ([System.IO.Directory]::Exists($subDir)) {
                $subExes = @(Get-RunnerExesInDir -Dir $subDir -PrimaryOnly)
                if ($subExes.Count -gt 0) {
                    & $addCandidate $subDir $subExes[0] $false $Source
                }
            }
        }
    }

    $inspectContainer = {
        param([string]$Dir, [string]$Source, [int]$Depth = 1)
        if ([string]::IsNullOrWhiteSpace($Dir) -or -not [System.IO.Directory]::Exists($Dir)) { return }
        & $inspectDir $Dir $Source
        if ($Depth -le 0) { return }
        try {
            $children = @(Get-ChildItem -LiteralPath $Dir -Directory -ErrorAction SilentlyContinue | Select-Object -First 40)
            foreach ($ch in $children) {
                if ($sw.ElapsedMilliseconds -gt 3500) { break }
                if ($Depth -gt 1) {
                    & $inspectContainer $ch.FullName $Source ($Depth - 1)
                } else {
                    & $inspectDir $ch.FullName $Source
                }
            }
        } catch {}
    }

    # 1. Running runner processes first (highest priority).
    foreach ($rr in @(Get-RunningRunners)) {
        if (-not [string]::IsNullOrWhiteSpace($rr.DirPath)) {
            & $addCandidate $rr.DirPath $rr.Name $true 'running process'
        }
    }

    # 2. Known default runner/launcher locations (%LOCALAPPDATA%\cnf-larp, Ignition, BBC Mod Manager config, etc.).
    $localApp = $env:LOCALAPPDATA
    if (-not [string]::IsNullOrWhiteSpace($localApp)) {
        foreach ($knownRel in @('cnf-larp', 'cnf-larp\bin', 'vodka', 'vodka\bin', 'whiskey', 'whiskey\bin', 'minixs', 'minixs\bin', 'jaxe', 'jaxe\bin', 'Ignition', 'Ignition\larp', 'Ignition\larp\bin', 'Ignition\vodka', 'Ignition\vodka\bin', 'Ignition\whiskey', 'Ignition\minixs', 'Ignition\minixs\bin', 'Ignition\jaxe', 'Ignition\jaxe\bin')) {
            & $inspectDir (Join-Path $localApp $knownRel) 'LocalAppData'
        }
        $ignRoot = Join-Path $localApp 'Ignition'
        if ([System.IO.Directory]::Exists($ignRoot)) {
            & $inspectContainer $ignRoot 'Ignition' 1
        }
        $bbcCfgPath = Join-Path $localApp 'bbc-mod-manager\config.json'
        if ([System.IO.File]::Exists($bbcCfgPath)) {
            try {
                $bbcCfg = Get-Content -LiteralPath $bbcCfgPath -Raw -ErrorAction Stop | ConvertFrom-Json
                foreach ($prop in @('root', 'larp_root', 'vodka_root')) {
                    $val = $bbcCfg.$prop
                    if (-not [string]::IsNullOrWhiteSpace($val)) {
                        & $inspectDir $val 'BBC Mod Manager'
                        $bbcParent = Split-Path -Parent $val
                        if (-not [string]::IsNullOrWhiteSpace($bbcParent) -and [System.IO.Directory]::Exists($bbcParent)) {
                            & $inspectContainer $bbcParent 'Translation Layers' 1
                        }
                    }
                }
            } catch {}
        }
    }
    $roamingApp = $env:APPDATA
    if (-not [string]::IsNullOrWhiteSpace($roamingApp)) {
        & $inspectDir (Join-Path $roamingApp 'Ignition') 'AppData'
    }

    # 3. Bundle directory, its parent, and sibling directories (including nested Translation Layers\ / Launchers\).
    & $inspectDir $BundleDir 'bundle folder'
    $bundleParent = Split-Path -Parent $BundleDir
    if (-not [string]::IsNullOrWhiteSpace($bundleParent) -and [System.IO.Directory]::Exists($bundleParent)) {
        & $inspectDir $bundleParent 'parent folder'
        try {
            $siblings = @(Get-ChildItem -LiteralPath $bundleParent -Directory -ErrorAction SilentlyContinue | Select-Object -First 40)
            foreach ($sib in $siblings) {
                if ($sw.ElapsedMilliseconds -gt 3000) { break }
                if ($sib.FullName -ieq $BundleDir) { continue }
                & $inspectContainer $sib.FullName 'nearby folder' 1
            }
        } catch {}
    }

    # 4. Common user folders (Desktop, Downloads, Documents).
    $userRoots = @(
        [Environment]::GetFolderPath('Desktop'),
        (Join-Path $env:USERPROFILE 'Downloads'),
        [Environment]::GetFolderPath('MyDocuments')
    )
    foreach ($root in $userRoots) {
        if ($sw.ElapsedMilliseconds -gt 3000) { break }
        if ([string]::IsNullOrWhiteSpace($root) -or -not [System.IO.Directory]::Exists($root)) { continue }
        & $inspectDir $root 'user folder'
        try {
            $subDirs = @(Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue | Select-Object -First 60)
            foreach ($sd in $subDirs) {
                if ($sw.ElapsedMilliseconds -gt 3000) { break }
                & $inspectDir $sd.FullName 'user folder'
            }
        } catch {}
    }

    # 5. Fixed drives: targeted scan of common runner, Games, and Translation Layers folders (C:\, D:\, G:\, etc.).
    $namePatterns = @(
        '*larp*', '*cnf*', '*gimzzy*', '*ignition*', '*vodka*', '*whiskey*', '*minixs*', '*jaxe*', '*dilih*', '*ditto*',
        '*vesper*', '*victory*', '*foxhound*', '*darner*', '*oceandrive*', '*xmem*',
        '*runner*', '*translation*', '*launcher*', '*gta*', '*grand theft auto*', '*vitrainer*'
    )
    try {
        $drives = @([System.IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq [System.IO.DriveType]::Fixed -and $_.IsReady })
        # Direct fast-path probes on every fixed drive (including G:\) before budgeted walks.
        foreach ($drv in $drives) {
            $dr = $drv.RootDirectory.FullName
            foreach ($knownDriveRel in @(
                'Games\Grand Theft Auto VI\Translation Layers',
                'Games\Grand Theft Auto VI',
                'Games\GTA VI\Translation Layers',
                'Games\GTA VI',
                'Games\GTA 6\Translation Layers',
                'Games\GTA 6',
                'Grand Theft Auto VI\Translation Layers',
                'GTA VI\Translation Layers',
                'Translation Layers'
            )) {
                $p = Join-Path $dr $knownDriveRel
                if ([System.IO.Directory]::Exists($p)) {
                    & $inspectContainer $p 'drive scan' 1
                }
            }
        }
        foreach ($drv in $drives) {
            if ($sw.ElapsedMilliseconds -gt 3500) { break }
            $driveRoot = $drv.RootDirectory.FullName
            $topDirs = @()
            try {
                $topDirs = @(Get-ChildItem -LiteralPath $driveRoot -Directory -ErrorAction SilentlyContinue)
            } catch {}
            foreach ($td in $topDirs) {
                if ($sw.ElapsedMilliseconds -gt 3500) { break }
                $matchTop = $false
                foreach ($pat in $namePatterns) {
                    if ($td.Name -like $pat) { $matchTop = $true; break }
                }
                if ($matchTop) {
                    & $inspectContainer $td.FullName 'drive scan' 2
                } elseif ($td.Name -ieq 'Games' -or $td.Name -ieq 'Modding' -or $td.Name -ieq 'Emulators') {
                    try {
                        $gameDirs = @(Get-ChildItem -LiteralPath $td.FullName -Directory -ErrorAction SilentlyContinue | Select-Object -First 40)
                        foreach ($gd in $gameDirs) {
                            if ($sw.ElapsedMilliseconds -gt 3500) { break }
                            $matchGame = $false
                            foreach ($pat in $namePatterns) {
                                if ($gd.Name -like $pat) { $matchGame = $true; break }
                            }
                            if ($matchGame) {
                                & $inspectContainer $gd.FullName 'Games folder' 2
                            } else {
                                & $inspectDir $gd.FullName 'Games folder'
                            }
                        }
                    } catch {}
                }
            }
        }
    } catch {}

    return @($candidates)
}

function Show-FolderBrowserDialog {
    param([string]$Description = 'Select your runner folder (containing larp.exe, vodka.exe, minixs.exe, jaxe.exe, vesper.exe, victory.exe, or another fork .exe)')
    try {
        Add-Type -AssemblyName System.Windows.Forms -ErrorAction Stop
        $owner = New-Object System.Windows.Forms.Form
        $owner.TopMost = $true
        $owner.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen
        $owner.Opacity = 0
        $owner.ShowInTaskbar = $false

        $dlg = New-Object System.Windows.Forms.FolderBrowserDialog
        $dlg.Description = $Description
        $dlg.ShowNewFolderButton = $false
        try {
            $res = $dlg.ShowDialog($owner)
            if ($res -eq [System.Windows.Forms.DialogResult]::OK -and -not [string]::IsNullOrWhiteSpace($dlg.SelectedPath)) {
                return $dlg.SelectedPath
            }
        } finally {
            $dlg.Dispose()
            $owner.Dispose()
        }
    } catch {
        Write-Warn 'Folder picker dialog is unavailable in this session. Paste or drag-and-drop the folder path instead.'
    }
    return ''
}

function Resolve-ExplicitTargetPath {
    param(
        [Parameter(Mandatory = $true)][string]$RawPath,
        [Parameter(Mandatory = $true)][string]$Mode
    )

    $cleaned = Sanitize-UserPath $RawPath
    if ([string]::IsNullOrWhiteSpace($cleaned)) {
        Write-Err 'Target path is empty.'
        return $null
    }

    if ([System.IO.File]::Exists($cleaned)) {
        $leafName = Split-Path -Leaf $cleaned
        $parentDir = Split-Path -Parent $cleaned
        Write-Info "File '$leafName' detected -> using its folder: $parentDir"
        $cleaned = $parentDir
    }

    $targetDir = Normalize-DirPath $cleaned
    if ([string]::IsNullOrWhiteSpace($targetDir) -or -not [System.IO.Directory]::Exists($targetDir)) {
        Write-Err "Target folder does not exist: $RawPath"
        return $null
    }

    $resolved = Resolve-SubfolderRedirect -Dir $targetDir -Mode $Mode
    $targetDir = $resolved.DirPath
    $runnerExes = @($resolved.RunnerExes)

    if ($runnerExes.Count -eq 0 -and $Mode -eq 'install' -and (Test-IsPureGameDataFolder -Dir $targetDir)) {
        Write-Err "Target looks like a raw GTA VI .rpf data folder with no runner executable: $targetDir"
        Write-Host '      Select your runner folder instead (e.g. larp\bin\, vesper\, or victory\).' -ForegroundColor Yellow
        return $null
    }

    if ($runnerExes.Count -gt 0) {
        Write-Ok "Runner verified: $($runnerExes -join ', ') in $targetDir"
    } elseif ($Mode -eq 'uninstall' -and (Test-HasVITrainerInstalled -Dir $targetDir)) {
        Write-Ok "Existing VITrainer installation detected in $targetDir"
    } else {
        Write-Warn "No known runner executable found in '$targetDir'; proceeding with explicit target."
    }

    return [PSCustomObject]@{
        DirPath    = $targetDir
        RunnerExes = $runnerExes
    }
}

function Resolve-TargetRunnerFolder {
    param(
        [Parameter(Mandatory = $true)][string]$Mode # 'install' or 'uninstall'
    )

    Write-Info 'Scanning for runner folders (larp, vodka, minixs, jaxe, dilih, vesper, victory, foxhound, darner, oceandrive, etc.)...'
    $detected = @(Find-CandidateRunnerFolders)

    while ($true) {
        Write-Host ''
        if ($detected.Count -gt 0) {
            Write-Host '  Detected runner folder(s):' -ForegroundColor White
            for ($i = 0; $i -lt $detected.Count; $i++) {
                $item = $detected[$i]
                $tags = [System.Collections.Generic.List[string]]::new()
                $tags.Add($item.ExeName)
                if ($item.IsRunning) { $tags.Add('RUNNING') }
                if ($item.VITrainerInstalled) { $tags.Add('VITrainer installed') }
                $tagText = "[$($tags -join ' | ')]"
                $color = if ($item.IsRunning) { 'Yellow' } elseif ($item.VITrainerInstalled) { 'Green' } else { 'Cyan' }
                Write-Host ("    [{0}] {1}  " -f ($i + 1), $item.DirPath) -NoNewline -ForegroundColor White
                Write-Host $tagText -ForegroundColor $color
            }
            Write-Host ''
            Write-Host '  Enter a number above, paste/drag-and-drop a folder (or runner .exe),' -ForegroundColor Gray
            Write-Host '  type B to open Folder Browser, or press Enter / 0 to cancel.' -ForegroundColor Gray
        } else {
            Write-Warn 'No runner folders were auto-detected.'
            Write-Host ''
            Write-Host '  Paste or drag-and-drop your runner folder (or runner .exe) below,' -ForegroundColor Gray
            Write-Host '  type B to open Folder Browser, or press Enter / 0 to cancel.' -ForegroundColor Gray
        }
        Write-Host ''

        $rawInput = Read-PromptLine '  Target folder > '
        if ($null -eq $rawInput) { return $null }
        $trimmed = $rawInput.Trim()
        if ([string]::IsNullOrWhiteSpace($trimmed) -or $trimmed -eq '0' -or $trimmed -ieq 'q' -or $trimmed -ieq 'cancel') {
            return $null
        }

        $chosenPath = ''
        if ($trimmed -ieq 'b' -or $trimmed -ieq 'browse') {
            $chosenPath = Show-FolderBrowserDialog
            if ([string]::IsNullOrWhiteSpace($chosenPath)) {
                continue
            }
        } elseif ($trimmed -match '^\d+$') {
            $idx = [int]$trimmed - 1
            if ($idx -ge 0 -and $idx -lt $detected.Count) {
                $chosenPath = $detected[$idx].DirPath
            } else {
                Write-Warn "Invalid selection '$trimmed'. Pick 1..$($detected.Count) or paste a folder path."
                continue
            }
        } else {
            $chosenPath = Sanitize-UserPath $trimmed
        }

        if ([string]::IsNullOrWhiteSpace($chosenPath)) {
            Write-Warn 'Empty path. Please try again.'
            continue
        }

        # If the user dragged or pasted the runner .exe itself, use its parent folder cleanly.
        if ([System.IO.File]::Exists($chosenPath)) {
            $leafName = Split-Path -Leaf $chosenPath
            $parentDir = Split-Path -Parent $chosenPath
            Write-Info "File '$leafName' detected -> using its folder: $parentDir"
            $chosenPath = $parentDir
        }

        $targetDir = Normalize-DirPath $chosenPath
        if ([string]::IsNullOrWhiteSpace($targetDir) -or -not [System.IO.Directory]::Exists($targetDir)) {
            Write-Err "Folder does not exist: $chosenPath"
            continue
        }

        # Auto-redirect CNF-Larp/GIMZZY bin\, Ignition larp\bin\, or Rust target\release.
        $resolved = Resolve-SubfolderRedirect -Dir $targetDir -Mode $Mode
        $targetDir = $resolved.DirPath
        $runnerExes = @($resolved.RunnerExes)

        # Block raw .rpf-only game data folders (no runner exe).
        if ($runnerExes.Count -eq 0 -and (Test-IsPureGameDataFolder -Dir $targetDir)) {
            Write-Host ''
            Write-Host '  ====================================================================' -ForegroundColor Red
            Write-Err  'WRONG FOLDER DETECTED!'
            Write-Host '      This looks like your GTA VI .rpf game files folder (no runner .exe).' -ForegroundColor Red
            Write-Host '      Select your RUNNER folder instead (where larp.exe, vodka.exe, minixs.exe,' -ForegroundColor Yellow
            Write-Host '      jaxe.exe, vesper.exe, victory.exe, or your fork .exe lives).' -ForegroundColor Yellow
            Write-Host '  ====================================================================' -ForegroundColor Red
            continue
        }

        if ($runnerExes.Count -gt 0) {
            if ($runnerExes.Count -eq 1 -and $runnerExes[0] -ieq 'game_scarlett_master.exe') {
                Write-Warn 'Note: game_scarlett_master.exe detected. Most runners (CNF-Larp, Vesper, VIctory) use their own runner folder (e.g. larp\bin\).'
            }
            Write-Ok "Runner verified: $($runnerExes -join ', ') in $targetDir"
            return [PSCustomObject]@{
                DirPath    = $targetDir
                RunnerExes = $runnerExes
            }
        }

        # For uninstall, allow proceeding if VITrainer files are already present even without a known exe.
        if ($Mode -eq 'uninstall' -and (Test-HasVITrainerInstalled -Dir $targetDir)) {
            Write-Ok "Existing VITrainer installation detected in $targetDir"
            return [PSCustomObject]@{
                DirPath    = $targetDir
                RunnerExes = @()
            }
        }

        # Neither a known runner nor game folder -> warn clearly and require explicit confirmation.
        Write-Host ''
        Write-Warn "No supported runner executable ($($RUNNER_EXES -join ', ')) was found in:"
        Write-Host "      $targetDir" -ForegroundColor White
        $otherExes = @()
        try {
            $otherExes = @(Get-ChildItem -LiteralPath $targetDir -Filter '*.exe' -File -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name -First 8)
        } catch {}
        if ($otherExes.Count -gt 0) {
            Write-Host "      Other .exe files here: $($otherExes -join ', ')" -ForegroundColor DarkGray
        } else {
            Write-Host '      No .exe files were found in this folder at all.' -ForegroundColor DarkGray
        }
        $confirm = Read-PromptLine '  Continue with this folder anyway (custom/renamed runner)? [y/N]: '
        if ($null -ne $confirm -and $confirm.Trim() -match '^[Yy]') {
            return [PSCustomObject]@{
                DirPath    = $targetDir
                RunnerExes = $otherExes
            }
        }
    }
}

function Wait-ForRunnerClosed {
    param(
        [Parameter(Mandatory = $true)][string]$TargetDir,
        [bool]$Interactive = $true
    )
    while ($true) {
        $runningHere = @(Get-RunningRunners | Where-Object {
            -not [string]::IsNullOrWhiteSpace($_.DirPath) -and ($_.DirPath -ieq $TargetDir)
        })
        if ($runningHere.Count -eq 0) {
            return $true
        }
        $names = ($runningHere | ForEach-Object { "$($_.Name) (PID $($_.Pid))" }) -join ', '
        Write-Host ''
        Write-Warn "Runner is currently running from this folder: $names"
        Write-Host '      Please close the runner before installing/uninstalling so DLLs are not locked.' -ForegroundColor Yellow
        if (-not $Interactive) {
            return $false
        }
        $ans = Read-PromptLine '  Press Enter to re-check after closing, or type C to cancel: '
        if ($null -eq $ans -or $ans.Trim() -ieq 'c' -or $ans.Trim() -ieq 'cancel') {
            return $false
        }
    }
}

# Old in-place installs could record unrelated runner files. Apply the same
# payload boundaries on install and uninstall, even to a recorded path.
function Test-ManagedPayload {
    param([Parameter(Mandatory = $true)][string]$Rel)
    if ($Rel -match '[:\x00-\x1f]|(^|/)(\.{1,2}|\.data)(/|$)|//|[. ](/|$)' -or
        [System.IO.Path]::IsPathRooted($Rel)) { return $false }
    return (
        $Rel -in @('xinput1_4.dll', 'vise_core.dll', 'ViceHook.dll', 'vise-bundle.json', 'vise.ini', 'vitrainer.log',
                   'mods/README.txt', 'mods/stream/README.txt', 'mods/vitrainer-bootstrap.dll',
                   'tools/VITrainer-Showroom.exe', 'tools/VI-Body-Preset-Installer.exe', 'Launch-VITrainer.cmd', 'tools/VITrainer-Update.cmd') -or
        $Rel -match '^plugins/(\.disabled/)?[^/]+\.asi$' -or
        $Rel -in @('plugins/ManualTransmission.ini','plugins/NativeFirstPerson.ini','plugins/VITrainer-NativeFirstPerson.ini','plugins/VITrainer-OptionalMods.ini') -or
        $Rel -match '^plugins/lucia_emotes/poses/[^/]+\.(panim|json)$' -or
        $Rel -match '^plugins/intimacy/(packs/[^/]+|climax(?:/[^/]+)?)/[^/]+\.(panim|json|linear|bin)$' -or
        $Rel -match '^tools/discord-rpc/(gta6_rpc\.exe|config\.json|map_regions\.json|places\.json|radio_tracks\.json|vehicles\.json|LICENSE)$' -or
        $Rel -match '^plugins/body_studio/presets/[^/]+\.json$' -or
        $Rel -match '^profiles/[^/]+\.json$' -or
        $Rel -match '^mods/body_studio/presets/[^/]+\.json$' -or
        $Rel -match '^tools/[^/]+\.(py|ps1|sh|json)$' -or
        $Rel -match '^scripts/.+\.(luau|png|wav)$' -or
        $Rel -match '^scripts/vi_emotes/.+\.(vian|ogg|mp3|dds|jpg|jpeg|webp|json|txt)$' -or
        $Rel -ieq 'mods/car_wardrobe.dll'
    )
}

# Stable order matches the 13 rows in VITrainer > Mods and the shared plugin.
$OPTIONAL_MODS = @('Classic Mode','Undress Wheel','Mandy & Vicky Wardrobe Tab','Chainsaw Weapon','VI CBBE Body Studio & Naked Wardrobe','Unlocked Photomode','VI Emotes','Car Trunk Wardrobe','Native First Person','Discord RPC','Manual Transmission','Lucia Emotes','VISF')
$OPTIONAL_ALL = (1 -shl $OPTIONAL_MODS.Count) - 1
$OPTIONAL_SELECTION_REL = 'plugins/VITrainer-OptionalMods.ini'

function Read-OptionalModMask([string]$Directory) {
    $path = Join-Path $Directory $OPTIONAL_SELECTION_REL
    if (!(Test-Path -LiteralPath $path -PathType Leaf)) { return $OPTIONAL_ALL }
    try {
        $text = [IO.File]::ReadAllText($path)
        if ($text -match '(?im)^\s*mask\s*=\s*(\d+)\s*$' -and [long]$Matches[1] -le $OPTIONAL_ALL) { return [int]$Matches[1] }
    } catch {}
    return 0
}

function ConvertTo-OptionalModMask([string]$Text) {
    $value = $Text.Trim()
    if ($value -ieq 'all') { return $OPTIONAL_ALL }
    if ($value -ieq 'none') { return 0 }
    if ($value -notmatch '^\s*\d{1,2}(?:\s*[, ]\s*\d{1,2})*\s*$') { return -1 }
    $mask = 0
    foreach ($part in ($value -split '[,\s]+' | Where-Object {$_ -ne ''})) {
        $number = [int]$part
        if ($number -lt 1 -or $number -gt $OPTIONAL_MODS.Count) { return -1 }
        $mask = $mask -bor (1 -shl ($number-1))
    }
    return $mask
}

function Test-OptionalMod([int]$Mask,[int]$Row) { return (($Mask -band (1 -shl $Row)) -ne 0) }

function Show-OptionalModList([int]$Mask) {
    Write-Host ''
    for ($i=0;$i -lt $OPTIONAL_MODS.Count;$i++) {
        $mark = if (Test-OptionalMod $Mask $i) {'[x]'} else {'[ ]'}
        Write-Host ('  {0,2}. {1} {2}' -f ($i+1),$mark,$OPTIONAL_MODS[$i]) -ForegroundColor White
    }
    Write-Host ''
}

function Select-OptionalModMask([string]$Directory,[bool]$Interactive,[bool]$Removing=$false) {
    $previous = Read-OptionalModMask $Directory
    $override = $env:VITRAINER_OPTIONAL_MODS
    if (-not [string]::IsNullOrWhiteSpace($override)) {
        $selected = ConvertTo-OptionalModMask $override
        if ($selected -lt 0) { throw 'VITRAINER_OPTIONAL_MODS must be all, none, or a comma-separated list (1-13).' }
        if ($Removing) { return ($previous -band ($OPTIONAL_ALL -bxor $selected)) }
        return $selected
    }
    if (!$Interactive) { if ($Removing) { return 0 }; return $previous }
    while ($true) {
        Write-Host ''
        if ($Removing) {
            Write-Host '  Which extra mods would you like to uninstall?' -ForegroundColor Cyan
            Write-Host '    [1] All extra mods (keep VITrainer)' -ForegroundColor Green
            Write-Host '    [2] Custom - choose mods to remove' -ForegroundColor Yellow
            Write-Host '    [0] Cancel' -ForegroundColor Gray
            $choice = Read-PromptLine '  Select [1-2, 0 to cancel]: '
            if ($null -eq $choice -or $choice.Trim() -eq '0') {return -1}
            if ($choice.Trim() -eq '1') {return 0}
            if ($choice.Trim() -ne '2') {Write-Warn 'Choose 1 or 2.';continue}
        } else {
            Write-Host '  Would you like to install the optional Mods?' -ForegroundColor Cyan
            Write-Host '    [1] Yes - install all extra mods' -ForegroundColor Green
            Write-Host '    [2] No - VITrainer and script extender only' -ForegroundColor Yellow
            Write-Host '    [3] Custom - choose individual mods' -ForegroundColor Cyan
            Write-Host '    [0] Cancel' -ForegroundColor Gray
            $choice = Read-PromptLine '  Select [1-3, 0 to cancel, Enter to retain previous selection]: '
            if ($null -eq $choice -or $choice.Trim() -eq '0') {return -1}
            if ($choice.Trim() -eq '') {return $previous}
            if ($choice.Trim() -eq '1') {return $OPTIONAL_ALL}
            if ($choice.Trim() -eq '2') {return 0}
            if ($choice.Trim() -ne '3') {Write-Warn 'Choose 1, 2 or 3.';continue}
        }
        Show-OptionalModList $previous
        $verb = if ($Removing) {'remove'} else {'install'}
        Write-Host "  Enter the numbers to $verb separated by commas (e.g. 1,5,8,10)." -ForegroundColor Cyan
        Write-Host '  Type all, none, or cancel. Enter keeps the current selection.' -ForegroundColor Gray
        $custom = Read-PromptLine "  Mods to ${verb}: "
        if ($null -eq $custom -or $custom.Trim() -ieq 'cancel') {return -1}
        if ($custom.Trim() -eq '') {return $previous}
        $mask = ConvertTo-OptionalModMask $custom
        if ($mask -lt 0) {Write-Warn 'Choose numbers between 1 and 13.';continue}
        if ($Removing) {return ($previous -band ($OPTIONAL_ALL -bxor $mask))}
        return $mask
    }
}

function Get-OptionalPayloadRow([string]$Rel) {
    switch -Regex ($Rel.Replace('\','/')) {
        '^plugins/(body_studio/)|^mods/body_studio/|^tools/VI-Body-Preset-Installer\.exe$' {return 4}
        '^plugins/(\.disabled/)?vi-emotes-pose\.asi$|^scripts/vi_emotes/|^scripts/(\.disabled/|examples/)?vi_emotes\.luau$' {return 6}
        '^mods/car_wardrobe\.dll$' {return 7}
        '^plugins/(\.disabled/)?NativeFirstPerson\.(asi|ini)$|^plugins/VITrainer-NativeFirstPerson\.ini$' {return 8}
        '^scripts/(\.disabled/)?discord_rpc\.luau$|^tools/discord-rpc/' {return 9}
        '^plugins/(\.disabled/)?ManualTransmission\.(asi|ini)$' {return 10}
        '^plugins/lucia_emotes/' {return 11}
        '^plugins/intimacy/' {return 12}
        default {return -1}
    }
}

function Test-OptionalPayloadSelected([string]$Rel,[int]$Mask) {
    $row = Get-OptionalPayloadRow $Rel
    return ($row -lt 0 -or (Test-OptionalMod $Mask $row))
}

function Write-OptionalSelection([string]$TargetDir,[int]$Mask,$Journal) {
    $path = Join-Path $TargetDir $OPTIONAL_SELECTION_REL
    Write-InstallFile -Destination $path -Text ("[VITrainer]`r`nmask=$Mask`r`n") -Journal $Journal
}

function Remove-DeselectedOptionalFiles([string]$TargetDir,$Record,[int]$Mask,$Journal,[bool]$KeepPayload=$false) {
    foreach ($rel in @($Record.Hashes.Keys)) {
        $row = Get-OptionalPayloadRow $rel
        if ($row -lt 0 -or (Test-OptionalMod $Mask $row) -or -not (Test-ManagedPayload -Rel $rel)) {continue}
        if ($PRESERVED_PLUGIN_FILES -icontains $rel) {continue}
        $liveRel = Resolve-DisabledRel -Dir $TargetDir -Rel $rel
        $path = Join-Path $TargetDir ($liveRel.Replace('/','\'))
        if (!(Test-Path -LiteralPath $path -PathType Leaf)) {continue}
        if ((Get-FileSha256Lower -LiteralPath $path) -ine $Record.Hashes[$rel]) {
            Write-Info "Preserved modified or independently installed $liveRel";continue
        }
        if ($KeepPayload) {
            # Direct-to-runner extraction must keep the source for offline re-selection.
            $cache = Join-Path (Join-Path $TargetDir '.vitrainer-optional-cache') ($rel.Replace('/','\'))
            if (!(Test-Path -LiteralPath $cache -PathType Leaf)) {Write-InstallFile -Source $path -Destination $cache -Journal $Journal}
        }
        if ((Test-Path -LiteralPath "$path.pre-vitrainer.bak" -PathType Leaf) -and !$KeepPayload) {
            Write-InstallFile -Source "$path.pre-vitrainer.bak" -Destination $path -Journal $Journal
            Write-Info "Restored independently installed $liveRel"
        } else {
            $retired = Join-Path (Split-Path -Parent $path) ('.vitrainer-old-' + [IO.Path]::GetRandomFileName())
            [IO.File]::Move($path,$retired)
            $Journal.Push(@{Path=$path;Backup=$retired})
        }
    }
}

function Restore-OptionalPayloadCache([string]$TargetDir,$Record,[int]$Mask,$Journal) {
    $cacheRoot = Join-Path $TargetDir '.vitrainer-optional-cache'
    if (!(Test-Path -LiteralPath $cacheRoot -PathType Container)) {return}
    foreach ($rel in @($Record.Hashes.Keys)) {
        if ((Get-OptionalPayloadRow $rel) -lt 0 -or -not (Test-OptionalPayloadSelected $rel $Mask) -or -not (Test-ManagedPayload -Rel $rel)) {continue}
        $cache = Join-Path $cacheRoot ($rel.Replace('/','\'))
        $dest = Join-Path $TargetDir ($rel.Replace('/','\'))
        if ((Test-Path -LiteralPath $cache -PathType Leaf) -and !(Test-Path -LiteralPath $dest) -and (Get-FileSha256Lower -LiteralPath $cache) -ieq $Record.Hashes[$rel]) {
            Write-InstallFile -Source $cache -Destination $dest -Journal $Journal
        }
    }
}

function Copy-DirectoryRecursiveTracked {
    param(
        [Parameter(Mandatory = $true)][string]$SourceDir,
        [Parameter(Mandatory = $true)][string]$DestRoot,
        [Parameter(Mandatory = $true)][string]$RelRoot,
        [Parameter(Mandatory = $true)][System.Collections.Generic.List[string]]$TrackedFiles,
        [Parameter(Mandatory = $true)][bool]$SameFolder,
        [Parameter(Mandatory = $true)][hashtable]$OldHashes,
        [Parameter(Mandatory = $true)][System.Collections.IDictionary]$NewHashes,
        [Parameter(Mandatory = $true)][AllowEmptyCollection()][System.Collections.Stack]$Journal,
        [string[]]$PreserveIfExists = @(),
        [int]$OptionalMask = 8191
    )
    $normSrc = Normalize-DirPath $SourceDir
    if ([string]::IsNullOrWhiteSpace($normSrc) -or -not [System.IO.Directory]::Exists($normSrc)) {
        return 0
    }
    $destBase = Join-Path $DestRoot $RelRoot
    Ensure-Directory -DirPath $destBase

    $preserveSet = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($pf in $PreserveIfExists) {
        [void]$preserveSet.Add(($pf -replace '\\', '/'))
    }

    $count = 0
    $files = @(Get-ChildItem -LiteralPath $normSrc -File -Recurse -ErrorAction Stop)
    foreach ($f in $files) {
        $relInside = $f.FullName.Substring($normSrc.Length).TrimStart('\', '/')
        $relTarget = ($RelRoot + '/' + ($relInside -replace '\\', '/'))
        if (-not (Test-ManagedPayload -Rel $relTarget) -or -not (Test-OptionalPayloadSelected $relTarget $OptionalMask)) { continue }
        if ($SameFolder -and -not $OldHashes[$relTarget]) { continue }
        $destRel   = Resolve-DisabledRel -Dir $DestRoot -Rel $relTarget
        $destFile  = Join-Path $DestRoot ($destRel -replace '/', '\')
        if ($preserveSet.Contains($relTarget) -and [System.IO.File]::Exists($destFile)) {
            Write-Info "Preserved existing $relTarget"
            continue
        }
        $srcHash = Get-FileSha256Lower -LiteralPath $f.FullName
        $oldHash = $OldHashes[$relTarget]
        if ($SameFolder) {
            # Nothing is copied, so keep the earlier record: a differing file then counts as edited.
            $NewHashes[$relTarget] = $oldHash
        } else {
            $plugin = $relTarget -like 'plugins/*.asi'
            if (($relTarget -match '^plugins/body_studio/presets/[^/]+\.json$' -or $relTarget -match '^plugins/lucia_emotes/poses/[^/]+\.(panim|json)$') -and [System.IO.File]::Exists($destFile)) {
                $current = Get-FileSha256Lower -LiteralPath $destFile
                if ($current -cne $srcHash -and (-not $oldHash -or $current -cne $oldHash)) {
                    Write-Info "Preserved user-edited preset $relTarget"
                    if ($oldHash) { $NewHashes[$relTarget] = $oldHash }
                    $TrackedFiles.Add($relTarget)
                    continue
                }
            }
            if (($plugin -or $relTarget -like 'scripts/*') -and [System.IO.File]::Exists($destFile)) {
                $current = Get-FileSha256Lower -LiteralPath $destFile
                if ($current -cne $srcHash) {
                    if (-not $oldHash -or ($plugin -and $current -cne $oldHash)) {
                        $bak = Backup-PreVITrainer -LiteralPath $destFile
                        Write-Info "Backed up $destRel to $bak"
                    } elseif ($current -cne $oldHash) {
                        Write-Warn "Kept your edited $destRel (delete it and reinstall to get the new version)"
                        $NewHashes[$relTarget] = $oldHash
                        $TrackedFiles.Add($relTarget)
                        continue
                    }
                }
            }
            Write-InstallFile -Source $f.FullName -Destination $destFile -Journal $journal
            $NewHashes[$relTarget] = $srcHash
        }
        $TrackedFiles.Add($relTarget)
        $count++
    }
    return $count
}

# ---------------------------------------------------------------------------
# Core Install / Upgrade Implementation (returns integer exit code)
# ---------------------------------------------------------------------------
function Initialize-ShowroomCache([string]$TargetDir) {
    $helper = Join-Path $TargetDir 'tools/VITrainer-Showroom.exe'
    if (-not (Test-Path -LiteralPath $helper -PathType Leaf)) { return }
    $roots = [System.Collections.Generic.List[string]]::new()
    $addRoot = {
        param([string]$Candidate)
        if ([string]::IsNullOrWhiteSpace($Candidate)) { return }
        $clean = $Candidate.Trim().Trim('"')
        if ([string]::IsNullOrWhiteSpace($clean)) { return }
        $roots.Add($clean)
        $roots.Add((Join-Path $clean 'AMERICAS'))
    }

    # 1. Explicit environment overrides (VITrainer, Victory, LARP, VODKA).
    foreach ($envDir in @($env:VITRAINER_GAME_ROOT, $env:VICTORY_GAME_DIR, $env:LARP_GAME_DIR, $env:VODKA_GAME_DIR)) {
        & $addRoot $envDir
    }
    $additionalOrigins = @()
    if ($env:VITRAINER_GAME_EXE) {
        $gameExe = $env:VITRAINER_GAME_EXE.Trim('"')
        if (Test-Path -LiteralPath $gameExe -PathType Leaf) {
            $additionalOrigins += Split-Path -Parent $gameExe
        }
    }

    # 2. Runner config files beside TargetDir or its parent (game-dir.txt, victory.toml, options.ini, etc.).
    $runnerDirs = @($TargetDir)
    $targetParent = Split-Path -Parent $TargetDir
    if (-not [string]::IsNullOrWhiteSpace($targetParent)) { $runnerDirs += $targetParent }
    foreach ($rd in $runnerDirs) {
        $gdFile = Join-Path $rd 'game-dir.txt'
        if ([System.IO.File]::Exists($gdFile)) {
            try {
                foreach ($line in @(Get-Content -LiteralPath $gdFile -ErrorAction Stop)) {
                    $t = $line.Trim()
                    if (-not [string]::IsNullOrWhiteSpace($t) -and -not $t.StartsWith('#') -and -not $t.StartsWith(';')) {
                        & $addRoot $t
                        break
                    }
                }
            } catch {}
        }
        foreach ($cfgName in @('victory.toml', 'larp.toml', 'vodka.toml', 'whiskey.toml', 'options.ini')) {
            $cfgFile = Join-Path $rd $cfgName
            if (-not [System.IO.File]::Exists($cfgFile)) { continue }
            try {
                foreach ($line in @(Get-Content -LiteralPath $cfgFile -ErrorAction Stop)) {
                    if ($line -match '^\s*(?:game_dir|gameDir|game_root|game_path)\s*=\s*["'']?([^"'';#]+?)["'']?\s*$') {
                        & $addRoot $Matches[1]
                    }
                }
            } catch {}
        }
    }

    # 3. Launcher app configs (VODKA Launcher, BBC Mod Manager).
    if (-not [string]::IsNullOrWhiteSpace($env:APPDATA)) {
        $vodkaCfg = Join-Path $env:APPDATA 'app.skuza.vodka\launcher-config.json'
        if ([System.IO.File]::Exists($vodkaCfg)) {
            try {
                $j = Get-Content -LiteralPath $vodkaCfg -Raw -ErrorAction Stop | ConvertFrom-Json
                if ($j.paths -and $j.paths.gameDir) { & $addRoot $j.paths.gameDir }
            } catch {}
        }
    }
    if (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        $bbcCfg = Join-Path $env:LOCALAPPDATA 'bbc-mod-manager\config.json'
        if ([System.IO.File]::Exists($bbcCfg)) {
            try {
                $j = Get-Content -LiteralPath $bbcCfg -Raw -ErrorAction Stop | ConvertFrom-Json
                if ($j.game_dir) { & $addRoot $j.game_dir }
            } catch {}
        }
    }

    # 4. Ancestor & sibling folders around TargetDir and BundleDir.
    foreach ($origin in (@($TargetDir, $BundleDir) + $additionalOrigins)) {
        $dir = [System.IO.DirectoryInfo]::new($origin)
        for ($i = 0; $null -ne $dir -and $i -lt 5; ++$i) {
            & $addRoot $dir.FullName
            $dir = $dir.Parent
        }
    }

    # 5. Fast fixed-drive fallback across all drives (C:\, D:\, G:\, etc.) when runner is installed elsewhere.
    $testGameRoot = {
        param([string]$Root)
        if ([string]::IsNullOrWhiteSpace($Root) -or -not [System.IO.Directory]::Exists($Root)) { return $false }
        return (Test-Path -LiteralPath (Join-Path $Root 'data.rpf') -PathType Leaf) -and
               (Test-Path -LiteralPath (Join-Path $Root 'data/ttdb/ui/ttdb_ui.ttpf') -PathType Leaf)
    }

    $resolvedRoot = $null
    foreach ($root in ($roots | Select-Object -Unique)) {
        if (& $testGameRoot $root) { $resolvedRoot = $root; break }
    }

    if (-not $resolvedRoot) {
        try {
            $drives = @([System.IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq [System.IO.DriveType]::Fixed -and $_.IsReady })
            $driveCandidates = [System.Collections.Generic.List[string]]::new()
            foreach ($drv in $drives) {
                $dr = $drv.RootDirectory.FullName
                foreach ($directRel in @(
                    'AMERICAS',
                    'Games\Grand Theft Auto VI\AMERICAS',
                    'Games\Grand Theft Auto VI',
                    'Games\GTA VI\AMERICAS',
                    'Games\GTA VI',
                    'Games\GTA 6\AMERICAS',
                    'Games\GTA 6',
                    'Grand Theft Auto VI\AMERICAS',
                    'GTA VI\AMERICAS'
                )) {
                    $driveCandidates.Add((Join-Path $dr $directRel))
                }
                foreach ($top in @(Get-ChildItem -LiteralPath $dr -Directory -ErrorAction SilentlyContinue)) {
                    if ($top.Name -ieq 'AMERICAS' -or $top.Name -like '*gta*' -or $top.Name -like '*grand theft auto*') {
                        $driveCandidates.Add($top.FullName)
                        $driveCandidates.Add((Join-Path $top.FullName 'AMERICAS'))
                    } elseif ($top.Name -ieq 'Games' -or $top.Name -ieq 'Modding') {
                        foreach ($gd in @(Get-ChildItem -LiteralPath $top.FullName -Directory -ErrorAction SilentlyContinue | Select-Object -First 40)) {
                            $driveCandidates.Add($gd.FullName)
                            $driveCandidates.Add((Join-Path $gd.FullName 'AMERICAS'))
                        }
                    }
                }
            }
            foreach ($cand in ($driveCandidates | Select-Object -Unique)) {
                if (& $testGameRoot $cand) { $resolvedRoot = $cand; break }
            }
        } catch {}
    }

    if ($resolvedRoot) {
        $cache = Join-Path $TargetDir 'tools/showroom'
        try {
            Write-Host "  [*] Preparing vehicle showroom images from $resolvedRoot"
            & $helper $resolvedRoot $cache
            if ($LASTEXITCODE -ne 0) { Write-Warn 'The local showroom cache could not be prepared.' }
        } catch {
            Write-Warn "The local showroom cache could not be prepared: $_"
        }
        return
    }
    Write-Warn 'Showroom assets were not found near this runner. Set VITRAINER_GAME_ROOT to the folder with data.rpf and rerun the installer to prepare previews.'
}

function Invoke-InstallCore {
    param(
        [Parameter(Mandatory = $true)][string]$TargetDir,
        [string[]]$RunnerExes = @(),
        [bool]$Interactive = $true
    )

    if (-not (Test-BundleReady)) {
        Show-MissingPayloadMessage
        return 2
    }

    $sameFolder = ($TargetDir -ieq $BundleDir)

    if (-not (Wait-ForRunnerClosed -TargetDir $TargetDir -Interactive $Interactive)) {
        Write-Err 'Runner process is still running from the target folder; close it and try again.'
        return 3
    }

    Write-Host ''
    $promptMods = $Interactive -or $env:VITRAINER_UPDATE_INTERACTIVE -eq '1'
    $autoUpdate = Get-AutoUpdateOptIn $TargetDir
    $launchTarget = if ($autoUpdate) { Resolve-LaunchTarget $TargetDir $RunnerExes } else { '' }
    if ($autoUpdate -and !$launchTarget) { throw 'Select a valid launch target before enabling automatic updates.' }
    $optionalMask = Select-OptionalModMask $TargetDir $promptMods
    if ($optionalMask -lt 0) {Write-Info 'Install cancelled.'; return 0}
    Write-Info "Installing VITrainer into: $TargetDir"
    if ($sameFolder) {
        Write-Info 'Bundle is already extracted directly inside the runner folder; verifying layout in place.'
    }

    $trackedFiles = [System.Collections.Generic.List[string]]::new()
    $iniStatus = 'created'
    $journal = [System.Collections.Stack]::new()
    $committed = $false

    try {
        if (-not $sameFolder) { Assert-BundleChecksums }
        $record = Read-InstallRecord -Dir $TargetDir
        if (-not $sameFolder) { Invoke-CanonicalMigration -TargetDir $TargetDir -Record $record -Journal $journal }
        if ($sameFolder) {
            # An extracted bundle can share its tree with personal scripts,
            # plugins and saves. Never infer ownership from presence alone.
            $listed = Read-BundleChecksums
            foreach ($rel in $listed.Keys) { $record.Hashes[$rel] = $listed[$rel] }
        }
        if ($sameFolder) {Restore-OptionalPayloadCache $TargetDir $record $optionalMask $journal}
        Remove-DeselectedOptionalFiles $TargetDir $record $optionalMask $journal $sameFolder
        $newHashes = [ordered]@{}
        $bridgeRel = 'mods/vitrainer-bootstrap.dll'
        $bridgeSource = Join-Path $BundleDir $bridgeRel
        $coreFiles = @('vise_core.dll', 'ViceHook.dll')
        if (Test-BbcXinputLoader -LiteralPath (Join-Path $TargetDir 'xinput1_4.dll')) {
            if (-not [System.IO.File]::Exists($bridgeSource)) {
                throw 'This bundle is missing the compatibility bootstrap needed by the installed XInput loader.'
            }
            Write-Ok 'Preserved the installed XInput loader. VITrainer will start through its compatibility bootstrap.'
        } else {
            $coreFiles = @('xinput1_4.dll') + $coreFiles
        }

        # 1. Preserve third-party proxies and local core builds before replacing either DLL.
        $xinputBak = Join-Path $TargetDir 'xinput1_4.dll.pre-vitrainer.bak'
        foreach ($dll in $coreFiles) {
            $liveDll = Resolve-DisabledRel -Dir $TargetDir -Rel $dll
            $dst = Join-Path $TargetDir $liveDll
            if ($sameFolder -or -not [System.IO.File]::Exists($dst)) { continue }
            $current = Get-FileSha256Lower -LiteralPath $dst
            if ($current -cne $record.Hashes[$dll] -and
                $current -cne (Get-FileSha256Lower -LiteralPath (Join-Path $BundleDir $dll))) {
                $bak = Backup-PreVITrainer -LiteralPath $dst
                Write-Info "Backed up pre-existing $liveDll to $bak"
            }
        }
        $hasXinputBackup = [System.IO.File]::Exists($xinputBak)

        # 2. Core runtime DLLs.
        foreach ($dll in $coreFiles) {
            $src = Join-Path $BundleDir $dll
            $liveDll = Resolve-DisabledRel -Dir $TargetDir -Rel $dll
            $dst = Join-Path $TargetDir $liveDll
            if (-not $sameFolder) {
                Write-InstallFile -Source $src -Destination $dst -Journal $journal
            }
            if ($sameFolder -and -not $record.Hashes[$dll]) { continue }
            $trackedFiles.Add($dll)
            $newHashes[$dll] = if ($sameFolder) { $record.Hashes[$dll] } else { Get-FileSha256Lower -LiteralPath $src }
            Write-Ok "Installed $liveDll"
        }

        # 2b. Machine-readable bundle manifest (when present in bundle).
        $srcBundleManifest = Join-Path $BundleDir 'vise-bundle.json'
        if ([System.IO.File]::Exists($srcBundleManifest)) {
            $dstBundleManifest = Join-Path $TargetDir 'vise-bundle.json'
            if (-not $sameFolder) {
                Write-InstallFile -Source $srcBundleManifest -Destination $dstBundleManifest -Journal $journal
            }
            if (-not $sameFolder -or $record.Hashes['vise-bundle.json']) {
                $trackedFiles.Add('vise-bundle.json')
                $newHashes['vise-bundle.json'] = if ($sameFolder) { $record.Hashes['vise-bundle.json'] } else { Get-FileSha256Lower -LiteralPath $srcBundleManifest }
            }
            Write-Ok 'Installed vise-bundle.json'
        }

        # 3. vise.ini: preserve existing config unconditionally on upgrade; create default only if missing.
        $bundleIni = Join-Path $BundleDir 'vise.ini'
        $targetIni = Join-Path $TargetDir 'vise.ini'
        $bundleIniText = if ([System.IO.File]::Exists($bundleIni)) {
            [System.IO.File]::ReadAllText($bundleIni)
        } else {
            $DEFAULT_VITRAINER_INI
        }

        if ([System.IO.File]::Exists($targetIni)) {
            $iniStatus = 'preserved (existing config kept)'
            # Carry the original digest through upgrades. An existing config
            # with no digest was never ours to delete.
            if ($record.Hashes['vise.ini']) { $newHashes['vise.ini'] = $record.Hashes['vise.ini'] }
            Write-Ok 'Preserved existing vise.ini'
        } else {
            Write-InstallFile -Destination $targetIni -Text $bundleIniText -Journal $journal
            $iniStatus = 'created'
            $newHashes['vise.ini'] = Get-FileSha256Lower -LiteralPath $targetIni
            Write-Ok 'Created default vise.ini'
        }
        if ($newHashes['vise.ini']) { $trackedFiles.Add('vise.ini') }

        # 4. Copy profiles/, plugins/ (preserving user plugin configs), scripts/ (preserving user scripts), tools/.
        $profilesCount = Copy-DirectoryRecursiveTracked -SourceDir (Join-Path $BundleDir 'profiles') -DestRoot $TargetDir -RelRoot 'profiles' -TrackedFiles $trackedFiles -SameFolder $sameFolder -OldHashes $record.Hashes -NewHashes $newHashes -Journal $journal -OptionalMask $optionalMask
        Write-Ok "Installed profiles/ ($profilesCount file(s))"

        # Adopt a previously installed active first-person plugin; fresh installs start disabled.
        $existingFpActive = [System.IO.File]::Exists((Join-Path $TargetDir 'plugins/NativeFirstPerson.asi'))
        $fpGate = Join-Path $TargetDir 'plugins/VITrainer-NativeFirstPerson.ini'
        $hadFpGate = [System.IO.File]::Exists($fpGate)
        $pluginsCount = Copy-DirectoryRecursiveTracked -SourceDir (Join-Path $BundleDir 'plugins') -DestRoot $TargetDir -RelRoot 'plugins' -TrackedFiles $trackedFiles -SameFolder $sameFolder -OldHashes $record.Hashes -NewHashes $newHashes -Journal $journal -PreserveIfExists $PRESERVED_PLUGIN_FILES -OptionalMask $optionalMask
        if (-not $sameFolder -and (Test-OptionalMod $optionalMask 8)) {
            $fpGateText = [System.IO.File]::ReadAllText($fpGate)
            $liveValue = if ($fpGateText -match '(?im)^\s*live_enabled\s*=\s*(1|0|true|false)') { $Matches[1] } elseif ($hadFpGate -and $fpGateText -match '(?im)^\s*enabled\s*=\s*(1|0|true|false)') { $Matches[1] } elseif ($existingFpActive -and -not $hadFpGate) { '1' } else { '0' }
            if ($existingFpActive -and -not $hadFpGate) { $liveValue = '1' }
            $fpGateText = "[VITrainer]" + [Environment]::NewLine + "enabled=1" + [Environment]::NewLine + "live_enabled=$liveValue" + [Environment]::NewLine
            Write-InstallFile -Text $fpGateText -Destination $fpGate -Journal $journal
            $newHashes['plugins/VITrainer-NativeFirstPerson.ini'] = Get-FileSha256Lower -LiteralPath $fpGate
        }
        if (-not $sameFolder -and (Test-OptionalMod $optionalMask 10)) {
            $mtPath = Join-Path $TargetDir 'plugins/ManualTransmission.ini'
            if (Test-Path -LiteralPath $mtPath -PathType Leaf) {
                $mtText = [System.IO.File]::ReadAllText($mtPath)
                $oldUp = '(?im)^([ \t]*shift_up[ \t]*=[ \t]*)X(?=[ \t]*(?:[;#][^\r\n]*)?\r?$)'
                $oldDown = '(?im)^([ \t]*shift_down[ \t]*=[ \t]*)B(?=[ \t]*(?:[;#][^\r\n]*)?\r?$)'
                if ($mtText -notmatch '(?m)^; VITrainer controller defaults v2\.4\.9\r?$' -and $mtText -match $oldUp -and $mtText -match $oldDown) {
                    $mtText = $mtText -replace $oldUp, '${1}B' -replace $oldDown, '${1}X'
                    $mtText = "; VITrainer controller defaults v2.4.9" + [Environment]::NewLine + $mtText
                    Write-InstallFile -Text $mtText -Destination $mtPath -Journal $journal
                    $newHashes['plugins/ManualTransmission.ini'] = Get-FileSha256Lower -LiteralPath $mtPath
                }
            }
        }
        Write-Ok "Installed plugins/ ($pluginsCount file(s))"

        $scriptsCount = Copy-DirectoryRecursiveTracked -SourceDir (Join-Path $BundleDir 'scripts') -DestRoot $TargetDir -RelRoot 'scripts' -TrackedFiles $trackedFiles -SameFolder $sameFolder -OldHashes $record.Hashes -NewHashes $newHashes -Journal $journal -OptionalMask $optionalMask
        Write-Ok "Installed scripts/ ($scriptsCount file(s))"

        # Clean up legacy pre-v0.4 active starter files that were moved into
        # plugins/.disabled/ or scripts/examples/ so upgrades do not keep old hotkeys active.
        $retiredDefaults = @(
            @{ Active = 'plugins\hello.asi';        Moved = 'plugins\.disabled\hello.asi' }
            @{ Active = 'scripts\vise_trainer.luau'; Moved = 'scripts\examples\vise_trainer.luau' }
            @{ Active = 'scripts\reminder.luau';     Moved = 'scripts\examples\reminder.luau' }
        )
        foreach ($item in $retiredDefaults) {
            if (-not (Test-OptionalPayloadSelected $item.Active $optionalMask)) { continue }
            $oldFile   = Join-Path $TargetDir $item.Active
            $movedFile = Join-Path $TargetDir $item.Moved
            $activeRel = $item.Active -replace '\\', '/'
            # A manifest that does not list the active path means the user put the file there.
            $userAdded = $record.Found -and ($record.Files -notcontains $activeRel)
            if (-not $sameFolder -and -not $userAdded -and [System.IO.File]::Exists($oldFile) -and [System.IO.File]::Exists($movedFile)) {
                try {
                    if ($activeRel -like 'scripts/*') {
                        $current = Get-FileSha256Lower -LiteralPath $oldFile
                        $oldHash = $record.Hashes[$activeRel]
                        if ($oldHash -and $current -cne $oldHash) {
                            Write-Warn "Kept your edited $($item.Active)"
                            continue
                        }
                        if (-not $oldHash -and $current -cne (Get-FileSha256Lower -LiteralPath $movedFile)) {
                            $bak = Backup-PreVITrainer -LiteralPath $oldFile
                            Write-Info "Backed up $($item.Active) to $bak"
                        }
                    }
                    $retired = Join-Path (Split-Path -Parent $oldFile) ('.vitrainer-old-' + [System.IO.Path]::GetRandomFileName())
                    [System.IO.File]::Move($oldFile, $retired)
                    $journal.Push(@{ Path = $oldFile; Backup = $retired })
                    Write-Ok "Removed retired starter '$($item.Active)' (now in $($item.Moved))"
                } catch {}
            }
        }

        # Remove superseded legacy phone_mods.luau (replaced by vitrainer_phone_folder.luau).
        $legacyPhoneMods = Join-Path $TargetDir 'scripts\phone_mods.luau'
        if ([System.IO.File]::Exists($legacyPhoneMods)) {
            try {
                $retired = Join-Path (Split-Path -Parent $legacyPhoneMods) ('.vitrainer-old-' + [System.IO.Path]::GetRandomFileName())
                [System.IO.File]::Move($legacyPhoneMods, $retired)
                $journal.Push(@{ Path = $legacyPhoneMods; Backup = $retired })
                Write-Ok "Removed superseded 'scripts\phone_mods.luau' (replaced by vitrainer_phone_folder.luau)"
            } catch {}
        }

        $bundleToolsDir = Join-Path $BundleDir 'tools'
        if ([System.IO.Directory]::Exists($bundleToolsDir)) {
            $toolsCount = Copy-DirectoryRecursiveTracked -SourceDir $bundleToolsDir -DestRoot $TargetDir -RelRoot 'tools' -TrackedFiles $trackedFiles -SameFolder $sameFolder -OldHashes $record.Hashes -NewHashes $newHashes -Journal $journal -PreserveIfExists $PRESERVED_PLUGIN_FILES -OptionalMask $optionalMask
            Write-Ok "Installed tools/ ($toolsCount file(s))"
            Initialize-ShowroomCache $TargetDir
        }

        # 5. Prepare mods/ and mods/stream/ (preserving any user mods!).
        $modsDir   = Join-Path $TargetDir 'mods'
        $streamDir = Join-Path $modsDir 'stream'
        Ensure-Directory -DirPath $modsDir
        Ensure-Directory -DirPath $streamDir

        # Install the one native bootstrap we own. Leave the rest of the mods tree alone.
        if ([System.IO.File]::Exists($bridgeSource)) {
            $bridgeDest = Join-Path $TargetDir (Resolve-DisabledRel -Dir $TargetDir -Rel $bridgeRel)
            $sourceHash = Get-FileSha256Lower -LiteralPath $bridgeSource
            if (-not $sameFolder) {
                if ([System.IO.File]::Exists($bridgeDest)) {
                    $existingHash = Get-FileSha256Lower -LiteralPath $bridgeDest
                    if ($existingHash -cne $sourceHash -and $existingHash -cne $record.Hashes[$bridgeRel]) {
                        throw "The folder already contains a different $bridgeRel. The installer left it in place."
                    }
                }
                Write-InstallFile -Source $bridgeSource -Destination $bridgeDest -Journal $journal
            }
            $newHashes[$bridgeRel] = $sourceHash
            $trackedFiles.Add($bridgeRel)
        }

        $wardrobeRel = 'mods/car_wardrobe.dll'
        $wardrobeSource = Join-Path $BundleDir $wardrobeRel
        $wardrobeDest = Join-Path $TargetDir $wardrobeRel
        if ((Test-OptionalMod $optionalMask 7) -and [System.IO.File]::Exists($wardrobeSource)) {
            $wardrobeHash = Get-FileSha256Lower -LiteralPath $wardrobeSource
            if (-not $sameFolder) {
                if ([System.IO.File]::Exists($wardrobeDest) -and
                    (Get-FileSha256Lower -LiteralPath $wardrobeDest) -cne $wardrobeHash) {
                    $null = Backup-PreVITrainer -LiteralPath $wardrobeDest
                }
                Write-InstallFile -Source $wardrobeSource -Destination $wardrobeDest -Journal $journal
            }
            $trackedFiles.Add($wardrobeRel)
            $newHashes[$wardrobeRel] = $wardrobeHash
        }

        # Only seed missing guides.
        foreach ($rel in @('mods/README.txt', 'mods/stream/README.txt')) {
            $dst = Join-Path $TargetDir $rel
            $src = Join-Path $BundleDir $rel
            if ([System.IO.File]::Exists($dst)) {
                if (-not $record.Hashes[$rel]) { continue }
                $newHashes[$rel] = $record.Hashes[$rel]
            } else {
                if ([System.IO.File]::Exists($src)) {
                    Write-InstallFile -Source $src -Destination $dst -Journal $journal
                } else {
                    $guide = if ($rel -eq 'mods/README.txt') { $DEFAULT_MODS_README } else { $DEFAULT_STREAM_README }
                    Write-InstallFile -Text $guide -Destination $dst -Journal $journal
                }
                $newHashes[$rel] = Get-FileSha256Lower -LiteralPath $dst
            }
            $trackedFiles.Add($rel)
        }
        Write-Ok 'Prepared mods/ and mods/stream/ (existing user mods preserved)'

        # Seed VI CBBE Body Studio starter presets under plugins/body_studio/presets/
        # (kept out of mods/ so vise-vfs.asi stays in standby when the user has no VFS mods).
        $bundlePresetsDir = Join-Path $BundleDir 'plugins\body_studio\presets'
        if ((Test-OptionalMod $optionalMask 4) -and [System.IO.Directory]::Exists($bundlePresetsDir)) {
            $presetSrcFiles = @(Get-ChildItem -LiteralPath $bundlePresetsDir -Filter '*.json' -File -ErrorAction SilentlyContinue)
            if ($presetSrcFiles.Count -gt 0) {
                $seeded = 0
                $dstBodyRoot = Join-Path $TargetDir 'plugins\body_studio'
                $dstPresetsDir = Join-Path $dstBodyRoot 'presets'
                Ensure-Directory -DirPath $dstPresetsDir

                # Migrate any legacy VITrainer-installed presets/assignments out of mods\body_studio\
                # so vise-vfs.asi doesn't hook fiDevice::GetDevice for body_studio JSONs.
                $legacyBodyRoot = Join-Path $TargetDir 'mods\body_studio'
                if ([System.IO.Directory]::Exists($legacyBodyRoot)) {
                    foreach ($cfgName in @('assignments.json', 'garment_refit.json', 'live_preview.json')) {
                        $srcCfg = Join-Path $legacyBodyRoot $cfgName
                        $dstCfg = Join-Path $dstBodyRoot $cfgName
                        if ([System.IO.File]::Exists($srcCfg)) {
                            if (-not [System.IO.File]::Exists($dstCfg)) {
                                [System.IO.File]::Copy($srcCfg, $dstCfg, $false)
                            }
                            Remove-Item -LiteralPath $srcCfg -Force -ErrorAction SilentlyContinue
                        }
                    }
                    $legacyPresetsDir = Join-Path $legacyBodyRoot 'presets'
                    if ([System.IO.Directory]::Exists($legacyPresetsDir)) {
                        foreach ($lf in @(Get-ChildItem -LiteralPath $legacyPresetsDir -Filter '*.json' -File -ErrorAction SilentlyContinue)) {
                            $dstMoved = Join-Path $dstPresetsDir $lf.Name
                            if (-not [System.IO.File]::Exists($dstMoved)) {
                                [System.IO.File]::Copy($lf.FullName, $dstMoved, $false)
                            }
                            Remove-Item -LiteralPath $lf.FullName -Force -ErrorAction SilentlyContinue
                        }
                        if (@(Get-ChildItem -LiteralPath $legacyPresetsDir -Force -ErrorAction SilentlyContinue).Count -eq 0) {
                            Remove-Item -LiteralPath $legacyPresetsDir -Force -ErrorAction SilentlyContinue
                        }
                    }
                    if (@(Get-ChildItem -LiteralPath $legacyBodyRoot -Force -ErrorAction SilentlyContinue).Count -eq 0) {
                        Remove-Item -LiteralPath $legacyBodyRoot -Force -ErrorAction SilentlyContinue
                    }
                }

                foreach ($pf in $presetSrcFiles) {
                    $rel = "plugins/body_studio/presets/$($pf.Name)"
                    $dst = Join-Path $dstPresetsDir $pf.Name
                    if ([System.IO.File]::Exists($dst)) {
                        if ($record.Hashes[$rel]) { $newHashes[$rel] = $record.Hashes[$rel] }
                    } else {
                        if (-not $sameFolder) {
                            Write-InstallFile -Source $pf.FullName -Destination $dst -Journal $journal
                        }
                        $newHashes[$rel] = Get-FileSha256Lower -LiteralPath $pf.FullName
                        $seeded++
                    }
                    $trackedFiles.Add($rel)
                }
                Write-Ok "Prepared VI CBBE starter presets in plugins/body_studio/presets/ ($($presetSrcFiles.Count) preset(s), $seeded new)"
            }
        }

        Write-OptionalSelection $TargetDir $optionalMask $journal
        $trackedFiles.Add($OPTIONAL_SELECTION_REL)
        $newHashes[$OPTIONAL_SELECTION_REL] = Get-FileSha256Lower -LiteralPath (Join-Path $TargetDir $OPTIONAL_SELECTION_REL)
        $launchFiles = @('Launch-VITrainer.cmd','tools/VITrainer-Update.cmd')
        if ($autoUpdate) {
            $source = Join-Path $BundleDir 'Launch-VITrainer.cmd'
            if (!$sameFolder) { Write-InstallFile -Source $source -Destination (Join-Path $TargetDir $launchFiles[0]) -Journal $journal }
            Write-InstallFile -Source $env:VITRAINER_SCRIPT_PATH -Destination (Join-Path $TargetDir $launchFiles[1]) -Journal $journal
            foreach ($rel in $launchFiles) {
                $trackedFiles.Add($rel)
                $newHashes[$rel] = Get-FileSha256Lower -LiteralPath (Join-Path $TargetDir $rel)
            }
        } else {
            foreach ($rel in $launchFiles) {
                $old = Join-Path $TargetDir $rel
                if ([IO.File]::Exists($old) -and $record.Hashes[$rel] -eq (Get-FileSha256Lower -LiteralPath $old)) {
                    Remove-Retired -LiteralPath $old -Journal $journal
                }
            }
        }
        # 6. Save clean install manifest for reliable future uninstall.
        $uniqueTracked = @($trackedFiles | Select-Object -Unique | Sort-Object)
        $manifestObj = [ordered]@{
            schema                    = 'vitrainer.installer_manifest.v1'
            installed_at_utc          = [DateTime]::UtcNow.ToString('o')
            bundle_name               = $BundleFolderName
            optional_mod_mask         = $optionalMask
            auto_update               = $autoUpdate
            launch_target             = $launchTarget
            runner_exes               = @($RunnerExes)
            backed_up_existing_xinput = $hasXinputBackup
            installed_files           = $uniqueTracked
            file_hashes               = $newHashes
        }
        $manifestPath = Join-Path $TargetDir $MANIFEST_NAME
        $manifestJson = ($manifestObj | ConvertTo-Json -Depth 4) + "`n"
        Write-InstallFile -Destination $manifestPath -Text $manifestJson -Journal $journal

        $committed = $true
        if ($autoUpdate) { Write-Ok 'Use Launch-VITrainer.cmd inside your runner folder to check for updates before launch.' }

        # 7. Summary banner.
        $installedPlugins = @()
        try {
            $installedPlugins = @(Get-ChildItem -LiteralPath (Join-Path $TargetDir 'plugins') -Filter '*.asi' -File -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -ExpandProperty Name)
        } catch {}

        Write-Host ''
        Write-Host '  ====================================================================' -ForegroundColor Green
        Write-Host '   VITrainer INSTALLED SUCCESSFULLY!' -ForegroundColor Green
        Write-Host '  ====================================================================' -ForegroundColor Green
        Write-Host "  Target folder : $TargetDir" -ForegroundColor White
        if ($RunnerExes.Count -gt 0) {
            Write-Host "  Runner        : $($RunnerExes -join ', ')" -ForegroundColor White
        }
        Write-Host "  Plugins       : $($installedPlugins -join ', ')" -ForegroundColor White
        Write-Host "  Config        : vise.ini ($iniStatus)" -ForegroundColor White
        Write-Host "  Optional mods : $(@(0..12 | Where-Object { Test-OptionalMod $optionalMask $_ }).Count)/13 selected" -ForegroundColor Cyan
        Write-Host ''
        Write-Host '  Next steps:' -ForegroundColor Cyan
        Write-Host '    1. Launch your runner as usual -- VITrainer loads automatically.' -ForegroundColor Gray
        if ($installedPlugins -contains 'vise-menu.asi') {
            Write-Host '    2. Press F4 in-game to open the VITrainer Trainer Menu.' -ForegroundColor Gray
        }
        if ($installedPlugins -contains 'vise-mnk.asi') {
            Write-Host '    3. PC Mouse & Keyboard (vise-mnk.asi) is active by default (F2 = Mouse Look).' -ForegroundColor Gray
        }
        Write-Host '    4. Drop Luau scripts into scripts/ (auto hot-reload) and asset' -ForegroundColor Gray
        Write-Host '       overrides/add-ons into mods/ or mods/stream/. Manage them in-game' -ForegroundColor Gray
        Write-Host '       under More Features > Scripts & Mods.' -ForegroundColor Gray
        Write-Host ''
        return 0
    } catch [System.UnauthorizedAccessException] {
        Write-Host ''
        Write-Err "Permission denied while writing to '$TargetDir'."
        Write-Host '      Try right-clicking Install-VITrainer.cmd -> "Run as administrator",' -ForegroundColor Yellow
        Write-Host '      or move your runner folder outside Program Files.' -ForegroundColor Yellow
        return 1
    } catch [System.IO.IOException] {
        Write-Host ''
        Write-Err "File copy failed (file may be locked by a running runner): $($_.Exception.Message)"
        Write-Host '      Close your runner completely and run Install-VITrainer.cmd again.' -ForegroundColor Yellow
        return 3
    } catch {
        Write-Host ''
        Write-Err "Install failed: $($_.Exception.Message)"
        return 1
    } finally {
        Complete-InstallJournal -Journal $journal -Committed $committed
    }
}

# ---------------------------------------------------------------------------
# Core Uninstall Implementation (returns integer exit code)
# ---------------------------------------------------------------------------
function Invoke-UninstallCore {
    param(
        [Parameter(Mandatory = $true)][string]$TargetDir,
        [bool]$Interactive = $true
    )

    if (-not (Wait-ForRunnerClosed -TargetDir $TargetDir -Interactive $Interactive)) {
        Write-Err 'Runner process is still running from the target folder; close it and try again.'
        return 3
    }

    # Gather files to remove (manifest + known VITrainer files).
    $manifestPath = Join-Path $TargetDir $MANIFEST_NAME
    $filesToRemove = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)

    $record = Read-InstallRecord -Dir $TargetDir
    foreach ($rf in $record.Files) {
        [void]$filesToRemove.Add($rf)
    }

    # Standard VITrainer files (covers manual/Ignition installs too; never includes runner exes, SDL3.dll, or user mods/saves).
    $knownVITrainerFiles = @(
        'xinput1_4.dll',
        'vise_core.dll',
        'vise-bundle.json',
        'vise.ini',
        'vitrainer.log',
        'profiles/1.0.2.1.json',
        'profiles/natives.1.0.2.1.json',
        'profiles/natives.example.json',
        'profiles/schema.json',
        'plugins/hello.asi',
        'plugins/.disabled/hello.asi',
        'plugins/vise-luau.asi',
        'plugins/vise-menu.asi',
        'plugins/vise-vfs.asi',
        'plugins/vise-mnk.asi',
        'scripts/reminder.luau',
        'scripts/vise_trainer.luau',
        'mods/README.txt',
        'mods/stream/README.txt',
        'mods/vitrainer-bootstrap.dll',
        'tools/vise-manage.py',
        'tools/vise-manage.ps1',
        'tools/vise-manage.sh'
    )
    foreach ($kf in $knownVITrainerFiles) {
        [void]$filesToRemove.Add($kf)
    }

    # Also include bundle scripts/lib and scripts/examples filenames if bundle is present.
    foreach ($sub in @('scripts\lib', 'scripts\examples')) {
        $srcSub = Join-Path $BundleDir $sub
        if ([System.IO.Directory]::Exists($srcSub)) {
            foreach ($bf in @(Get-ChildItem -LiteralPath $srcSub -Filter '*.luau' -File -ErrorAction SilentlyContinue)) {
                $rel = ($sub -replace '\\', '/') + '/' + $bf.Name
                [void]$filesToRemove.Add($rel)
            }
        }
    }

    # Protected files that must NEVER be deleted by uninstall.
    $protectedSet = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
    [void]$protectedSet.Add('SDL3.dll')
    [void]$protectedSet.Add('vise.ini.bak')
    foreach ($pf in $PRESERVED_PLUGIN_FILES) {
        [void]$protectedSet.Add(($pf -replace '\\', '/'))
    }

    # Filter to files that actually exist in TargetDir AND never delete .exe, SDL3.dll, or traversal paths.
    $existingTargets = [System.Collections.Generic.List[string]]::new()
    $keptEdited = [System.Collections.Generic.List[string]]::new()
    $keepProxy = $false
    foreach ($rel in @($filesToRemove | Sort-Object)) {
        $normRel = $rel -replace '\\', '/'
        if (-not (Test-ManagedPayload -Rel $normRel)) { continue }
        if ($protectedSet.Contains($normRel)) { continue }
        $liveRel = Resolve-DisabledRel -Dir $TargetDir -Rel $normRel
        $full = Join-Path $TargetDir ($liveRel -replace '/', '\')
        if (-not [System.IO.File]::Exists($full) -or $existingTargets.Contains($liveRel)) { continue }
        $recorded = $record.Hashes[$normRel]
        if (($normRel -ieq 'vise.ini' -or $normRel -like 'mods/*') -and
            (-not $recorded -or (Get-FileSha256Lower -LiteralPath $full) -cne $recorded)) {
            $keptEdited.Add($liveRel)
            continue
        }
        if ($normRel -match '^(scripts|plugins|tools|profiles)/' -or $normRel -in @('vise_core.dll', 'vise-bundle.json')) {
            # Remove only recorded or byte-identical bundled files. A matching
            # basename alone does not establish that VITrainer installed a plugin.
            $shipped = @($recorded)
            if (-not $recorded -and $TargetDir -ine $BundleDir) {
                $leaf = Split-Path -Leaf $normRel
                $sources = @((Join-Path $BundleDir $normRel))
                if ($normRel -like 'scripts/*') { $sources += Join-Path $BundleDir "scripts\examples\$leaf" }
                $shipped = @($sources |
                    Where-Object { [System.IO.File]::Exists($_) } |
                    ForEach-Object { Get-FileSha256Lower -LiteralPath $_ })
            }
            if ($shipped -notcontains (Get-FileSha256Lower -LiteralPath $full)) {
                $keptEdited.Add($liveRel)
                continue
            }
        }
        if ($normRel -ieq 'xinput1_4.dll') {
            $current = Get-FileSha256Lower -LiteralPath $full
            $bundled = Join-Path $BundleDir 'xinput1_4.dll'
            if ($current -cne $recorded -and
                -not ($TargetDir -ine $BundleDir -and [System.IO.File]::Exists($bundled) -and $current -ceq (Get-FileSha256Lower -LiteralPath $bundled))) {
                $keepProxy = $true
                continue
            }
        }
        $existingTargets.Add($liveRel)
    }
    $hasManifest = $record.HasCli -or [System.IO.File]::Exists($manifestPath)
    $xinputBak = Join-Path $TargetDir 'xinput1_4.dll.pre-vitrainer.bak'
    $hasBackup = [System.IO.File]::Exists($xinputBak)

    if ($existingTargets.Count -eq 0 -and -not $hasManifest -and -not $hasBackup) {
        Write-Host ''
        Write-Warn "No VITrainer files were found in: $TargetDir"
        return 4
    }

    Write-Host ''
    Write-Host "  Target folder: $TargetDir" -ForegroundColor White
    Write-Host "  VITrainer files to remove ($($existingTargets.Count)):" -ForegroundColor Yellow
    foreach ($rel in $existingTargets) {
        Write-Host "    - $rel" -ForegroundColor DarkGray
    }
    if ($keptEdited.Count -gt 0) {
        Write-Host "  Local files to keep: $($keptEdited -join ', ')" -ForegroundColor Cyan
    }
    if ($keepProxy) {
        Write-Warn 'xinput1_4.dll is not the one VITrainer installed, so it will be kept.'
    } elseif ($hasBackup) {
        Write-Host '  Backup to restore: xinput1_4.dll.pre-vitrainer.bak -> xinput1_4.dll' -ForegroundColor Cyan
    }
    Write-Host ''
    Write-Host '  Your runner .exe, SDL3.dll, game saves, and custom mods/scripts/plugins will NOT be touched.' -ForegroundColor Green

    if ($Interactive) {
        $confirm = Read-PromptLine '  Proceed with uninstalling VITrainer? [y/N]: '
        if ($null -eq $confirm -or $confirm.Trim() -notmatch '^[Yy]') {
            Write-Info 'Uninstall cancelled.'
            return 0
        }
    }

    $removedCount = 0
    try {
        foreach ($rel in $existingTargets) {
            $full = Join-Path $TargetDir ($rel -replace '/', '\')
            if ([System.IO.File]::Exists($full)) {
                [System.IO.File]::Delete($full)
                $removedCount++
            }
        }
        if ($hasManifest -and [System.IO.File]::Exists($manifestPath)) {
            [System.IO.File]::Delete($manifestPath)
        }

        if ($record.HasCli) {
            [System.IO.File]::Delete((Join-Path $TargetDir $CLI_MANIFEST_NAME))
        }

        # Restore the pre-existing non-VITrainer xinput1_4.dll, unless another one has since taken its place.
        $targetXinput = Join-Path $TargetDir 'xinput1_4.dll'
        if (-not $keepProxy -and [System.IO.File]::Exists($xinputBak)) {
            if ([System.IO.File]::Exists($targetXinput)) {
                [System.IO.File]::Delete($targetXinput)
            }
            [System.IO.File]::Move($xinputBak, $targetXinput)
            Write-Ok 'Restored pre-existing xinput1_4.dll from xinput1_4.dll.pre-vitrainer.bak'
        }

        # Remove VITrainer directories ONLY if completely empty (never touch user files!).
        $dirsToPrune = @(
            'mods\stream',
            'mods',
            'scripts\lib',
            'scripts\examples',
            'scripts',
            'plugins',
            'profiles',
            'tools'
        )
        $keptNonEmpty = [System.Collections.Generic.List[string]]::new()
        foreach ($d in $dirsToPrune) {
            $fullDir = Join-Path $TargetDir $d
            if ([System.IO.Directory]::Exists($fullDir)) {
                $children = @(Get-ChildItem -LiteralPath $fullDir -Force -ErrorAction SilentlyContinue)
                if ($children.Count -eq 0) {
                    [System.IO.Directory]::Delete($fullDir, $false)
                } else {
                    $keptNonEmpty.Add($d)
                }
            }
        }

        Write-Host ''
        Write-Host '  ====================================================================' -ForegroundColor Green
        Write-Host "   VITrainer UNINSTALLED CLEANLY! ($removedCount file(s) removed)" -ForegroundColor Green
        Write-Host '  ====================================================================' -ForegroundColor Green
        if ($keptNonEmpty.Count -gt 0) {
            Write-Info "Kept non-empty folder(s) containing your custom files: $($keptNonEmpty -join ', ')"
        }
        Write-Host '  Runner executable, SDL3.dll, custom mods/scripts, and saves were left untouched.' -ForegroundColor Gray
        return 0
    } catch {
        Write-Host ''
        Write-Err "Uninstall encountered an error: $($_.Exception.Message)"
        Write-Host '      Make sure your runner is closed and try again.' -ForegroundColor Yellow
        return 1
    }
}

# GitHub stable-release updates. The installed runtime never makes this request.
$ReleaseRepository = 'MERCYisHERE/VITrainer'

function Get-PackageVersion {
    param([string]$Directory)
    try {
        $manifest = Get-Content -LiteralPath (Join-Path $Directory 'vise-bundle.json') -Raw | ConvertFrom-Json
        if ($manifest.trainer_version -match '^\d+\.\d+\.\d+$') {
            if (!$manifest.PSObject.Properties['trainer_release_series'] -and ([version]$manifest.trainer_version).Major -ge 2) { return [version]'0.0.0' }
            return [version]$manifest.trainer_version
        }
    } catch {}
    return [version]'0.0.0'
}

function Get-LatestTrainerRelease {
    $uri = "https://api.github.com/repos/$ReleaseRepository/releases/latest"
    $release = Invoke-RestMethod -Uri $uri -Headers @{'User-Agent'='VITrainer-Installer'; 'Accept'='application/vnd.github+json'} -TimeoutSec 12 -ErrorAction Stop
    if ($release.draft -or $release.prerelease -or $release.tag_name -notmatch '^v(\d+\.\d+\.\d+)$') {
        throw 'GitHub did not return a stable VITrainer release.'
    }
    $version = [version]$Matches[1]
    if ($version -eq [version]'2.4.45') { return $null }
    $name = "VITrainer-v$version-Windows-x64.zip"
    $assets = @($release.assets)
    $archive = @($assets | Where-Object { $_.name -ceq $name })
    $checksum = @($assets | Where-Object { $_.name -ceq "$name.sha256" })
    if ($archive.Count -ne 1 -or $checksum.Count -ne 1) { throw "Release v$version is missing its ZIP or checksum." }
    $base = "https://github.com/$ReleaseRepository/releases/download/$($release.tag_name)/"
    foreach ($asset in @($archive[0], $checksum[0])) {
        if ($asset.browser_download_url -cne ($base + $asset.name) -or [long]$asset.size -le 0) { throw 'Invalid GitHub release asset.' }
    }
    if ([long]$archive[0].size -gt 4GB -or [long]$checksum[0].size -gt 4096) { throw 'Release file size exceeds the installer limit.' }
    return [pscustomobject]@{Version=$version; Name=$name; Archive=$archive[0]; Checksum=$checksum[0]}
}

function Expand-VerifiedTrainerZip {
    param([string]$Archive, [string]$Destination)
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $root = [IO.Path]::GetFullPath($Destination).TrimEnd('\') + '\'
    $seen = New-Object 'System.Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
    $zip = [IO.Compression.ZipFile]::OpenRead($Archive)
    try {
        if ($zip.Entries.Count -gt 30000) { throw 'Release contains too many files.' }
        [long]$total = 0
        foreach ($entry in $zip.Entries) {
            $relative = $entry.FullName.Replace('\','/')
            if ([string]::IsNullOrWhiteSpace($relative) -or $relative.StartsWith('/') -or $relative.Contains(':') -or ($relative -split '/') -contains '..') {
                throw "Unsafe release entry: $relative"
            }
            $path = [IO.Path]::GetFullPath((Join-Path $Destination $relative)).TrimEnd('\')
            if (-not $path.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) -or -not $seen.Add($path)) { throw "Unsafe or duplicate release entry: $relative" }
            if ((($entry.ExternalAttributes -shr 16) -band 0xF000) -eq 0xA000) { throw 'Release contains a symbolic link.' }
            $total += $entry.Length
            if ($total -gt 8GB) { throw 'Release expands beyond the installer limit.' }
        }
    } finally { $zip.Dispose() }
    [IO.Compression.ZipFile]::ExtractToDirectory($Archive, $Destination)
}

function Read-LaunchSettings([string]$Directory) {
    $result = @{ Enabled = $false; Target = '' }
    try {
        $record = [IO.File]::ReadAllText((Join-Path $Directory $MANIFEST_NAME)) | ConvertFrom-Json
        if ($record.PSObject.Properties['auto_update']) { $result.Enabled = $record.auto_update -eq $true }
        if ($record.PSObject.Properties['launch_target']) { $result.Target = [string]$record.launch_target }
    } catch {}
    return $result
}

function Get-AutoUpdateOptIn([string]$Directory) {
    if ($env:VITRAINER_AUTO_UPDATE -in @('0','1')) { return $env:VITRAINER_AUTO_UPDATE -eq '1' }
    return (Read-LaunchSettings $Directory).Enabled
}

function Resolve-LaunchTarget([string]$Directory,[string[]]$RunnerExes,[string]$RequestedPath='') {
    $target = $RequestedPath
    if (!$target) { $target = $env:VITRAINER_LAUNCH_TARGET }
    if (!$target) { $target = (Read-LaunchSettings $Directory).Target }
    $lookupDirectory = [IO.Path]::GetFullPath($Directory).TrimEnd('\')
    if ($target) {
        $target = $target.Trim().Trim('"')
        $path = if ([IO.Path]::IsPathRooted($target)) { $target } else { Join-Path $Directory $target }
        if ([IO.File]::Exists($path) -and [IO.Path]::GetExtension($path) -in @('.exe','.cmd','.bat','.lnk')) { return $target }
        if ([IO.Directory]::Exists($path)) {
            $lookupDirectory = [IO.Path]::GetFullPath($path).TrimEnd('\')
            $RunnerExes = @(Get-RunnerExesInDir $lookupDirectory)
        } elseif ($RequestedPath) {
            return ''
        }
    }
    $candidates = @(
        Get-ChildItem -LiteralPath $lookupDirectory -File -Filter '*-launcher.exe' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -ExpandProperty Name
        'series-x.cmd'
        'series-s.cmd'
        $RunnerExes
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and [IO.File]::Exists((Join-Path $lookupDirectory $candidate))) {
            if ($lookupDirectory -ieq [IO.Path]::GetFullPath($Directory).TrimEnd('\')) { return $candidate }
            return (Join-Path $lookupDirectory $candidate)
        }
    }
    return ''
}

function Select-AutoUpdate([string]$Directory) {
    $previous = (Read-LaunchSettings $Directory).Enabled
    while ($true) {
        $default = if ($previous) {'Y'} else {'N'}
        $answer = Read-PromptLine "  Check GitHub for updates before launching with VITrainer? [Y/N, default $default]: "
        if ($null -eq $answer -or !$answer.Trim()) { return $previous }
        if ($answer.Trim() -match '^(y|yes)$') { return $true }
        if ($answer.Trim() -match '^(n|no)$') { return $false }
        Write-Warn 'Enter Y or N.'
    }
}

function Invoke-GameLaunch([string]$TargetDir) {
    $settings = Read-LaunchSettings $TargetDir
    $runners = @(Get-RunnerExesInDir $TargetDir)
    $target = Resolve-LaunchTarget $TargetDir $runners
    if (!$target) { Write-Err 'No valid runner or launcher found. Rerun Install-VITrainer.cmd.'; return 1 }
    $path = if ([IO.Path]::IsPathRooted($target)) { $target } else { Join-Path $TargetDir $target }
    if ($settings.Enabled) {
        try {
            $latest = Get-LatestTrainerRelease
            $installed = Get-PackageVersion $TargetDir
            if ($null -ne $latest -and $latest.Version -gt $installed) {
                $choice = Read-PromptLine "  VITrainer v$($latest.Version) is available. Install before starting the game? [Y/N]: "
                if ($choice -and $choice.Trim() -match '^(y|yes)$') {
                    $result = Invoke-InstallWithLatest -TargetDir $TargetDir -RunnerExes $runners -Interactive $false -LaunchOnly $true -Latest $latest
                    if ($result -ne 0) { Write-Warn 'Update could not be installed. Starting the existing game installation.' }
                }
            } else {
                Write-Ok "VITrainer v$installed is up to date."
            }
        } catch { Write-Warn "Update check unavailable: $($_.Exception.Message)" }
    }
    Start-Process -FilePath $path -WorkingDirectory (Split-Path -Parent $path)
    return 0
}

function Invoke-InstallWithLatest {
    param([string]$TargetDir, [string[]]$RunnerExes = @(), [bool]$Interactive = $true, [bool]$LaunchOnly = $false, $Latest = $null)
    $localVersion = Get-PackageVersion $BundleDir
    $installedVersion = Get-PackageVersion $TargetDir
    if ($env:VITRAINER_SKIP_UPDATE -ne '1' -and ($LaunchOnly -or (Get-AutoUpdateOptIn $TargetDir))) {
        $tempDir = $null
        $previousSkip = $env:VITRAINER_SKIP_UPDATE
        $previousInteractive = $env:VITRAINER_UPDATE_INTERACTIVE
        $delegated = $false
        try {
            Write-Info "Checking GitHub for a VITrainer update (bundle v$localVersion)..."
            if ($null -eq $Latest) { $Latest = Get-LatestTrainerRelease }
            if ($null -ne $latest -and ($latest.Version -gt $localVersion -or (!$LaunchOnly -and -not (Test-BundleReady)))) {
                if ($latest.Version -lt $installedVersion) { throw "Latest stable release is older than installed v$installedVersion." }
                Write-Info "Downloading VITrainer v$($latest.Version)..."
                $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
                $tempDir = Join-Path $tempRoot ('VITrainer-update-' + [guid]::NewGuid().ToString('N'))
                [void][IO.Directory]::CreateDirectory($tempDir)
                $archive = Join-Path $tempDir $latest.Name
                $checksumFile = "$archive.sha256"
                Invoke-WebRequest -Uri $latest.Checksum.browser_download_url -UseBasicParsing -OutFile $checksumFile -TimeoutSec 30 -ErrorAction Stop
                $checksumText = [IO.File]::ReadAllText($checksumFile).Trim()
                if ($checksumText -notmatch ('^(?i)([0-9a-f]{64})\s+\*?' + [regex]::Escape($latest.Name) + '$')) { throw 'Invalid release checksum format.' }
                $expectedHash = $Matches[1].ToLowerInvariant()
                Invoke-WebRequest -Uri $latest.Archive.browser_download_url -UseBasicParsing -OutFile $archive -TimeoutSec 600 -ErrorAction Stop
                if ((Get-Item -LiteralPath $archive).Length -ne [long]$latest.Archive.size) { throw 'Release archive size mismatch.' }
                if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expectedHash) { throw 'Release archive checksum mismatch.' }
                $digest = $latest.Archive.PSObject.Properties['digest']
                if ($null -ne $digest -and -not [string]::IsNullOrWhiteSpace([string]$digest.Value) -and [string]$digest.Value -ine "sha256:$expectedHash") { throw 'Release checksum disagrees with GitHub asset digest.' }
                $extracted = Join-Path $tempDir 'release'
                Expand-VerifiedTrainerZip -Archive $archive -Destination $extracted
                $child = Join-Path $extracted 'Install-VITrainer.cmd'
                if ((Get-PackageVersion $extracted) -ne $latest.Version -or -not (Test-Path -LiteralPath $child -PathType Leaf) -or -not (Test-Path -LiteralPath (Join-Path $extracted 'SHA256SUMS.txt') -PathType Leaf)) { throw 'Downloaded release has missing or mismatched installer metadata.' }
                Write-Ok "Verified VITrainer v$($latest.Version). Installing into $TargetDir"
                if (-not (Wait-ForRunnerClosed -TargetDir $TargetDir -Interactive $Interactive)) { return 3 }
                $env:VITRAINER_UPDATE_INTERACTIVE = if ($Interactive) {'1'} else {'0'}
                $env:VITRAINER_SKIP_UPDATE = '1'
                $delegated = $true
                & $child /install $TargetDir | Out-Host
                return $LASTEXITCODE
            }
            Write-Ok "Local bundle is current (v$localVersion)."
        } catch {
            if ($LaunchOnly) { Write-Warn "Launch update failed: $($_.Exception.Message)"; return 1 }
            if ($delegated) { Write-Err "Updated installer could not finish: $($_.Exception.Message)"; return 1 }
            Write-Warn "Update check unavailable: $($_.Exception.Message)"
            Write-Info 'Continuing with the extracted local bundle.'
        } finally {
            $env:VITRAINER_SKIP_UPDATE = $previousSkip
            $env:VITRAINER_UPDATE_INTERACTIVE = $previousInteractive
            if ($null -ne $tempDir -and (Test-Path -LiteralPath $tempDir)) {
                $resolved = [IO.Path]::GetFullPath($tempDir)
                $parent = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\') + '\'
                if ($resolved.StartsWith($parent, [StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $resolved) -match '^VITrainer-update-[0-9a-f]{32}$') {
                    Remove-Item -LiteralPath $resolved -Recurse -Force -ErrorAction SilentlyContinue
                }
            }
        }
    }
    if ($LaunchOnly) { return 0 }
    if ($installedVersion -gt $localVersion) { Write-Err "Installed v$installedVersion is newer than local v$localVersion. Download the current release to avoid downgrading."; return 1 }
    return (Invoke-InstallCore -TargetDir $TargetDir -RunnerExes $RunnerExes -Interactive $Interactive)
}

# ---------------------------------------------------------------------------
# Interactive Menu Wrappers
# ---------------------------------------------------------------------------
function Invoke-InstallVITrainerInteractive {
    param([string]$PreselectedPath = '')
    Show-Banner
    Write-Host '  --- Install / Update VITrainer ---' -ForegroundColor White
    Write-Host ''

    $selection = if (-not [string]::IsNullOrWhiteSpace($PreselectedPath)) {
        Resolve-ExplicitTargetPath -RawPath $PreselectedPath -Mode 'install'
    } else {
        Resolve-TargetRunnerFolder -Mode 'install'
    }
    if ($null -eq $selection) {
        Write-Info 'Install cancelled.'
        Wait-ForEnter
        return
    }

    $previousOpt = $env:VITRAINER_AUTO_UPDATE
    $previousTarget = $env:VITRAINER_LAUNCH_TARGET
    try {
        $autoUpdate = Select-AutoUpdate $selection.DirPath
        $env:VITRAINER_AUTO_UPDATE = if ($autoUpdate) {'1'} else {'0'}
        if ($autoUpdate) {
            $defaultTarget = Resolve-LaunchTarget $selection.DirPath $selection.RunnerExes
            while ($true) {
                $target = Read-PromptLine "  Game runner folder or launcher [Enter for $defaultTarget]: "
                if (!$target) { $target = $defaultTarget }
                if ($target) {
                    $resolvedTarget = Resolve-LaunchTarget $selection.DirPath $selection.RunnerExes $target
                    if ($resolvedTarget) {
                        $env:VITRAINER_LAUNCH_TARGET = $resolvedTarget
                        Write-Ok "Launcher detected: $resolvedTarget"
                        break
                    }
                }
                Write-Warn 'Enter a runner folder containing a supported game launcher, or the launcher file.'
            }
        }
        $null = Invoke-InstallWithLatest -TargetDir $selection.DirPath -RunnerExes $selection.RunnerExes -Interactive $true
    } finally {
        $env:VITRAINER_AUTO_UPDATE = $previousOpt
        $env:VITRAINER_LAUNCH_TARGET = $previousTarget
    }
    Wait-ForEnter
}

function Invoke-UninstallOptionalMods {
    param([string]$TargetDir,[bool]$Interactive=$true)
    if (-not (Wait-ForRunnerClosed -TargetDir $TargetDir -Interactive $Interactive)) { return 3 }
    $record = Read-InstallRecord -Dir $TargetDir
    if (!$record.Found) { Write-Warn 'No VITrainer install manifest was found. Independent mods are left in place.'; return 4 }
    $mask = Select-OptionalModMask $TargetDir $Interactive $true
    if ($mask -lt 0) {Write-Info 'Uninstall cancelled.';return 0}
    $manifestPath = Join-Path $TargetDir $MANIFEST_NAME
    $journal = [System.Collections.Stack]::new()
    $committed = $false
    try {
        $sameFolder = ($TargetDir -ieq $BundleDir)
        # Preserve selected modules and user settings. Remove only unchanged VITrainer-owned optional files.
        Remove-DeselectedOptionalFiles $TargetDir $record $mask $journal $sameFolder
        Write-OptionalSelection $TargetDir $mask $journal
        $hashes = [ordered]@{}
        foreach ($key in $record.Hashes.Keys) {
            if (Test-OptionalPayloadSelected $key $mask) { $hashes[$key] = $record.Hashes[$key] }
        }
        $hashes[$OPTIONAL_SELECTION_REL] = Get-FileSha256Lower -LiteralPath (Join-Path $TargetDir $OPTIONAL_SELECTION_REL)
        $remaining = @($record.Files | Where-Object { Test-OptionalPayloadSelected $_ $mask }) + @($OPTIONAL_SELECTION_REL)
        $manifest = [ordered]@{}
        if (Test-Path -LiteralPath $manifestPath -PathType Leaf) {
            $existing = [IO.File]::ReadAllText($manifestPath) | ConvertFrom-Json
            foreach ($prop in $existing.PSObject.Properties) { $manifest[$prop.Name] = $prop.Value }
        }
        $manifest['schema'] = 'vitrainer.installer_manifest.v1'
        $manifest['optional_mod_mask'] = $mask
        $manifest['installed_files'] = @($remaining | Select-Object -Unique | Sort-Object)
        $manifest['file_hashes'] = $hashes
        Write-InstallFile -Destination $manifestPath -Text (($manifest | ConvertTo-Json -Depth 5)+"`n") -Journal $journal
        $committed = $true
        Write-Ok 'Selected extra mods removed. VITrainer, its script extender and saved settings remain installed.'
        Show-OptionalModList $mask
        return 0
    } catch {
        Write-Err "Optional mod uninstall failed: $($_.Exception.Message)"
        return 1
    } finally {
        Complete-InstallJournal -Journal $journal -Committed $committed
    }
}

function Invoke-UninstallVITrainerInteractive {
    Show-Banner
    Write-Host '  --- Uninstall VITrainer or Extra Mods ---' -ForegroundColor White
    Write-Host '    [1] Uninstall VITrainer completely' -ForegroundColor Yellow
    Write-Host '    [2] Uninstall extra mods only (keep VITrainer)' -ForegroundColor Cyan
    Write-Host '    [0] Return to main menu' -ForegroundColor Gray
    $choice = Read-PromptLine '  Choose [1-2, 0 to return]: '
    if ($null -eq $choice -or $choice.Trim() -notin @('1','2')) {return}
    $selection = Resolve-TargetRunnerFolder -Mode 'uninstall'
    if ($null -eq $selection) {
        Write-Info 'Uninstall cancelled.'
        Wait-ForEnter
        return
    }

    if ($choice.Trim() -eq '2') { $null = Invoke-UninstallOptionalMods -TargetDir $selection.DirPath -Interactive $true }
    else { $null = Invoke-UninstallCore -TargetDir $selection.DirPath -Interactive $true }
    Wait-ForEnter
}

function Show-CliUsage {
    Write-Host 'VITrainer 1-Click Installer CLI Usage:' -ForegroundColor Cyan
    Write-Host '  Install-VITrainer.cmd                           Launch interactive installer menu'
    Write-Host '  Install-VITrainer.cmd /install   "<runner_dir>" Non-interactive install / upgrade'
    Write-Host '  Install-VITrainer.cmd /uninstall "<runner_dir>" Non-interactive clean uninstall'
    Write-Host '  Install-VITrainer.cmd /uninstall-mods "<runner_dir>" Remove optional mods only (use VITRAINER_OPTIONAL_MODS to select)'
    Write-Host '  Install-VITrainer.cmd /help                     Show this help text'
    Write-Host ''
    Write-Host 'Exit codes: 0=OK, 1=Error/Bad args, 2=Missing bundle DLLs, 3=Runner running/locked, 4=Nothing to uninstall'
}

# ---------------------------------------------------------------------------
# Entry Point: CLI Mode vs Interactive Menu
# ---------------------------------------------------------------------------
$arg1 = if ($null -ne $env:VITRAINER_ARG1) { $env:VITRAINER_ARG1.Trim() } else { '' }
$arg2 = if ($null -ne $env:VITRAINER_ARG2) { $env:VITRAINER_ARG2.Trim() } else { '' }

if (-not [string]::IsNullOrWhiteSpace($arg1)) {
    switch -Regex ($arg1.ToLowerInvariant()) {
        '^(/|\-\-?)install$' {
            if ([string]::IsNullOrWhiteSpace($arg2)) {
                Write-Err 'Missing target folder for /install.'
                Show-CliUsage
                exit 1
            }
            $sel = Resolve-ExplicitTargetPath -RawPath $arg2 -Mode 'install'
            if ($null -eq $sel) {
                exit 1
            }
            $code = Invoke-InstallWithLatest -TargetDir $sel.DirPath -RunnerExes $sel.RunnerExes -Interactive $false
            exit $code
        }
        '^(/|\-\-?)launch$' {
            if ([string]::IsNullOrWhiteSpace($arg2)) { Write-Err 'Missing target folder for /launch.'; exit 1 }
            exit (Invoke-GameLaunch ([IO.Path]::GetFullPath($arg2)))
        }
        '^(/|\-\-?)uninstall-mods$' {
            if ([string]::IsNullOrWhiteSpace($arg2)) { Write-Err 'Missing target folder for /uninstall-mods.'; exit 1 }
            $sel = Resolve-ExplicitTargetPath -RawPath $arg2 -Mode 'uninstall'
            if ($null -eq $sel) {exit 1}
            $code = Invoke-UninstallOptionalMods -TargetDir $sel.DirPath -Interactive $false
            exit $code
        }
        '^(/|\-\-?)uninstall$' {
            if ([string]::IsNullOrWhiteSpace($arg2)) {
                Write-Err 'Missing target folder for /uninstall.'
                Show-CliUsage
                exit 1
            }
            $sel = Resolve-ExplicitTargetPath -RawPath $arg2 -Mode 'uninstall'
            if ($null -eq $sel) {
                exit 1
            }
            $code = Invoke-UninstallCore -TargetDir $sel.DirPath -Interactive $false
            exit $code
        }
        '^(/(\?|help)|\-\-?help|\-h)$' {
            Show-CliUsage
            exit 0
        }
        default {
            # Dragging a runner folder or .exe directly onto Install-VITrainer.cmd in Windows Explorer.
            if ($arg1.StartsWith('/') -or $arg1.StartsWith('-')) {
                Write-Err "Unknown argument: $arg1"
                Show-CliUsage
                exit 1
            }
            Invoke-InstallVITrainerInteractive -PreselectedPath $arg1
            exit 0
        }
    }
}

# Interactive Main Menu Loop
while ($true) {
    Show-Banner

    if (-not (Test-BundleReady)) {
        Write-Warn 'Bundle DLLs (xinput1_4.dll / vise_core.dll) not found next to Install-VITrainer.cmd.'
        Write-Host '      Install / Update will try to download the latest verified release. Extract the ZIP for offline installs.' -ForegroundColor Yellow
        Write-Host ''
    }

    Write-Host '  What would you like to do?' -ForegroundColor White
    Write-Host ''
    Write-Host '    [1] Install / Update VITrainer        (1-Click setup into your runner folder)' -ForegroundColor Green
    Write-Host '    [2] Uninstall VITrainer or Extra Mods (Clean removal; keeps runner & saves)' -ForegroundColor Yellow
    Write-Host '    [0] Exit' -ForegroundColor DarkGray
    Write-Host ''

    $choice = Read-PromptLine '  Select an option [1-2, 0 to exit]: '
    if ($null -eq $choice) {
        break
    }

    switch ($choice.Trim()) {
        '1' { Invoke-InstallVITrainerInteractive }
        '2' { Invoke-UninstallVITrainerInteractive }
        '0' { break }
        'q' { break }
        'Q' { break }
        default {
            Write-Warn "Unknown option '$choice'. Please enter 1, 2, or 0."
            Start-Sleep -Milliseconds 900
        }
    }

    if ($choice.Trim() -in @('0', 'q', 'Q')) {
        break
    }
}
exit 0
