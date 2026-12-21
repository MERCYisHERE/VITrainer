param(
    [Parameter(Mandatory = $true)][string]$Archive,
    [Parameter(Mandatory = $true)][string]$ExtractionParent
)

$ErrorActionPreference = 'Stop'

function Read-Until {
    param([System.IO.StreamReader]$Output, [string]$Marker)

    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt 8000) {
        $line = $Output.ReadLineAsync()
        $remaining = 8000 - [int]$clock.ElapsedMilliseconds
        if ($remaining -le 0 -or -not $line.Wait($remaining) -or $null -eq $line.Result) {
            break
        }

        Write-Output $line.Result
        if ($line.Result.Contains($Marker)) {
            return
        }
    }
    throw "The starter did not report: $Marker"
}

$archiveFile = Get-Item -LiteralPath $Archive
$parent = Get-Item -LiteralPath $ExtractionParent
$nonce = [Guid]::NewGuid().ToString('N').Substring(0, 8)
$extraction = Join-Path $parent.FullName "Extracted VISE starter $nonce"
if (Test-Path -LiteralPath $extraction) {
    throw 'Expected a fresh starter workspace'
}
Expand-Archive -LiteralPath $archiveFile.FullName -DestinationPath $extraction
$package = Join-Path $extraction $archiveFile.BaseName
$work = Join-Path $extraction 'Editable Luau scripts'
[void][System.IO.Directory]::CreateDirectory($work)
$starter = Join-Path $work 'reminder.luau'
Copy-Item -LiteralPath (Join-Path $package 'examples/starter/reminder.luau') -Destination $starter
$source = [System.IO.File]::ReadAllText($starter)
$edited = $source.Replace('local label = "Desk check"', 'local label = "Stretch break"').
    Replace('local interval_ms = 1000', 'local interval_ms = 250')

$start = [System.Diagnostics.ProcessStartInfo]::new()
$start.FileName = Join-Path $package 'bin/vise-offline-demo.exe'
$start.WorkingDirectory = $extraction
if ($null -ne $start.ArgumentList) {
    $start.ArgumentList.Add('--watch')
    $start.ArgumentList.Add('Editable Luau scripts')
} else {
    $start.Arguments = '--watch "Editable Luau scripts"'
}
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$process = [System.Diagnostics.Process]::Start($start)
try {
    $process.StandardInput.AutoFlush = $true
    Read-Until $process.StandardOutput 'Reminder ready: Desk check every 1000 ms of host time'
    for ($step = 0; $step -lt 4; $step++) {
        $process.StandardInput.WriteLine()
    }
    Read-Until $process.StandardOutput 'Desk check: reminder 2'

    [System.IO.File]::WriteAllText($starter, $edited, [System.Text.UTF8Encoding]::new($false))
    $process.StandardInput.WriteLine()
    Read-Until $process.StandardOutput 'Reminder ready: Stretch break every 250 ms of host time'
    $process.StandardInput.WriteLine()
    Read-Until $process.StandardOutput 'Stretch break: reminder 2'

    $broken = $edited + "`nlocal broken =`n"
    [System.IO.File]::WriteAllText($starter, $broken, [System.Text.UTF8Encoding]::new($false))
    $process.StandardInput.WriteLine()
    Read-Until $process.StandardOutput 'Luau reload rejected'
    Read-Until $process.StandardOutput 'Stretch break: reminder 4'

    [System.IO.File]::WriteAllText($starter, $edited)
    $process.StandardInput.WriteLine()
    Read-Until $process.StandardOutput 'Stretch break: reminder 6'

    $process.StandardInput.WriteLine('quit')
    Read-Until $process.StandardOutput 'Watch stopped.'
    if (-not $process.WaitForExit(5000) -or $process.ExitCode -ne 0) {
        throw 'The starter host did not stop cleanly'
    }
    if ([System.IO.File]::ReadAllText($starter) -cne $edited) {
        throw 'Watch mode changed the edited user script'
    }
} finally {
    if (-not $process.HasExited) {
        $process.Kill()
        $process.WaitForExit()
    }
    $process.Dispose()
}
Write-Output "Verified starter reminders, file edits, and last-good reload: $extraction"
