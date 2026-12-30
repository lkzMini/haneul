<#
.SYNOPSIS
Shows what differs from a snapshot, and with -Apply puts back what belongs to Smooth and Haneul.

.DESCRIPTION
A dry run unless -Apply is given. Works on its own: neither Smooth nor Haneul has to be there.

With -Apply it first saves the present state as a new snapshot (<name>-before-restore-<time>). If that fails, nothing is
changed. Then it
  - gives changed and missing items their exact old value,
  - removes only items that were absent in the snapshot (files and folders go to the recycle bin),
and then reads everything again and reports whatever still differs.

Only the items of Smooth and Haneul are put back, and the taskbar they hide. Settings of Windows you may have changed
yourself (theme, wallpaper, accent colour, night light, power plan and mode, the record Explorer keeps of the taskbar, and
the main switches for privacy) are shown, but only put back with -IncludeWindowsSettings.

Exit code: 0 = same as the snapshot, or all that was to be put back is; 3 = there are differences; 1 = it could not be done.

.EXAMPLE
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\restore.ps1
.EXAMPLE
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\restore.ps1 -Snapshot snapshots\20260101-120000 -Apply
#>
[CmdletBinding()]
param(
    # The folder of the snapshot. The newest one that was taken by hand unless given.
    [string]$Snapshot,
    [switch]$Apply,
    # Also put back settings of Windows. This undoes your own changes to them since the snapshot.
    [switch]$IncludeWindowsSettings
)
trap { [Console]::Error.WriteLine("restore: $_"); exit 1 }
. (Join-Path $PSScriptRoot 'lib\state.ps1')

if (-not $Snapshot) {
    $root = Join-Path (Split-Path -Parent $PSScriptRoot) 'snapshots'
    $all = @(if (Test-Path -LiteralPath $root) { Get-ChildItem -LiteralPath $root -Directory | Where-Object { $_.Name -notmatch '-before-restore-|\.partial$' } | Sort-Object CreationTimeUtc })
    if (-not $all.Count) { throw "There is no snapshot in $root" }
    $Snapshot = $all[-1].FullName
}
$snap = Read-Snapshot (Resolve-Path -LiteralPath $Snapshot).ProviderPath
if ($snap.set -notlike 'scratch*') { Assert-NotRunning }
"Snapshot: $($snap.path)"
"Taken:    $($snap.taken) (UTC)"

$now = Get-State $snap.scopes
$differences = @(Compare-State $snap.state $now)
if (-not $differences.Count) {
    'Differences: 0. Everything is as it was in the snapshot.'
    exit 0
}
$ours = @($differences | Where-Object { Test-OfApp $_ $snap.scopes })
$others = @($differences | Where-Object { -not (Test-OfApp $_ $snap.scopes) })
"Differences: $($differences.Count)"
if ($ours.Count) {
    ''
    "Smooth, Haneul and the taskbar: $($ours.Count)"
    $ours | ForEach-Object { Format-Difference $_ }
}
if ($others.Count) {
    ''
    "Settings of Windows, put back only with -IncludeWindowsSettings: $($others.Count)"
    $others | ForEach-Object { Format-Difference $_ }
}
''
if (-not $Apply) {
    'Dry run: nothing was changed. Add -Apply to put back what belongs to Smooth and Haneul.'
    exit 3
}
$chosen = @(if ($IncludeWindowsSettings) { $differences } else { $ours })
if (-not $chosen.Count) {
    'Nothing to put back for Smooth and Haneul. The settings of Windows above stay as they are.'
    exit 0
}

# Whatever goes wrong here ends the script, before anything is changed.
$before = Save-Snapshot (Split-Path -Parent $snap.path) "$(Split-Path -Leaf $snap.path)-before-restore-$([DateTime]::Now.ToString('yyyyMMdd-HHmmss'))" $snap.set $snap.scopes $now
[void](Read-Snapshot $before)
"The present state was saved first: $before"

function Set-Live([string]$Name, [string]$Value) {
    switch ($Name) {
        # Only ever shown again, never hidden.
        'taskbar.windows' { [Haneul.Live]::ShowTaskbars() }
        'taskbar.state' { [Haneul.Live]::SetTaskbarState([int]$Value) }
        'power.plan' { [Haneul.Live]::SetPowerPlan($Value) }
        'power.mode.mains' { [Haneul.Live]::SetPowerMode($true, $Value) }
        'power.mode.battery' { [Haneul.Live]::SetPowerMode($false, $Value) }
    }
}
function Remove-ToBin([string]$Path, [bool]$Folder) {
    Add-Type -AssemblyName Microsoft.VisualBasic
    if ($Folder) { [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory($Path, 'OnlyErrorDialogs', 'SendToRecycleBin') }
    else { [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile($Path, 'OnlyErrorDialogs', 'SendToRecycleBin') }
}
# Written beside it, down to the disk, and only then swapped in: whoever ends this at any moment leaves the old file or the
# new one, never a part. `$Attributes` is for a file that is not there; one that is keeps its own.
function Write-Whole([string]$Path, [byte[]]$Bytes, $Written, [int]$Attributes = 0) {
    $tmp = "$Path.haneul-restore.tmp"
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($Path))
    $there = [IO.File]::Exists($Path)
    $was = if ($there) { [IO.File]::GetAttributes($Path) } else { $null }
    # Windows does not let a read-only file be replaced. It is read-only again afterwards, also when this fails.
    $locked = $there -and ($was -band [IO.FileAttributes]::ReadOnly)
    try {
        $f = New-Object IO.FileStream($tmp, [IO.FileMode]::Create, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try { $f.Write($Bytes, 0, $Bytes.Length); $f.Flush($true) } finally { $f.Dispose() }
        if ($Written) { [IO.File]::SetLastWriteTimeUtc($tmp, $Written) }
        if ($locked) { [IO.File]::SetAttributes($Path, ($was -band -bnot [IO.FileAttributes]::ReadOnly)) }
        if ($there) { [IO.File]::Replace($tmp, $Path, [NullString]::Value) }
        else {
            if ($Attributes) { [IO.File]::SetAttributes($tmp, ([IO.File]::GetAttributes($tmp) -bor $Attributes)) }
            [IO.File]::Move($tmp, $Path)
        }
        if ($there -and $Written) { [IO.File]::SetLastWriteTimeUtc($Path, $Written) }
    } finally {
        if ([IO.File]::Exists($tmp)) { [IO.File]::SetAttributes($tmp, 'Normal'); [IO.File]::Delete($tmp) }
        if ($locked) { [IO.File]::SetAttributes($Path, $was) }
    }
}
function Restore-Json($Was) {
    $have = if ([IO.File]::Exists($Was.path)) { Read-JsonText $Was.path } else { @{ bom = $false; text = '' } }
    $text = Edit-JsonText $have.text $Was.member $Was.raw
    if (-not $Was.file -and [Haneul.Json]::Count($text) -eq 0) {
        if ([IO.File]::Exists($Was.path)) { Remove-ToBin $Was.path $false }
        return
    }
    Write-Whole $Was.path (ConvertTo-JsonBytes $text $have.bom)
}
function Repair-Difference($d) {
    switch ($d.What) {
        'live' { Set-Live $d.Id $d.Was }
        'folder' { if ($d.How -eq 'Missing') { [void][IO.Directory]::CreateDirectory($d.Id) } else { Remove-ToBin $d.Id $true } }
        'file' {
            if ($d.How -eq 'Added') { Remove-ToBin $d.Id $false }
            else {
                $written = New-Object DateTime([long]$d.Was.written, [DateTimeKind]::Utc)
                Write-Whole $d.Id ([IO.File]::ReadAllBytes((Join-Path $snap.path "files\$($d.Was.sha256)"))) $written $d.Was.attributes
            }
        }
        'json' { Restore-Json $d.Was }
        'key' {
            if ($d.How -eq 'Missing') { [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($d.Id).Close() }
            else { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($d.Id) }
        }
        'value' {
            if ($d.How -eq 'Added') { [Haneul.Reg]::DeleteValue($d.Now.path, $d.Now.name) }
            else { [Haneul.Reg]::Write($d.Was.path, $d.Was.name, $d.Was.type, [Convert]::FromBase64String($d.Was.data)) }
        }
        # Refuses by itself when there is a subkey; values are looked at once more.
        'emptied key' { if (@(Get-ValueNames $d.Id).Count -eq 0) { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKey($d.Id, $false) } }
    }
}

$failed = 0
$live = @($chosen | Where-Object { $_.What -eq 'live' })
$rest = @($chosen | Where-Object { $_.What -ne 'live' })
function Invoke-Repair($d) {
    try { Repair-Difference $d } catch { $script:failed++; "FAILED $($d.What) $($d.Id.Replace("`n", ' -> ')): $($_.Exception.Message)" }
}
foreach ($d in $live) { Invoke-Repair $d }
# Explorer writes down what it was told. What the snapshot says comes after that.
if ($live.Count) { Start-Sleep -Milliseconds 1500 }
foreach ($d in $rest) { Invoke-Repair $d }
$touched = @($chosen | Where-Object { $_.What -eq 'value' } | ForEach-Object { $_.Id })
if ($touched -match 'Themes\\|Windows\\DWM|Explorer\\Accent') { [Haneul.Live]::TellColours() }
if ($snap.set -notlike 'scratch*') { Start-Sleep -Milliseconds 1000 }

$left = @(Compare-State $snap.state (Get-State $snap.scopes))
$kept = @(if (-not $IncludeWindowsSettings) { $left | Where-Object { -not (Test-OfApp $_ $snap.scopes) } })
$left = @(if ($IncludeWindowsSettings) { $left } else { $left | Where-Object { Test-OfApp $_ $snap.scopes } })
''
"Put back: $($chosen.Count - $failed) of $($chosen.Count). Differences now: $($left.Count)"
$left | ForEach-Object { Format-Difference $_ }
if ($kept.Count) { "Settings of Windows left as they are: $($kept.Count)" }
if ($touched -match 'StuckRects3|Control Panel\\|Explorer\\Wallpapers|bluelightreduction') {
    'Windows reads the taskbar, wallpaper and night light values when you sign in: sign out and in again to see them.'
}
if ($left.Count) { exit 3 }
exit 0
