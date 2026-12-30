<#
.SYNOPSIS
Tests how snapshot.ps1 and restore.ps1 -Apply bring files, folders and a JSON member back.

.DESCRIPTION
Works in a new folder below %TEMP% only. What restore puts in the recycle bin there is taken out again afterwards, and
nothing else in the bin is touched. Exit code: 0 = all passed.
#>
[CmdletBinding()]
param()
trap { [Console]::Error.WriteLine("test-files: $_`n$($_.ScriptStackTrace)"); exit 1 }
. (Join-Path $PSScriptRoot 'lib\state.ps1')

$script:bad = 0
function Test([string]$What, [bool]$Ok) { if ($Ok) { "  ok      $What" } else { $script:bad++; "  FAILED  $What" } }
$powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
function Invoke-Script([string]$File, [string[]]$With) {
    $ErrorActionPreference = 'Continue'
    $script:out = @(& $powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot $File) @With 2>&1 | ForEach-Object { "$_" })
    $script:code = $LASTEXITCODE
}
function Put([string]$Name, [string]$Text) {
    $p = "$items\$Name"
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($p))
    [IO.File]::WriteAllBytes($p, [Text.Encoding]::UTF8.GetBytes($Text))
}
function Get-Text([string]$Name) { [IO.File]::ReadAllText("$items\$Name") }
# Without the code under test: every folder and file with its bytes and time.
function Get-Listing {
    (Get-ChildItem -LiteralPath $items -Recurse -Force | Sort-Object FullName | ForEach-Object {
        if ($_.PSIsContainer) { $_.FullName } else { "$($_.FullName)|$($_.LastWriteTimeUtc.Ticks)|$([Convert]::ToBase64String([IO.File]::ReadAllBytes($_.FullName)))" }
    }) -join "`n"
}
# Files in the bin that came from this test, told by the unique name of its folder.
function Get-Binned {
    $bin = (New-Object -ComObject Shell.Application).NameSpace(10)
    foreach ($i in @($bin.Items())) {
        $from = "$($i.ExtendedProperty('System.Recycle.DeletedFrom'))"
        if ($from -eq $temp -or $from.StartsWith("$temp\", [StringComparison]::OrdinalIgnoreCase)) { [pscustomobject]@{ From = "$from\$($i.Name)"; Path = $i.Path } }
    }
}

$temp = Join-Path ([IO.Path]::GetFullPath([IO.Path]::GetTempPath())) "haneul-test-$([Guid]::NewGuid().ToString('N'))"
$items = "$temp\items"
$snaps = "$temp\snaps"
[void][IO.Directory]::CreateDirectory($items)
try {
    'Setting up'
    Put 'data\same.txt' 'same'
    Put 'data\changed.txt' 'before'
    Put 'data\deleted.txt' 'was here'
    Put 'data\empty.txt' ''
    Put 'data\readonly.txt' 'read only before'
    Put ('data\' + [char]0xD55C + [char]0xAE00 + ' [1].txt') 'name with brackets'
    [IO.File]::WriteAllBytes("$items\data\binary.bin", [byte[]](0..255))
    Put 'data\sub\deep\leaf.txt' 'leaf'
    [void][IO.Directory]::CreateDirectory("$items\data\empty-folder")
    Put 'Smooth.lnk' 'shortcut'
    Put 'Custom.theme' 'theme'
    Put 'data\hidden.txt' 'hidden and read only'
    Put 'themes\TranscodedWallpaper' 'picture'
    Put 'themes\other.txt' 'not tracked'
    $line = '{ "type": "command", "command": "mine" }'
    Put 'json\changed.json' "{`r`n  `"model`": `"a`",`r`n  `"statusLine`": $line`r`n}`r`n"
    Put 'json\removed.json' "{ `"statusLine`": $line, `"n`": 1 }"
    Put 'json\added.json' "$([char]0xFEFF){`n  `"model`": `"a`"`n}`n"
    Put 'json\gone.json' "{ `"statusLine`": $line }"
    Get-ChildItem $items -Recurse -File | ForEach-Object { $_.LastWriteTimeUtc = [DateTime]'2024-02-03T04:05:06Z' }
    [IO.File]::SetAttributes("$items\data\readonly.txt", 'ReadOnly')
    [IO.File]::SetAttributes("$items\data\hidden.txt", 'ReadOnly, Hidden')
    $original = Get-Listing

    Invoke-Script 'snapshot.ps1' @('-ScratchFolder', $items, '-Root', $snaps, '-Name', 'one')
    Test 'snapshot is taken and changes nothing' ($code -eq 0 -and (Get-Listing) -ceq $original)
    if ($code) { $out }
    $one = "$snaps\one"
    Invoke-Script 'restore.ps1' @('-Snapshot', $one)
    Test 'dry run finds no difference' ($code -eq 0)

    'Changing things'
    Put 'data\changed.txt' 'after, and longer'
    [IO.File]::Delete("$items\data\deleted.txt")
    Put 'data\empty.txt' 'no longer'
    [IO.File]::SetAttributes("$items\data\readonly.txt", 'Normal'); Put 'data\readonly.txt' 'read only after'; [IO.File]::SetAttributes("$items\data\readonly.txt", 'ReadOnly')
    [IO.File]::Delete("$items\data\" + [char]0xD55C + [char]0xAE00 + ' [1].txt')
    [IO.File]::WriteAllBytes("$items\data\binary.bin", [byte[]](255..0))
    [IO.Directory]::Delete("$items\data\sub", $true)
    [IO.Directory]::Delete("$items\data\empty-folder")
    Put 'data\added [2].txt' 'added'
    Put 'data\added-folder\x\y.txt' 'added'
    Put 'absent-folder\smooth.exe' 'added'
    Put 'Haneul.lnk' 'added'
    [IO.File]::Delete("$items\Smooth.lnk")
    [IO.File]::SetAttributes("$items\data\hidden.txt", 'Normal'); [IO.File]::Delete("$items\data\hidden.txt")
    Put 'Custom.theme' 'my own theme'
    # What an earlier restore that was cut short would leave.
    Put 'Smooth.lnk.haneul-restore.tmp' 'half of it'
    Put 'themes\TranscodedWallpaper' 'other picture'
    Put 'themes\Transcoded_000' 'added'
    Put 'themes\other.txt' 'changed by somebody else'
    $theirs = '{ "type": "command", "command": "smooth.exe --claude-statusline" }'
    Put 'json\changed.json' "{`r`n  `"model`": `"b`",`r`n  `"statusLine`": $theirs`r`n}`r`n"
    Put 'json\removed.json' '{ "n": 2 }'
    Put 'json\added.json' "$([char]0xFEFF){`n  `"model`": `"b`",`n  `"statusLine`": $theirs`n}`n"
    Put 'json\nofile.json' "{ `"statusLine`": $theirs }"
    Put 'json\nofile-shared.json' "{ `"model`": `"b`", `"statusLine`": $theirs }"
    [IO.File]::Delete("$items\json\gone.json")
    $changed = Get-Listing
    Invoke-Script 'restore.ps1' @('-Snapshot', $one)
    Test 'dry run finds differences and changes nothing' ($code -eq 3 -and (Get-Listing) -ceq $changed)
    Test 'and does not name the file that is not ours' (-not ("$out" -match 'other\.txt'))

    'A file that another program holds'
    $held = [IO.File]::Open("$items\data\changed.txt", 'Open', 'Read', 'Read')
    try { Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply') } finally { $held.Dispose() }
    Test 'is reported, not passed over' ($code -eq 3 -and "$out" -match 'FAILED file .*changed\.txt' -and "$out" -match 'Differences now: 1')
    Test 'keeps its contents, with nothing left beside it' ((Get-Text 'data\changed.txt') -ceq 'after, and longer' -and -not (Get-ChildItem $items -Recurse -Force -Filter '*.haneul-restore.tmp'))
    $out | Where-Object { $_ -match '^FAILED' }

    'A temporary file that cannot be written'
    [void][IO.Directory]::CreateDirectory("$items\data\changed.txt.haneul-restore.tmp")
    Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply')
    # That folder is itself something added, so it is gone afterwards.
    Test 'leaves the file whole' ($code -eq 3 -and (Get-Text 'data\changed.txt') -ceq 'after, and longer')

    'Restore'
    Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply')
    Test 'reports no difference left' ($code -eq 0 -and "$out" -match 'Differences now: 0')
    if ($code) { $out }
    Test 'left alone my wallpaper and theme' ((Get-Text 'themes\TranscodedWallpaper') -ceq 'other picture' -and (Test-Path "$items\themes\Transcoded_000") -and (Get-Text 'Custom.theme') -ceq 'my own theme' -and "$out" -match 'left as they are: 3')
    Start-Sleep -Milliseconds 1100
    Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply', '-IncludeWindowsSettings')
    Test 'puts those back too when asked' ($code -eq 0 -and "$out" -match 'Differences now: 0')
    Test 'a deleted file is read-only and hidden again' (([IO.File]::GetAttributes("$items\data\hidden.txt") -band 3) -eq 3)
    # The files that share their contents with others are looked at one by one, all else as a whole.
    $shared = '\\(json|themes)(\\|\||$)'
    $rest = { param($l) ($l -split "`n" | Where-Object { $_ -notmatch $shared }) -join "`n" }
    Test 'files and folders are as before: names, bytes and times' ((& $rest (Get-Listing)) -ceq (& $rest $original))
    Test 'a read-only file is back, and still read-only' ((Get-Text 'data\readonly.txt') -ceq 'read only before' -and ([IO.File]::GetAttributes("$items\data\readonly.txt") -band [IO.FileAttributes]::ReadOnly))
    Test 'the wallpaper file is back, the added one gone' ((Get-Text 'themes\TranscodedWallpaper') -ceq 'picture' -and -not (Test-Path "$items\themes\Transcoded_000"))
    Test 'left alone what is not ours' ((Get-Text 'themes\other.txt') -ceq 'changed by somebody else')
    Test 'JSON: changed member is back, the rest stays' ((Get-Text 'json\changed.json') -ceq "{`r`n  `"model`": `"b`",`r`n  `"statusLine`": $line`r`n}`r`n")
    $r = ConvertFrom-Json (Get-Text 'json\removed.json')
    Test 'JSON: removed member is back, the rest stays' ($r.statusLine.command -ceq 'mine' -and $r.n -eq 2)
    $b = [IO.File]::ReadAllBytes("$items\json\added.json")
    Test 'JSON: added member is gone, the rest and its mark stay' ($b[0] -eq 0xEF -and $b[3] -ne 0xEF -and (Get-Text 'json\added.json') -ceq "{`n  `"model`": `"b`"`n}`n")
    Test 'JSON: a file that was absent is gone' (-not (Test-Path "$items\json\nofile.json"))
    Test 'JSON: but not when it holds something else' ((Get-Text 'json\nofile-shared.json') -ceq '{ "model": "b" }')
    Test 'JSON: a deleted file has its member again' ((ConvertFrom-Json (Get-Text 'json\gone.json')).statusLine.command -ceq 'mine')
    $binned = @(Get-Binned)
    Test "removed items are in the recycle bin ($($binned.Count))" ($binned.Count -eq 7)

    'The state before the restore'
    $kept = @(Get-ChildItem $snaps -Directory -Filter 'one-before-restore-*' | Sort-Object Name)
    Invoke-Script 'restore.ps1' @('-Snapshot', $kept[0].FullName, '-Apply')
    Test 'can be put back too' ($code -eq 0 -and (Get-Text 'data\added-folder\x\y.txt') -ceq 'added' -and -not (Test-Path "$items\data\deleted.txt"))

    'Ended in the middle of writing'
    # A file large enough to be caught. Whenever the script ends, there has to be all of the old one or all of the new one.
    $big = New-Object byte[] 50000000; (New-Object Random 1).NextBytes($big)
    [IO.File]::WriteAllBytes("$items\data\big.bin", $big); $old = Get-Sha "$items\data\big.bin"
    Invoke-Script 'snapshot.ps1' @('-ScratchFolder', $items, '-Root', $snaps, '-Name', 'big')
    [Array]::Reverse($big); [IO.File]::WriteAllBytes("$items\data\big.bin", $big); $new = Get-Sha "$items\data\big.bin"
    $p = Start-Process $powershell "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$PSScriptRoot\restore.ps1`" -Snapshot `"$snaps\big`" -Apply" -WindowStyle Hidden -PassThru
    while (-not $p.HasExited -and -not [IO.File]::Exists("$items\data\big.bin.haneul-restore.tmp")) { [Threading.Thread]::Sleep(1) }
    $caught = -not $p.HasExited
    if ($caught) { $p.Kill() }
    $p.WaitForExit()
    $is = Get-Sha "$items\data\big.bin"
    Test "the file is whole (caught while writing: $caught, now the $(if ($is -ceq $new) { 'one from before' } else { 'restored one' }))" ($is -ceq $old -or $is -ceq $new)
    Invoke-Script 'restore.ps1' @('-Snapshot', "$snaps\big", '-Apply')
    Test 'the next restore finishes it and clears up' ($code -eq 0 -and (Get-Sha "$items\data\big.bin") -ceq $old -and -not (Test-Path "$items\data\*.haneul-restore.tmp"))

    'Guards'
    $before = Get-Listing
    $copy = @(Get-ChildItem "$one\files")[0].FullName
    [IO.File]::AppendAllText($copy, 'x')
    Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply')
    Test 'a damaged saved file is refused and nothing is written' ($code -eq 1 -and (Get-Listing) -ceq $before)
    Invoke-Script 'snapshot.ps1' @('-ScratchFolder', $env:USERPROFILE, '-Root', $snaps, '-Name', 'two')
    Test 'the test mode refuses a folder outside the test' ($code -eq 1 -and -not (Test-Path "$snaps\two"))
} finally {
    foreach ($i in @(Get-Binned)) {
        # $R... is the item, $I... beside it says where it came from.
        $info = Join-Path (Split-Path -Parent $i.Path) ((Split-Path -Leaf $i.Path) -replace '^\$R', '$I')
        if ((Split-Path -Leaf $i.Path) -like '$R*') { Remove-Item -LiteralPath $i.Path -Recurse -Force; Remove-Item -LiteralPath $info -Force }
    }
    Get-ChildItem -LiteralPath $temp -Recurse -Force -File | ForEach-Object { $_.Attributes = 'Normal' }
    [IO.Directory]::Delete($temp, $true)
}
Test 'nothing of the test is left, in the bin either' (-not (Test-Path $temp) -and @(Get-Binned).Count -eq 0)
if ($script:bad) { "$script:bad FAILED"; exit 1 }
'All passed'
exit 0
