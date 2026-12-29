<#
.SYNOPSIS
Tests snapshot.ps1 and restore.ps1 on the scratch key HKCU\Software\HaneulTest, and removes that key afterwards.

.DESCRIPTION
The registry is written nowhere else. The snapshots of the test go to a folder of their own in %TEMP%.
Exit code: 0 = all passed.
#>
[CmdletBinding()]
param()
trap { [Console]::Error.WriteLine("test-roundtrip: $_`n$($_.ScriptStackTrace)"); exit 1 }
. (Join-Path $PSScriptRoot 'lib\state.ps1')

$script:bad = 0
function Test([string]$What, [bool]$Ok) {
    if ($Ok) { "  ok      $What" } else { $script:bad++; "  FAILED  $What" }
}
$hkcu = [Microsoft.Win32.Registry]::CurrentUser
$powershell = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
function Invoke-Script([string]$File, [string[]]$With) {
    # What a child says on its error stream would end this script otherwise.
    $ErrorActionPreference = 'Continue'
    $script:out = @(& $powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot $File) @With 2>&1 | ForEach-Object { "$_" })
    $script:code = $LASTEXITCODE
}
# Written without the code under test: everything below the scratch key, as Windows exports it.
function Get-Dump {
    $f = Join-Path $temp 'dump.reg'
    & (Join-Path $env:SystemRoot 'System32\reg.exe') export "HKCU\$ScratchKey" $f /y | Out-Null
    if ($LASTEXITCODE) { throw 'reg export failed' }
    [IO.File]::ReadAllText($f)
}
function Set-Raw([string]$Key, [string]$Name, [int]$Type, [byte[]]$Data) { [Haneul.Reg]::Write("$ScratchKey\$Key", $Name, $Type, $Data) }
function Set-Text([string]$Key, [string]$Name, [string]$Text, [int]$Type = 1) { Set-Raw $Key $Name $Type ([Text.Encoding]::Unicode.GetBytes("$Text`0")) }
function Remove-Value([string]$Key, [string]$Name) { [Haneul.Reg]::DeleteValue("$ScratchKey\$Key", $Name) }

if (Test-Key $ScratchKey) { throw "HKCU\$ScratchKey is there already. This test will not touch what it did not make." }
$temp = Join-Path ([IO.Path]::GetTempPath()) "haneul-test-$([Guid]::NewGuid().ToString('N'))"
[void][IO.Directory]::CreateDirectory($temp)
try {
    'JSON (in memory only)'
    $j = "{`r`n  `"a`": [1, {`"statusLine`": 2}],`r`n  `"statusLine`": { `"type`": `"command`", `"command`": `"x \`"}, y`" },`r`n  `"z`": null`r`n}`r`n"
    $raw = [Haneul.Json]::Get($j, 'statusLine')
    Test 'finds the member, and not the nested one of the same name' ($raw -ceq '{ "type": "command", "command": "x \"}, y" }')
    $without = Edit-JsonText $j 'statusLine' $null
    Test 'removes it and leaves the rest' ($without -ceq "{`r`n  `"a`": [1, {`"statusLine`": 2}],`r`n  `"z`": null`r`n}`r`n")
    $back = ConvertFrom-Json (Edit-JsonText $without 'statusLine' $raw)
    Test 'adds it again' ($back.statusLine.command -ceq 'x "}, y' -and $back.a[0] -eq 1)
    Test 'replaces it' ((Edit-JsonText $j 'statusLine' '7') -ceq $j.Replace($raw, '7'))
    Test 'removes the first and the only one' ((Edit-JsonText '{"s": 1, "b": 2}' 's' $null) -ceq '{"b": 2}' -and (Edit-JsonText '{"s": 1}' 's' $null) -ceq '{}')
    Test 'starts from an empty file' ((ConvertFrom-Json (Edit-JsonText '' 's' '{"k":1}')).s.k -eq 1)
    Test 'white space is no difference, except in a text' ([Haneul.Json]::Tight("{ `"a b`" :`n 1 }") -ceq '{"a b":1}')
    $refused = $false; try { [void](Edit-JsonText '{"a": 1} // note' 's' '1') } catch { $refused = $true }
    Test 'leaves alone what is not plain JSON' $refused
    $bytes = ConvertTo-JsonBytes $j $true
    Test 'writes all of the text, with the mark it had' ($bytes.Length -eq 3 + $j.Length -and $bytes[0] -eq 0xEF -and [Text.Encoding]::UTF8.GetString($bytes, 3, $bytes.Length - 3) -ceq $j)
    Test 'and without one' ((ConvertTo-JsonBytes $j $false).Length -eq $j.Length)

    'Setting up the scratch key'
    Set-Text 'Named' '' 'the default value'
    Set-Text 'Named' 'Changed' ('before ' + [char]0xD55C + [char]0xB298)
    Set-Raw 'Named' 'Retyped' 4 ([BitConverter]::GetBytes([uint32]4294967295))
    Set-Text 'Named' 'Deleted' 'was here'
    Set-Text 'Named' 'Same' 'stays'
    Set-Raw 'Named' 'Empty' 3 (New-Object byte[] 0)
    # A text without its closing zero, with an odd length: only a raw copy brings that back.
    Set-Raw 'Named' 'Raw' 1 ([byte[]](65, 0, 66, 0, 67))
    Set-Raw 'Named' 'None' 0 ([byte[]](1, 2, 3))
    Set-Raw 'Named' 'Multi' 7 ([Text.Encoding]::Unicode.GetBytes("one`0two`0`0"))
    Set-Text 'Named' 'Expand' '%USERPROFILE%\x' 2
    Set-Raw 'Named' 'Big' 11 ([BitConverter]::GetBytes([uint64]18446744073709551615))
    Set-Text 'Named' 'Neighbour' 'not tracked'
    Set-Raw 'Match' 'Track1' 3 ([byte[]](0..255))
    Set-Text 'Match' 'Other' 'not tracked'
    Set-Text 'Tree' 'Top' 'top'
    Set-Text 'Tree\Inner\Deep' 'Leaf' 'leaf'
    $hkcu.CreateSubKey("$ScratchKey\Tree\EmptyKey").Close()
    Set-Text 'Subs\C:#a#smooth.exe' 'Value' 'Allow'
    Set-Text 'Subs\C:#a#other.exe' 'Value' 'Allow'
    $original = Get-Dump

    'Snapshot'
    Invoke-Script 'snapshot.ps1' @('-ScratchTest', '-Root', $temp, '-Name', 'one')
    Test 'is taken' ($code -eq 0)
    $one = Join-Path $temp 'one'
    $hash = Get-Sha (Join-Path $one 'snapshot.json')
    Test 'has not changed the key' ((Get-Dump) -ceq $original)
    Invoke-Script 'restore.ps1' @('-Snapshot', $one)
    Test 'dry run right after it finds no difference' ($code -eq 0 -and "$out" -match 'Differences: 0')
    Set-Text 'Named' 'Changed' 'after'
    Invoke-Script 'snapshot.ps1' @('-ScratchTest', '-Root', $temp, '-Name', 'one')
    Test 'an earlier one is never overwritten' ($code -eq 1 -and (Get-Sha (Join-Path $one 'snapshot.json')) -ceq $hash)

    'Changing things'
    Set-Text 'Named' '' 'another default'
    Set-Text 'Named' 'Retyped' '4294967295'
    Remove-Value 'Named' 'Deleted'
    Set-Text 'Named' 'Absent' 'was absent'
    Set-Raw 'Named' 'Empty' 3 ([byte[]](0))
    Set-Text 'Named' 'Raw' 'ABC'
    Set-Raw 'Named' 'None' 3 ([byte[]](1, 2, 3))
    Remove-Value 'Named' 'Multi'
    Set-Text 'Named' 'Expand' '%USERPROFILE%\x' 1
    Remove-Value 'Named' 'Big'
    Set-Text 'Match' 'Track1' 'other'
    Set-Text 'Match' 'Track2' 'added'
    $hkcu.DeleteSubKeyTree("$ScratchKey\Tree\Inner")
    $hkcu.DeleteSubKeyTree("$ScratchKey\Tree\EmptyKey")
    Set-Text 'Tree\New\Below' 'V' 'added'
    Set-Text 'AbsentTree\K' 'V' 'added'
    Set-Text 'AbsentKey\Deep' 'Value' 'added'
    Set-Text 'Subs\D:#b#smooth.exe' 'Value' 'Deny'
    Set-Text 'Subs\C:#a#smooth.exe' 'Value' 'Deny'
    Set-Text 'Shared' 'Ours' 'added'
    # From here on somebody else's: restore has to leave these.
    Set-Text 'Shared' 'Theirs' 'keep'
    Set-Text 'Named' 'Neighbour' 'changed by somebody else'
    Set-Text 'Match' 'Other' 'changed by somebody else'
    Set-Text 'Subs\D:#b#other.exe' 'Value' 'keep'
    $changed = Get-Dump

    'Dry run'
    Invoke-Script 'restore.ps1' @('-Snapshot', $one)
    Test 'finds differences' ($code -eq 3)
    $text = $out -join "`n"
    foreach ($n in 'Changed] value: HKCU\Software\HaneulTest\Named -> Changed', 'Changed] value: HKCU\Software\HaneulTest\Named -> Retyped', 'Missing] value: HKCU\Software\HaneulTest\Named -> Deleted', 'Added] value: HKCU\Software\HaneulTest\Named -> Absent', 'Changed] value: HKCU\Software\HaneulTest\Named -> (default)', 'Added] value: HKCU\Software\HaneulTest\Match -> Track2', 'Missing] key: HKCU\Software\HaneulTest\Tree\Inner', 'Added] key: HKCU\Software\HaneulTest\Tree\New', 'Added] key: HKCU\Software\HaneulTest\AbsentTree', 'Added] emptied key: HKCU\Software\HaneulTest\AbsentKey') {
        Test "names [$n" ($text.Contains("[$n"))
    }
    Test 'says nothing of what is not ours' (-not ($text -cmatch 'Neighbour|-> Other|Theirs|other\.exe'))
    Test 'has changed nothing' ((Get-Dump) -ceq $changed)

    'Restore'
    Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply')
    Test 'reports success and no difference left' ($code -eq 0 -and "$out" -match 'Differences now: 0')
    $after = Get-Dump
    # Take the foreign changes back by hand. Then all has to be as at the start, to the last byte of the export.
    Test 'left alone what is not ours' ($after.Contains('"Theirs"="keep"') -and ([regex]::Matches($after, 'changed by somebody else')).Count -eq 2 -and $after.Contains('D:#b#other.exe'))
    $hkcu.DeleteSubKeyTree("$ScratchKey\Shared")
    $hkcu.DeleteSubKeyTree("$ScratchKey\Subs\D:#b#other.exe")
    Set-Text 'Named' 'Neighbour' 'not tracked'
    Set-Text 'Match' 'Other' 'not tracked'
    # Values come back at the end of their key, so the lines are compared in order of the alphabet, key by key.
    function Get-Sorted([string]$Dump) { ($Dump -replace "\\`r`n\s+", '' -split "(?=`r`n\[)" | ForEach-Object { ($_.Trim() -split "`r`n" | Sort-Object -CaseSensitive) -join "`n" } | Sort-Object -CaseSensitive) -join "`n" }
    Test 'everything else is exactly as before' ((Get-Sorted (Get-Dump)) -ceq (Get-Sorted $original))
    Invoke-Script 'restore.ps1' @('-Snapshot', $one)
    Test 'dry run afterwards finds no difference' ($code -eq 0)

    'The state before the restore'
    $kept = @(Get-ChildItem $temp -Directory -Filter 'one-before-restore-*')
    Test 'was saved' ($kept.Count -eq 1)
    Invoke-Script 'restore.ps1' @('-Snapshot', $kept[0].FullName, '-Apply')
    Test 'can be put back too' ($code -eq 0 -and [Haneul.Reg]::Read("$ScratchKey\Named", 'Absent') -and -not [Haneul.Reg]::Read("$ScratchKey\Named", 'Deleted'))

    'A damaged snapshot'
    [IO.File]::AppendAllText((Join-Path $one 'snapshot.json'), ' ')
    $changed = Get-Dump
    Invoke-Script 'restore.ps1' @('-Snapshot', $one, '-Apply')
    Test 'is refused and nothing is written' ($code -eq 1 -and (Get-Dump) -ceq $changed)
} finally {
    if (Test-Key $ScratchKey) { $hkcu.DeleteSubKeyTree($ScratchKey) }
    [IO.Directory]::Delete($temp, $true)
}
Test 'the scratch key is gone' (-not (Test-Key $ScratchKey))
if ($script:bad) { "$script:bad FAILED"; exit 1 }
'All passed'
exit 0
