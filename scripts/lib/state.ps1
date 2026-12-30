# Shared by snapshot.ps1 and restore.ps1. Windows PowerShell 5.1, ASCII only.
# A state is what Get-State reads for a list of scopes. Compare-State tells two of them apart.
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

if (-not ('Haneul.Reg' -as [type])) {
    Add-Type -TypeDefinition ([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'native.cs')))
}

$FormatVersion = 1
$ScratchKey = 'Software\HaneulTest'

# --- What is looked at -------------------------------------------------------------------------------------------
# Registry paths are below HKEY_CURRENT_USER. Smooth writes nowhere else. See docs/SYSTEM-CHANGES.md for the reasons.
#   value    the named values of a key           match    the values whose name matches
#   tree     a key with everything below it      subkeys  the subkeys whose name matches, with everything below
#   file     one file                            files    the files of a folder whose name matches, not below it
#   folder   a folder with everything below it   json     one top-level member of a JSON file, not the rest of it
#   live     something Windows is asked for
function Get-RealScopes {
    $cv = 'Software\Microsoft\Windows\CurrentVersion'
    $night = "$cv\CloudStore\Store\DefaultAccount\Current\default`$windows.data.bluelightreduction.bluelightreductionstate\windows.data.bluelightreduction.bluelightreductionstate"
    $consent = "$cv\CapabilityAccessManager\ConsentStore"
    $claude = if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE '.claude' }
    $themes = Join-Path $env:APPDATA 'Microsoft\Windows\Themes'

    # Starting with Windows, and the entry in Installed apps.
    @{ kind = 'value'; path = "$cv\Run"; names = @('Smooth', 'Haneul') }
    @{ kind = 'value'; path = "$cv\Explorer\StartupApproved\Run"; names = @('Smooth', 'Haneul') }
    foreach ($app in 'Smooth', 'Haneul') { @{ kind = 'tree'; path = "$cv\Uninstall\$app" } }
    # Dark mode, transparency, accent colour.
    @{ kind = 'match'; path = "$cv\Themes\Personalize"; pattern = '^' }
    @{ kind = 'value'; path = "$cv\Themes"; names = @('CurrentTheme', 'ColorSetFromTheme', 'WallpaperSetFromTheme') }
    @{ kind = 'value'; path = "$cv\Themes\History"; names = @('AutoColor') }
    @{ kind = 'match'; path = "$cv\Themes\History\Colors"; pattern = '^ColorHistory' }
    @{ kind = 'match'; path = 'Software\Microsoft\Windows\DWM'; pattern = '^(AccentColor|Colorization|ColorPrevalence|EnableWindowColorization)' }
    @{ kind = 'match'; path = "$cv\Explorer\Accent"; pattern = '^' }
    # Wallpaper.
    @{ kind = 'match'; path = 'Control Panel\Desktop'; pattern = '^(WallPaper|WallpaperStyle|TileWallpaper|WallpaperOrigin[XY]|AutoColorization|ImageColor|LastUpdated|MaxVirtualDesktopDimension|MaxMonitorDimension|TranscodedImage.*)$' }
    @{ kind = 'value'; path = 'Control Panel\Colors'; names = @('Background') }
    @{ kind = 'match'; path = "$cv\Explorer\Wallpapers"; pattern = '^' }
    @{ kind = 'files'; path = $themes; pattern = '^(Transcoded.*|slideshow\.ini)$' }
    @{ kind = 'file'; path = (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\Themes\Custom.theme') }
    # Night light.
    @{ kind = 'value'; path = $night; names = @('Data') }
    # The taskbar, as Explorer writes it down, and as it is now.
    @{ kind = 'tree'; path = "$cv\Explorer\StuckRects3" }
    @{ kind = 'tree'; path = "$cv\Explorer\MMStuckRects3" }
    @{ kind = 'live'; name = 'taskbar.windows' }
    @{ kind = 'live'; name = 'taskbar.state' }
    # What Windows remembers of permissions Smooth asks for.
    foreach ($c in 'userNotificationListener', 'location', 'radios') {
        @{ kind = 'value'; path = "$consent\$c"; names = @('Value', 'LastSetTime') }
        @{ kind = 'subkeys'; path = "$consent\$c\NonPackaged"; pattern = '(smooth|haneul)[^#]*\.exe$' }
    }
    # Power plan and mode.
    @{ kind = 'live'; name = 'power.plan' }
    @{ kind = 'live'; name = 'power.mode.mains' }
    @{ kind = 'live'; name = 'power.mode.battery' }
    # Files.
    foreach ($app in 'Smooth', 'Haneul') {
        $own = [Environment]::GetEnvironmentVariable("${app}_HOME".ToUpperInvariant())
        @{ kind = 'folder'; path = $(if ($own) { $own } else { Join-Path $env:LOCALAPPDATA $app }) }
        @{ kind = 'folder'; path = (Join-Path $env:LOCALAPPDATA "Programs\$app") }
        @{ kind = 'file'; path = (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$app.lnk") }
        @{ kind = 'file'; path = (Join-Path $claude "settings.json.before-$($app.ToLowerInvariant())") }
    }
    @{ kind = 'json'; path = (Join-Path $claude 'settings.json'); member = 'statusLine' }
}

# Whether a difference is about Smooth or Haneul, or about a setting of Windows that you may have changed yourself.
# Goes by the item and not by a mark in the snapshot, so it also holds for older snapshots. What is not known to belong
# to the programs counts as a setting of Windows, and those are only put back when asked for.
function Test-OfApp($Difference, $Scopes) {
    $id = $Difference.Id
    switch ($Difference.What) {
        # Hiding the taskbar is what these programs do. Its state is what they set.
        'live' { return $id -like 'taskbar.*' }
        'json' { return $true }
        { 'file', 'folder' -contains $_ } {
            if ($id -match '\\(Smooth|Haneul)\.lnk$|\\settings\.json\.before-(smooth|haneul)$') { return $true }
            foreach ($s in $Scopes) { if ($s.kind -eq 'folder' -and "$id\".StartsWith("$($s.path)\", [StringComparison]::OrdinalIgnoreCase)) { return $true } }
            return $false
        }
        default {
            $at = $id.IndexOf("`n")
            $key = if ($at -ge 0) { $id.Substring(0, $at) } else { $id }
            $name = if ($at -ge 0) { $id.Substring($at + 1) } else { '' }
            if ($key -match '\\CurrentVersion\\(Run|Explorer\\StartupApproved\\Run)$') { return 'Smooth', 'Haneul' -contains $name }
            if ("$key\" -match '\\CurrentVersion\\Uninstall\\(Smooth|Haneul)\\') { return $true }
            if ($key -match '\\ConsentStore\\[^\\]+\\NonPackaged\\[^\\]*(smooth|haneul)[^\\#]*\.exe(\\|$)') { return $true }
            return "$key\" -like "$ScratchKey\*" -and "$key\" -notlike "$ScratchKey\Windows\*"
        }
    }
}

# For the round trip of test-roundtrip.ps1. Nothing outside the scratch key.
function Get-ScratchScopes {
    @{ kind = 'value'; path = "$ScratchKey\Named"; names = @('', 'Changed', 'Retyped', 'Deleted', 'Absent', 'Same', 'Empty', 'Raw', 'None', 'Multi', 'Expand', 'Big') }
    @{ kind = 'match'; path = "$ScratchKey\Match"; pattern = '^Track' }
    @{ kind = 'tree'; path = "$ScratchKey\Tree" }
    @{ kind = 'tree'; path = "$ScratchKey\AbsentTree" }
    @{ kind = 'value'; path = "$ScratchKey\AbsentKey\Deep"; names = @('Value') }
    @{ kind = 'value'; path = "$ScratchKey\Shared"; names = @('Ours') }
    @{ kind = 'subkeys'; path = "$ScratchKey\Subs"; pattern = 'smooth\.exe$' }
    # Stands for the settings of Windows, which are only put back when asked for.
    @{ kind = 'value'; path = "$ScratchKey\Windows\Look"; names = @('Changed', 'Deleted', 'Absent') }
}

# For test-files.ps1. Nothing outside a folder of that test in the temporary folder.
function Assert-ScratchPath([string]$Path) {
    $top = [IO.Path]::GetFullPath((Join-Path ([IO.Path]::GetTempPath()) 'haneul-test-'))
    $full = [IO.Path]::GetFullPath($Path)
    if (-not $full.StartsWith($top, [StringComparison]::OrdinalIgnoreCase) -or $full.Substring($top.Length) -notmatch '^[0-9a-f]{32}(\\|$)') { throw "Not in a scratch folder: $Path" }
}
function Get-ScratchFileScopes([string]$Folder) {
    Assert-ScratchPath $Folder
    @{ kind = 'folder'; path = "$Folder\data" }
    @{ kind = 'folder'; path = "$Folder\absent-folder" }
    @{ kind = 'file'; path = "$Folder\Smooth.lnk" }
    @{ kind = 'file'; path = "$Folder\Haneul.lnk" }
    @{ kind = 'file'; path = "$Folder\Custom.theme" }
    @{ kind = 'files'; path = "$Folder\themes"; pattern = '^Transcoded' }
    foreach ($n in 'changed', 'removed', 'added', 'nofile', 'nofile-shared', 'gone') { @{ kind = 'json'; path = "$Folder\json\$n.json"; member = 'statusLine' } }
}

# --- Reading -----------------------------------------------------------------------------------------------------
function Open-Key([string]$Path) { [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey($Path, $false) }
function Test-Key([string]$Path) { $k = Open-Key $Path; if ($k) { $k.Close(); $true } else { $false } }
function Get-ValueNames([string]$Path) { $k = Open-Key $Path; if ($k) { try { $k.GetValueNames() } finally { $k.Close() } } }
function Get-SubKeys([string]$Path) { $k = Open-Key $Path; if ($k) { try { $k.GetSubKeyNames() } finally { $k.Close() } } }
function Get-Sha([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    $f = New-Object IO.FileStream($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete')
    try { [BitConverter]::ToString($sha.ComputeHash($f)).Replace('-', '').ToLowerInvariant() } finally { $f.Dispose(); $sha.Dispose() }
}

function New-State {
    # Hashtables of PowerShell do not tell upper from lower case, and neither do the registry and the file system.
    @{ values = @{}; keys = @{}; absent = @{}; files = @{}; dirs = @{}; json = @{}; live = @{} }
}
function Add-Value($State, [string]$Path, [string]$Name) {
    $v = [Haneul.Reg]::Read($Path, $Name)
    if ($null -ne $v) { $State.values["$Path`n$Name"] = @{ path = $Path; name = $Name; type = $v.Type; data = [Convert]::ToBase64String($v.Data) } }
}
# A key that is not there, and the ones above it that are not there either.
function Add-Absent($State, [string]$Path) {
    while ($Path -and -not (Test-Key $Path)) {
        $State.absent[$Path] = $true
        $at = $Path.LastIndexOf('\')
        $Path = if ($at -gt 0) { $Path.Substring(0, $at) } else { '' }
    }
}
function Add-Tree($State, [string]$Path) {
    if (-not (Test-Key $Path)) { return }
    $State.keys[$Path] = $true
    foreach ($n in @(Get-ValueNames $Path)) { Add-Value $State $Path $n }
    foreach ($k in @(Get-SubKeys $Path)) { Add-Tree $State "$Path\$k" }
}
function Add-File($State, [string]$Path) {
    if (-not [IO.File]::Exists($Path)) { return }
    $i = New-Object IO.FileInfo($Path)
    $State.files[$Path] = @{ path = $Path; sha256 = (Get-Sha $Path); length = $i.Length; written = $i.LastWriteTimeUtc.Ticks.ToString(); attributes = [int]($i.Attributes -band [IO.FileAttributes]'ReadOnly, Hidden') }
}
function Add-Folder($State, [string]$Path) {
    if (-not [IO.Directory]::Exists($Path)) { return }
    $State.dirs[$Path] = $true
    foreach ($f in [IO.Directory]::GetFiles($Path)) { Add-File $State $f }
    foreach ($d in [IO.Directory]::GetDirectories($Path)) {
        if ([IO.File]::GetAttributes($d) -band [IO.FileAttributes]::ReparsePoint) { throw "Will not follow the link $d" }
        Add-Folder $State $d
    }
}
function Read-JsonText([string]$Path) {
    $b = [IO.File]::ReadAllBytes($Path)
    $bom = $b.Length -ge 3 -and $b[0] -eq 0xEF -and $b[1] -eq 0xBB -and $b[2] -eq 0xBF
    $skip = if ($bom) { 3 } else { 0 }
    # Strict: a file in another encoding is an error, not a file to be changed.
    @{ bom = $bom; text = (New-Object Text.UTF8Encoding($false, $true)).GetString($b, $skip, $b.Length - $skip) }
}
# The text with that member as it was, or without it if there was none. Everything else in it stays, letter by letter.
function Edit-JsonText([string]$Text, [string]$Member, $Raw) {
    if (-not $Text.Trim()) { $Text = '{}' }
    $value = if ($null -eq $Raw) { [NullString]::Value } else { [string]$Raw }
    $new = [Haneul.Json]::Set($Text, $Member, $value)
    if ([Haneul.Json]::Get($new, $Member) -cne $Raw) { throw 'The changed text does not read back as it should' }
    $new
}
function ConvertTo-JsonBytes([string]$Text, [bool]$Bom) {
    $utf8 = New-Object Text.UTF8Encoding($Bom)
    , [byte[]]($utf8.GetPreamble() + $utf8.GetBytes($Text))
}
function Read-Live([string]$Name) {
    switch ($Name) {
        'taskbar.windows' { [Haneul.Live]::TaskbarWindows() }
        'taskbar.state' { [Haneul.Live]::TaskbarState() }
        'power.plan' { [Haneul.Live]::PowerPlan() }
        'power.mode.mains' { [Haneul.Live]::PowerMode($true) }
        'power.mode.battery' { [Haneul.Live]::PowerMode($false) }
        default { throw "Unknown live item $Name" }
    }
}

function Get-State($Scopes) {
    $s = New-State
    foreach ($c in $Scopes) {
        switch ($c.kind) {
            'value' { Add-Absent $s $c.path; foreach ($n in $c.names) { Add-Value $s $c.path $n } }
            'match' { Add-Absent $s $c.path; foreach ($n in @(Get-ValueNames $c.path) -match $c.pattern) { Add-Value $s $c.path $n } }
            'tree' { Add-Absent $s $c.path; Add-Tree $s $c.path }
            'subkeys' { Add-Absent $s $c.path; foreach ($k in @(Get-SubKeys $c.path) -match $c.pattern) { Add-Tree $s "$($c.path)\$k" } }
            'file' { Add-File $s $c.path }
            'files' {
                if ([IO.Directory]::Exists($c.path)) {
                    foreach ($f in [IO.Directory]::GetFiles($c.path)) { if ([IO.Path]::GetFileName($f) -match $c.pattern) { Add-File $s $f } }
                }
            }
            'folder' { Add-Folder $s $c.path }
            'json' {
                $e = @{ path = $c.path; member = $c.member; file = [IO.File]::Exists($c.path); raw = $null; empty = $false }
                if ($e.file) {
                    $t = (Read-JsonText $c.path).text
                    if ($t.Trim()) { $e.raw = [Haneul.Json]::Get($t, $c.member); $e.empty = [Haneul.Json]::Count($t) -eq 0 }
                }
                $s.json["$($c.path)`n$($c.member)"] = $e
            }
            'live' { $v = Read-Live $c.name; if ($null -ne $v) { $s.live[$c.name] = $v } }
            default { throw "Unknown kind of scope: $($c.kind)" }
        }
    }
    $s
}

# --- Comparing ---------------------------------------------------------------------------------------------------
function Test-Below([string]$Path, $Tops) {
    foreach ($t in $Tops) { if ($Path.StartsWith("$t\", [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    $false
}
function New-Difference($What, $How, $Id, $Was, $Now) { [pscustomobject]@{ What = $What; How = $How; Id = $Id; Was = $Was; Now = $Now } }

# Added = was absent, Missing = has gone, Changed. In the order in which they can be put right.
function Compare-State($Was, $Now) {
    foreach ($n in $Was.live.Keys) {
        $v = if ($Now.live.ContainsKey($n)) { $Now.live[$n] } else { $null }
        if ($v -cne $Was.live[$n]) { New-Difference 'live' 'Changed' $n $Was.live[$n] $v }
    }

    foreach ($d in $Was.dirs.Keys | Sort-Object Length) { if (-not $Now.dirs.ContainsKey($d)) { New-Difference 'folder' 'Missing' $d $null $null } }
    foreach ($f in $Was.files.Keys | Sort-Object) {
        if (-not $Now.files.ContainsKey($f)) { New-Difference 'file' 'Missing' $f $Was.files[$f] $null }
        elseif ($Now.files[$f].sha256 -cne $Was.files[$f].sha256) { New-Difference 'file' 'Changed' $f $Was.files[$f] $Now.files[$f] }
    }
    $new = @($Now.dirs.Keys | Where-Object { -not $Was.dirs.ContainsKey($_) })
    foreach ($f in $Now.files.Keys | Sort-Object) { if (-not $Was.files.ContainsKey($f) -and -not (Test-Below $f $new)) { New-Difference 'file' 'Added' $f $null $Now.files[$f] } }
    foreach ($d in $new | Sort-Object) { if (-not (Test-Below $d $new)) { New-Difference 'folder' 'Added' $d $null $null } }

    foreach ($j in $Was.json.Keys) {
        $a = $Was.json[$j]; $b = $Now.json[$j]
        $x = if ($null -ne $a.raw) { [Haneul.Json]::Tight($a.raw) } else { $null }
        $y = if ($null -ne $b.raw) { [Haneul.Json]::Tight($b.raw) } else { $null }
        if ($x -cne $y) {
            $how = if ($null -eq $x) { 'Added' } elseif ($null -eq $y) { 'Missing' } else { 'Changed' }
            New-Difference 'json' $how $j $a $b
        } elseif (-not $a.file -and $b.file -and $b.empty) { New-Difference 'json' 'Added' $j $a $b }
    }

    foreach ($k in $Was.keys.Keys | Sort-Object Length) { if (-not $Now.keys.ContainsKey($k)) { New-Difference 'key' 'Missing' $k $null $null } }
    foreach ($v in $Was.values.Keys | Sort-Object) {
        $a = $Was.values[$v]
        if (-not $Now.values.ContainsKey($v)) { New-Difference 'value' 'Missing' $v $a $null }
        else { $b = $Now.values[$v]; if ($a.type -ne $b.type -or $a.data -cne $b.data) { New-Difference 'value' 'Changed' $v $a $b } }
    }
    $new = @($Now.keys.Keys | Where-Object { -not $Was.keys.ContainsKey($_) })
    $top = @($new | Where-Object { -not (Test-Below $_ $new) } | Sort-Object)
    foreach ($v in $Now.values.Keys | Sort-Object) {
        $b = $Now.values[$v]
        if (-not $Was.values.ContainsKey($v) -and $new -notcontains $b.path) { New-Difference 'value' 'Added' $v $null $b }
    }
    foreach ($k in $top) { New-Difference 'key' 'Added' $k $null $null }
    # Keys that only came for the sake of the above. One that holds anything else belongs to somebody else by now, and stays.
    $gone = @{}
    foreach ($k in $top) { $gone[$k] = $true }
    foreach ($k in $Was.absent.Keys | Sort-Object Length -Descending) {
        if ($gone.ContainsKey($k) -or -not (Test-Key $k)) { continue }
        $foreign = @(Get-ValueNames $k | Where-Object { -not $Now.values.ContainsKey("$k`n$_") }) + @(Get-SubKeys $k | Where-Object { -not $gone.ContainsKey("$k\$_") })
        if ($foreign.Count -eq 0) { $gone[$k] = $true; New-Difference 'emptied key' 'Added' $k $null $null }
    }
}

# --- Showing -----------------------------------------------------------------------------------------------------
$TypeNames = @{ 0 = 'NONE'; 1 = 'SZ'; 2 = 'EXPAND_SZ'; 3 = 'BINARY'; 4 = 'DWORD'; 7 = 'MULTI_SZ'; 11 = 'QWORD' }
function Limit-Text([string]$Text) { if ($Text.Length -gt 90) { $Text.Substring(0, 87) + '...' } else { $Text } }
function Format-Side($What, $Side) {
    if ($null -eq $Side) { return '(absent)' }
    switch ($What) {
        'value' {
            $b = [Convert]::FromBase64String($Side.data)
            $type = [int]$Side.type
            $name = if ($TypeNames.ContainsKey($type)) { $TypeNames[$type] } else { "type $type" }
            $text = if ($type -eq 4 -and $b.Length -eq 4) { '0x{0:x8}' -f [BitConverter]::ToUInt32($b, 0) }
            elseif ($type -eq 11 -and $b.Length -eq 8) { '0x{0:x16}' -f [BitConverter]::ToUInt64($b, 0) }
            elseif (1, 2, 7 -contains $type) { '"' + [Text.Encoding]::Unicode.GetString($b).TrimEnd([char]0).Replace([string][char]0, ' | ') + '"' }
            else { "$($b.Length) bytes " + [BitConverter]::ToString($b).Replace('-', ' ') }
            Limit-Text "$name $text"
        }
        'file' { "$($Side.length) bytes, sha256 $($Side.sha256.Substring(0, 12))" }
        'json' { if ($null -ne $Side.raw) { Limit-Text ([Haneul.Json]::Tight($Side.raw)) } elseif ($Side.file) { '(not in the file)' } else { '(no file)' } }
        default { "$Side" }
    }
}
function Format-Difference($d) {
    $id = $d.Id.Replace("`n", ' -> ')
    if ('value', 'key', 'emptied key' -contains $d.What) { $id = "HKCU\$id" }
    if ($d.What -eq 'value' -and $id.EndsWith(' -> ')) { $id += '(default)' }
    $lines = @("[$($d.How)] $($d.What): $id")
    if ($null -ne $d.Was -or $null -ne $d.Now) {
        $lines += "    snapshot: $(Format-Side $d.What $d.Was)"
        $lines += "    now:      $(Format-Side $d.What $d.Now)"
    }
    $lines -join "`r`n"
}

# --- Keeping -----------------------------------------------------------------------------------------------------
function Get-UserSid { [Security.Principal.WindowsIdentity]::GetCurrent().User.Value }

# Writes a new snapshot folder and never touches one that exists. Returns its path.
function Save-Snapshot([string]$Root, [string]$Name, [string]$Set, $Scopes, $State) {
    if ($Name -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]*$') { throw "Not a usable name: $Name" }
    $to = Join-Path $Root $Name
    if (Test-Path -LiteralPath $to) { throw "There is a snapshot with this name already, and it stays as it is: $to" }
    [void][IO.Directory]::CreateDirectory($Root)
    # Only gets its name when it is complete.
    $part = "$to.$([Guid]::NewGuid().ToString('N')).partial"
    [void][IO.Directory]::CreateDirectory((Join-Path $part 'files'))
    try {
        foreach ($f in $State.files.Values) {
            $copy = Join-Path $part "files\$($f.sha256)"
            if (-not [IO.File]::Exists($copy)) { [IO.File]::Copy($f.path, $copy); [IO.File]::SetAttributes($copy, 'Normal') }
            if ((Get-Sha $copy) -cne $f.sha256) { throw "$($f.path) has changed while it was being saved. Try again." }
        }
        $doc = [ordered]@{
            format = $FormatVersion; set = $Set; taken = [DateTime]::UtcNow.ToString('o'); user = (Get-UserSid); windows = [Environment]::OSVersion.Version.ToString()
            scopes = @($Scopes)
            state = [ordered]@{
                values = @($State.values.Values); keys = @($State.keys.Keys); absent = @($State.absent.Keys)
                files = @($State.files.Values); dirs = @($State.dirs.Keys); json = @($State.json.Values)
                live = @($State.live.Keys | ForEach-Object { @{ name = $_; value = $State.live[$_] } })
            }
        }
        $file = Join-Path $part 'snapshot.json'
        [IO.File]::WriteAllText($file, (ConvertTo-Json $doc -Depth 8), (New-Object Text.UTF8Encoding($false)))
        [IO.File]::WriteAllText((Join-Path $part 'snapshot.sha256'), (Get-Sha $file))
        [IO.Directory]::Move($part, $to)
    } catch {
        [IO.Directory]::Delete($part, $true)
        throw
    }
    $to
}

function Read-Snapshot([string]$Path) {
    $file = Join-Path $Path 'snapshot.json'
    if (-not [IO.File]::Exists($file)) { throw "No snapshot in $Path" }
    if ((Get-Sha $file) -cne [IO.File]::ReadAllText((Join-Path $Path 'snapshot.sha256')).Trim()) { throw "snapshot.json is damaged or was edited: $Path" }
    $doc = ConvertFrom-Json ([IO.File]::ReadAllText($file))
    if ($doc.format -ne $FormatVersion) { throw "This snapshot has format $($doc.format), not $FormatVersion" }
    if ($doc.user -cne (Get-UserSid)) { throw 'This snapshot belongs to another user account' }
    $s = New-State
    foreach ($v in $doc.state.values) { $s.values["$($v.path)`n$($v.name)"] = $v }
    foreach ($k in $doc.state.keys) { $s.keys[$k] = $true }
    foreach ($k in $doc.state.absent) { $s.absent[$k] = $true }
    foreach ($d in $doc.state.dirs) { $s.dirs[$d] = $true }
    foreach ($j in $doc.state.json) { $s.json["$($j.path)`n$($j.member)"] = $j }
    foreach ($l in $doc.state.live) { $s.live[$l.name] = $l.value }
    foreach ($f in $doc.state.files) {
        $copy = Join-Path $Path "files\$($f.sha256)"
        if (-not [IO.File]::Exists($copy) -or (Get-Sha $copy) -cne $f.sha256) { throw "The saved copy of $($f.path) is missing or damaged" }
        # Not in the snapshots of earlier versions.
        if (-not $f.PSObject.Properties['attributes']) { $f | Add-Member attributes 0 }
        $s.files[$f.path] = $f
    }
    if ($doc.set -eq 'scratch') {
        $paths = @($doc.scopes | ForEach-Object { if ('value', 'match', 'tree', 'subkeys' -notcontains $_.kind) { throw 'A scratch snapshot holds registry items only' }; $_.path }) + @($s.keys.Keys) + @($s.absent.Keys) + @($s.values.Values | ForEach-Object { $_.path })
        if ($paths | Where-Object { "$_\" -notlike "$ScratchKey\*" }) { throw 'A scratch snapshot must stay inside the scratch key' }
    }
    if ($doc.set -eq 'scratch-files') {
        if ($s.values.Count + $s.keys.Count + $s.absent.Count + $s.live.Count) { throw 'A scratch file snapshot holds files only' }
        foreach ($c in $doc.scopes) { if ('folder', 'file', 'files', 'json' -notcontains $c.kind) { throw 'A scratch file snapshot holds files only' }; Assert-ScratchPath $c.path }
        foreach ($p in @($s.files.Keys) + @($s.dirs.Keys) + @($s.json.Values | ForEach-Object { $_.path })) { Assert-ScratchPath $p }
    }
    @{ path = $Path; set = $doc.set; taken = $doc.taken; scopes = @($doc.scopes); state = $s }
}

# Smooth would change things again while they are read or put back.
function Assert-NotRunning {
    $p = @(Get-Process -Name 'smooth', 'smooth.old', 'haneul' -ErrorAction SilentlyContinue)
    if ($p.Count) { throw "Smooth or Haneul is running (process $($p.Id -join ', ')). Quit it first." }
}
