# Installs Subtitles Plus into VISE's plugins folder, or takes it out again.
# Started by Install.cmd and Uninstall.cmd. Works with Windows PowerShell 5.1.
#
# It looks for VISE itself (vise_core.dll), so it works with every launcher and
# not only with the ones it knows by name. It reads folders and the launchers'
# settings, and writes only into the plugins folder you choose.
#
#   -Uninstall   takes the mod out
#   -Folder      a folder to use instead of looking for one
#   -All         every launcher it finds, without asking which one
#   -Everywhere  looks through all drives right away, not only where launchers usually are
#   -Yes         answers every question with its default
param([switch]$Uninstall, [string]$Folder, [switch]$All, [switch]$Everywhere, [switch]$Yes)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # it has a bar of its own

$Name = 'Subtitles Plus'
$Version = '1.3.0'
$Data = 'SubtitlesPlus'
$Asi = 'SubtitlesPlus.asi'
$Settings = @('SubtitlesPlus\SubtitlesPlus.ini', 'SubtitlesPlus.ini')   # made by the mod itself, in the plugins folder; some move it there
$Logs = @('SubtitlesPlus\SubtitlesPlus.log')
$Clashes = @('Overheard.asi', 'radio-subs.asi')    # mods that do the same job, and older versions
$ViseLink = 'https://github.com/letilav0/VISE/releases'
$Package = Join-Path (Split-Path -Parent $PSScriptRoot) 'plugins'
$Windows = $env:OS -eq 'Windows_NT'
$Slash = [IO.Path]::DirectorySeparatorChar

# Programs that run the game, and what people call them. The first that fits
# counts. Only for the list: a launcher that isn't in here works just as well.
$Launchers = @(
    @('vodka-continued*', 'Vodka Continued'), @('vodka-rdna*', 'Vodka RDNA'), @('vodka*', 'Vodka'), @('tequila*', 'Tequila'),
    @('darner*', 'Darner'), @('suspect*', 'Suspect'), @('pengvin*', 'PengVIn'), @('anachronic*', 'Anachronic'),
    @('larpsandwich*', 'LarpSandwich'), @('cointosser*', 'CoinTosser'), @('lmb*', 'LMB (Larp More Better)'),
    @('larpmorebetter*', 'LMB (Larp More Better)'), @('larp-launcher*', 'LMB (Larp More Better)'), @('larprtx*', 'LarpRTX'),
    @('larpslop*', 'LARPSLOP'), @('larp*', 'LarpCity'), @('cnf*', 'CNF'), @('gimzzy*', 'Gimzzy'), @('gimmzy*', 'Gimzzy'),
    @('revictory*', 'ReVIctory'), @('nvictory*', 'VIctory'), @('victory*', 'VIctory'), @('foxhound*', 'Foxhound'),
    @('vesper*', 'Vesper'), @('oceandrive*', 'OceanDrive'), @('minixs*', 'MiniXS'), @('jaxe*', 'Jaxe'), @('clancy*', 'Clancy'),
    @('mandy*', 'Mandy'), @('leila*', 'Leila'), @('aura*', 'AURA'), @('hustler*', 'Hustler'), @('fidelity-hustler*', 'Fidelity-Hustler'),
    @('dilih*', 'DILIH'), @('sousa*', 'Sousa'), @('whiskey*', 'Whiskey'), @('xcl*', 'XCL'), @('vcrr*', 'VCRR'), @('wingvin*', 'WingVIn'), @('vibox*', 'ViBox')
)
$NotTheGame = @('*setup*', '*install*', 'unins*', '*crash*', '*updat*', '*helper*', 'game_*', 'vc_redist*')
# What the folders of launchers, or the ones people keep them in, have in their names.
$Likely = 'vodka|tequila|darner|suspect|larp|lmb|victory|vesper|vise|gta|grand ?theft|anachronic|gimm?zy|hustler|leila|mandy|jaxe|clancy|pengvin|wingvin|vcrr|foxhound|cointosser|oceandrive|minixs|sousa|whiskey|vibox|dilih|launcher|runners?$'
# And the ones of a copy that somebody or something put aside.
$PutAside = '(^|[-_. ])(backups?|bak|old|copy|rollback|staging|staged|caches?|temp|tmp|trash|archived?|quarantine|previous)([-_. (]|\d|$)'
# Folders beside or below the launcher's own that VISE can be in.
$Inside = @('mods', 'native', 'bin', 'engine', 'runtime', 'runtime\bin', 'Larp\bin', 'amd', 'vesper', 'LARPSLOP', 'target\release')

# ---------------------------------------------------------------- the screen

$Mark = @{ yes = [string][char]0x221A; here = [string][char]0x25BA; full = [string][char]0x2588; empty = [string][char]0x2591; line = [string][char]0x2500; dot = [string][char]0x00B7 }

function Say([string]$Text = '', [string]$Color = 'Gray') { Write-Host $Text -ForegroundColor $Color }
function Say-Good([string]$Text) { Write-Host "    $($Mark.yes) " -ForegroundColor Green -NoNewline; Say $Text }
function Say-Note([string]$Text) { Write-Host '    ! ' -ForegroundColor Yellow -NoNewline; Say $Text }

function Show-Title {
    try { $Host.UI.RawUI.WindowTitle = "$Name $Version" } catch { }
    if ($Windows -and -not [Console]::IsOutputRedirected) { try { Clear-Host } catch { } }
    $art = @(
        '#^^^ #  # #^^_ ^#^ # ^#^ #   #^^ #^^^|#^^# #   #  # #^^^'
        '^^^# #  # #^^_  #  #  #  #   #^  ^^^#|#^^^ #   #  # ^^^#'
        '^^^^ ^^^^ ^^^   ^  ^  ^  ^^^ ^^^ ^^^^|^    ^^^ ^^^^ ^^^^'
    )
    Say
    foreach ($row in $art) {
        $left, $right = $row.Replace('#', [string][char]0x2588).Replace('^', [string][char]0x2580).Replace('_', [string][char]0x2584).Split('|')
        Write-Host "  $left" -ForegroundColor Cyan -NoNewline
        Write-Host "   $right" -ForegroundColor Yellow
    }
    $what = if ($Uninstall) { 'Uninstaller' } else { 'Installer' }
    Say "  $what $($Mark.dot) version $Version $($Mark.dot) for GTA VI with VISE" 'DarkGray'
}

$script:Step = 0
function Show-Step([string]$Text) {
    $script:Step++
    $steps = if ($Uninstall) { 3 } else { 4 }
    Say
    Write-Host "  $($script:Step)/$steps " -ForegroundColor Yellow -NoNewline
    Write-Host $Text -ForegroundColor White -NoNewline
    Write-Host " $($Mark.line * [Math]::Max(3, 62 - $Text.Length))" -ForegroundColor DarkGray
}

function Show-Progress([int]$Percent) {
    if ([Console]::IsOutputRedirected) { return }
    $done = [int]($Percent * 0.4)
    Write-Host "`r    " -NoNewline
    Write-Host ($Mark.full * $done) -ForegroundColor Cyan -NoNewline
    Write-Host ($Mark.empty * (40 - $done)) -ForegroundColor DarkGray -NoNewline
    Write-Host (' {0,3}%' -f $Percent) -NoNewline
    if ($Percent -ge 100) { Write-Host ("`r" + ' ' * 52 + "`r") -NoNewline }
}

function Stop-Here([string]$Text) { Say; Write-Host '  X ' -ForegroundColor Red -NoNewline; Say $Text 'Yellow'; exit 1 }

function Ask([string]$Question) { Write-Host "    $Question " -ForegroundColor White -NoNewline; Read-Host }
function Confirm-Yes([string]$Question) { $Yes -or (Ask "$Question [Y/n]") -notmatch '^\s*n' }

function Offer-Vise {
    Say
    Say '    VISE is the mod loader that this mod needs (0.9.10 or later):' 'Gray'
    Say "    $ViseLink" 'Cyan'
    if ($Windows -and -not $Yes -and -not [Console]::IsInputRedirected -and (Confirm-Yes 'Open that page now?')) { try { Start-Process $ViseLink } catch { } }
}

# --------------------------------------------------------------- the search

function Test-File([string]$Path) { try { [IO.File]::Exists($Path) } catch { $false } }
function Test-Folder([string]$Path) { try { [IO.Directory]::Exists($Path) } catch { $false } }
function Join-All([string]$Base, [string]$More) { [IO.Path]::Combine($Base, $More.Replace('\', $Slash)) }

$script:Vises = New-Object 'Collections.Generic.List[string]'    # folders with vise_core.dll
$script:Games = New-Object 'Collections.Generic.List[string]'    # folders with a launcher
$script:Seen = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)

function Get-LauncherName([string]$Dir) {
    try { $names = @([IO.Directory]::GetFiles($Dir, '*.exe') | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($_) }) } catch { return }
    # Under Linux, PengVIn is a program without .exe.
    if (Test-File (Join-All $Dir 'pengvin')) { $names += 'pengvin' }
    foreach ($launcher in $Launchers) {
        foreach ($exe in $names) {
            if ($exe -notlike $launcher[0]) { continue }
            if (-not @($NotTheGame | Where-Object { $exe -like $_ })) { return $launcher[1] }
        }
    }
}

# Takes note of what is in one folder. True once VISE is in there.
function Add-Folder([string]$Dir) {
    try { $Dir = [IO.Path]::GetFullPath($Dir) } catch { return $false }
    if ($Dir.Length -gt 3) { $Dir = $Dir.TrimEnd('\', '/') }
    if (-not $script:Seen.Add($Dir)) { return $script:Vises.Contains($Dir) }
    if (Test-File (Join-All $Dir 'vise_core.dll')) { $script:Vises.Add($Dir); return $true }
    if (Get-LauncherName $Dir) { $script:Games.Add($Dir) }
    $false
}

# A folder or a file in it that somebody named, and the places next to it.
function Add-Place([string]$Path) {
    if (-not $Path) { return }
    $Path = $Path.Trim().Trim('"', "'")
    if (Test-File $Path) { $Path = [IO.Path]::GetDirectoryName($Path) }
    if (-not (Test-Folder $Path)) { return }
    $null = Add-Folder $Path
    foreach ($sub in $Inside) { $at = Join-All $Path $sub; if (Test-Folder $at) { $null = Add-Folder $at } }
}

$Skip = New-Object 'Collections.Generic.HashSet[string]' ([StringComparer]::OrdinalIgnoreCase)
foreach ($dir in 'Windows', 'WinSxS', 'WindowsApps', 'System Volume Information', 'Recovery', 'PerfLogs', 'MSOCache', 'ProgramData', 'Packages',
    'node_modules', 'Microsoft', 'NVIDIA', 'Google', 'Mozilla', 'Temp', 'cache', 'cache-next', 'steamapps', 'WpSystem', 'XboxGames',
    'plugins', 'scripts', 'stream', 'licenses', 'shaders', 'locales', 'crates', 'third-party', '__pycache__', 'proc', 'sys', 'dev', 'snap', 'dosdevices') { $null = $Skip.Add($dir) }

$script:Looked = 0
$script:Drawn = [Diagnostics.Stopwatch]::StartNew()
function Show-Looking([switch]$Done) {
    if ([Console]::IsOutputRedirected) { return }
    if ($Done) { Write-Host ("`r" + ' ' * 60 + "`r") -NoNewline } elseif ($script:Drawn.ElapsedMilliseconds -gt 150) {
        Write-Host "`r    Looked into $($script:Looked) folders, found $($script:Vises.Count)..." -ForegroundColor DarkGray -NoNewline
        $script:Drawn.Restart()
    }
}

# Goes through the folders below some others, the near ones first, until it's
# through or out of time.
function Search-Below([string[]]$Roots, [int]$Depth, [double]$Seconds, [switch]$Copies) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $next = New-Object 'Collections.Generic.Queue[object]'
    foreach ($root in $Roots) { if ($root -and (Test-Folder $root)) { $next.Enqueue(@($root, 0)) } }
    while ($next.Count -and $clock.Elapsed.TotalSeconds -lt $Seconds) {
        $dir, $level = $next.Dequeue()
        # One copy of VISE doesn't hide another: Tequila has one in mods and one in native.
        $null = Add-Folder $dir
        $script:Looked++
        Show-Looking
        if ($level -ge $Depth) { continue }
        try { $below = [IO.Directory]::GetDirectories($dir) } catch { continue }
        foreach ($sub in $below) {
            $leaf = [IO.Path]::GetFileName($sub)
            if ($leaf.StartsWith('.') -or $leaf.StartsWith('$') -or $Skip.Contains($leaf) -or (-not $Copies -and $leaf -match $PutAside)) { continue }
            try { if ([IO.File]::GetAttributes($sub) -band [IO.FileAttributes]::ReparsePoint) { continue } } catch { continue }
            $next.Enqueue(@($sub, ($level + 1)))
        }
    }
    $next.Count -eq 0
}

# The launchers write down where they put things. Whatever looks like a path in
# their settings is worth a look.
function Read-LauncherSettings {
    foreach ($base in $env:APPDATA, $env:LOCALAPPDATA) {
        if (-not $base -or -not (Test-Folder $base)) { continue }
        foreach ($dir in [IO.Directory]::GetDirectories($base)) {
            $leaf = [IO.Path]::GetFileName($dir).ToLowerInvariant()
            if ($leaf -notmatch 'vodka|tequila|darner|suspect|larp|victory|bogdy|vesper|launcher|vise|ignition|xsemu|anachronic|gimz|hustler|leila|mandy|jaxe|clancy|pengvin|wingvin') { continue }
            foreach ($at in $dir, (Join-All $dir 'launcher')) {
                if (-not (Test-Folder $at)) { continue }
                try { $files = [IO.Directory]::GetFiles($at) } catch { continue }
                foreach ($file in $files) {
                    if ($file -notmatch '\.(json|toml|ini|txt|cfg)$' -or (New-Object IO.FileInfo $file).Length -gt 1MB) { continue }
                    try { $text = [IO.File]::ReadAllText($file).Replace('\\', '\') } catch { continue }
                    foreach ($match in @([regex]::Matches($text, '[A-Za-z]:[\\/][^"''<>|?*\r\n]{2,240}') | Select-Object -First 60)) { Add-Place $match.Value.TrimEnd(' ', ',', ';') }
                }
            }
        }
    }
}

function Read-Shortcuts {
    if (-not $Windows) { return }
    try { $shell = New-Object -ComObject WScript.Shell } catch { return }
    $dirs = @('Desktop', 'CommonDesktopDirectory', 'Programs', 'CommonPrograms') | ForEach-Object { [Environment]::GetFolderPath($_) } | Where-Object { $_ }
    foreach ($link in @(Get-ChildItem -LiteralPath $dirs -Filter *.lnk -Recurse -File -ErrorAction SilentlyContinue | Select-Object -First 400)) {
        try { $target = $shell.CreateShortcut($link.FullName).TargetPath } catch { continue }
        if ($target -match '\.exe$' -and (Test-File $target) -and (Get-LauncherName ([IO.Path]::GetDirectoryName($target)))) { Add-Place $target }
    }
}

# A program of a launcher that is open says where it is.
function Read-Running {
    foreach ($process in Get-Process) {
        $program = $process.Name
        if (-not @($Launchers | Where-Object { $program -like $_[0] })) { continue }
        try { $path = $process.Path } catch { continue }
        if ($path -and (Get-LauncherName ([IO.Path]::GetDirectoryName($path)))) { Add-Place $path }
    }
}

function Get-Drives { @(try { [IO.DriveInfo]::GetDrives() | Where-Object { $_.DriveType -eq 'Fixed' -and $_.IsReady } | ForEach-Object { $_.RootDirectory.FullName } } catch { }) }
function Get-Mine {
    $env:LOCALAPPDATA, $env:APPDATA
    if ($env:LOCALAPPDATA) { Join-All $env:LOCALAPPDATA 'Programs' }
    if ($env:USERPROFILE) { foreach ($sub in 'Desktop', 'Downloads', 'Documents', 'Games') { Join-All $env:USERPROFILE $sub } }
}

# The places where launchers usually are. Takes a few seconds.
function Find-Quick {
    Read-LauncherSettings
    # The folders around this one, in case it was unpacked in there.
    $dir = Split-Path -Parent $PSScriptRoot
    for ($i = 0; $i -lt 3 -and $dir; $i++) { $dir = Split-Path -Parent $dir; if ($dir) { Add-Place $dir } }
    Read-Running
    Read-Shortcuts
    # Where a launcher was found there's often another one next to it.
    $near = @($script:Vises + $script:Games | ForEach-Object { Split-Path -Parent $_ } | Where-Object { $_ -and $_.Length -gt 3 } | Select-Object -Unique)
    $null = Search-Below $near 2 2
    # By name: straight on the drives, in folders for games, and in the ones of this user.
    $roots = @(if ($Windows) { Get-Drives })
    $rooms = @(foreach ($root in $roots) { foreach ($sub in 'Games', 'Game', 'Gaming', 'Program Files', 'Program Files (x86)') { Join-All $root $sub } })
    $likely = @(foreach ($room in @($roots) + $rooms + @(Get-Mine)) {
        if (-not $room -or -not (Test-Folder $room)) { continue }
        try { [IO.Directory]::GetDirectories($room) | Where-Object { [IO.Path]::GetFileName($_) -match $Likely } } catch { }
    })
    $null = Search-Below $likely 4 4
    Show-Looking -Done
}

# Everything, as far as there's time.
function Find-All {
    # What was passed over before counts now.
    $script:Seen.Clear()
    foreach ($vise in $script:Vises) { $null = $script:Seen.Add($vise) }
    $script:Games.Clear()
    $through = Search-Below @(Get-Mine) 4 12 -Copies
    if ($Windows) { $through = (Search-Below @(Get-Drives) 4 20 -Copies) -and $through }
    Show-Looking -Done
    if (-not $through) { Say '    There are too many folders here to look into all of them.' 'DarkGray' }
}

# What to call the place VISE is in, and what is there already.
function Get-Place([string]$Vise) {
    $dir = $Vise
    $game = $Vise
    $label = $null
    for ($i = 0; $i -lt 3 -and $dir -and -not $label; $i++) { $label = Get-LauncherName $dir; $game = $dir; $dir = Split-Path -Parent $dir }
    # The program in "native" belongs to the launcher around it, whatever its name is.
    if ((Split-Path -Leaf $Vise) -eq 'native') { $up = Split-Path -Parent $Vise; $name = Get-LauncherName $up; if ($name) { $label = $name; $game = $up } }
    $known = [bool]$label
    if (-not $label) { $label = 'VISE'; $game = $Vise }
    $plugins = Join-All $Vise 'plugins'
    $ini = Join-All $Vise 'vise.ini'
    if ((Test-File $ini) -and [IO.File]::ReadAllText($ini) -match '(?m)^\s*plugins_dir\s*=\s*([^;#\r\n]+)') { $plugins = [IO.Path]::GetFullPath((Join-All $Vise $Matches[1].Trim().Trim('"'))) }
    $has = $null
    if (Test-File (Join-All $plugins $Asi)) {
        $has = 'yes'
        try {
            $log = Join-All $plugins $Logs[0]
            if ((Test-File $log) -and @([IO.File]::ReadLines($log) | Select-Object -First 1)[0] -match 'Subtitles Plus (\d+\.\d+\.\d+)') { $has = $Matches[1] }
        } catch { }
    }
    # VISE and the mod write these each time the game runs.
    $played = [DateTime]::MinValue
    foreach ($log in (Join-All $Vise 'vise.log'), (Join-All $game 'vise.log'), (Join-All $plugins $Logs[0])) {
        if (Test-File $log) { $at = [IO.File]::GetLastWriteTime($log); if ($at -gt $played) { $played = $at } }
    }
    [pscustomobject]@{ Label = $label; Known = $known; Vise = $Vise; Game = $game; Plugins = $plugins; Has = $has; Played = $played }
}

# The launchers, the one played last on top. Each can have VISE in more than one
# folder. "Copy" marks the ones that are most likely a backup or a download.
function Get-Entries {
    $places = @($script:Vises | Select-Object -Unique | ForEach-Object { Get-Place $_ })
    $entries = @(foreach ($group in $places | Group-Object Game) {
        $all = @($group.Group | Sort-Object Vise)
        $has = @($all | ForEach-Object { $_.Has } | Where-Object { $_ } | Sort-Object)
        [pscustomobject]@{
            Label = $all[0].Label; Known = $all[0].Known; Game = $all[0].Game; Places = $all
            Has = $(if ($has) { $has[0] }); Played = @($all | ForEach-Object { $_.Played } | Sort-Object)[-1]; Copy = $false
        }
    })
    $aside = @($env:LOCALAPPDATA, $env:APPDATA, $(if ($env:USERPROFILE) { Join-All $env:USERPROFILE 'Downloads' }) | Where-Object { $_ } | ForEach-Object { $_.TrimEnd('\', '/') + $Slash })
    foreach ($entry in $entries) { $entry.Copy = -not $entry.Known -or [bool]@($entry.Places[0].Vise.Split([char[]]'\/') | Where-Object { $_ -match $PutAside }) }
    # Launchers do live in AppData or Downloads, but then it's the only one of its kind, or the one that is played.
    foreach ($kind in $entries | Where-Object { -not $_.Copy } | Group-Object Label) {
        $best = @($kind.Group | Sort-Object Played -Descending)[0]
        $firm = @($kind.Group | Where-Object { $game = $_.Game + $Slash; -not @($aside | Where-Object { $game.StartsWith($_, 'OrdinalIgnoreCase') }) })
        if ($firm -and $best.Played -eq [DateTime]::MinValue) { $best = $firm[0] }
        foreach ($entry in $kind.Group) { $entry.Copy = $entry -ne $best -and $firm -notcontains $entry }
    }
    # Better all of them than none.
    if ($entries -and -not @($entries | Where-Object { -not $_.Copy })) { foreach ($entry in $entries) { $entry.Copy = $false } }
    @($entries | Sort-Object @{ Expression = 'Played'; Descending = $true }, Label, Game)
}

function Get-When([DateTime]$Then) {
    if ($Then -eq [DateTime]::MinValue) { return '' }
    $days = ([DateTime]::Today - $Then.Date).Days
    if ($days -le 0) { 'played today' } elseif ($days -eq 1) { 'played yesterday' } elseif ($days -lt 60) { "played $days days ago" } else { "played $($Then.ToString('yyyy-MM-dd'))" }
}

function Get-State([object]$Entry) {
    if (-not $Entry.Has) { return '' }
    if ($Uninstall) { return "$Name$(if ($Entry.Has -ne 'yes') { " $($Entry.Has)" })" }
    if ($Entry.Has -eq 'yes') { 'installed' } elseif ($Entry.Has -eq $Version) { "$Version is installed" } else { "update $($Entry.Has) to $Version" }
}

function Write-Entry([object]$Entry, [int]$Number, [string]$Lead, [string]$Color, [int]$Width) {
    $when, $state = (Get-When $Entry.Played), (Get-State $Entry)
    $used = $Lead.Length + 4 + $Entry.Label.Length + 2 + $when.Length + 2 + $state.Length
    Write-Host $Lead -ForegroundColor $Color -NoNewline
    Write-Host ('{0,2}  ' -f $Number) -ForegroundColor Yellow -NoNewline
    Write-Host "$($Entry.Label)  " -ForegroundColor White -NoNewline
    Write-Host "$when  " -ForegroundColor DarkGray -NoNewline
    Write-Host ($state + ' ' * [Math]::Max(0, $Width - $used)) -ForegroundColor Green
    $path = $Entry.Game
    $room = $Width - $Lead.Length - 4
    if ($Width -and $path.Length -gt $room) { $path = $path.Substring(0, 12) + '...' + $path.Substring($path.Length - $room + 15) }
    Say (' ' * ($Lead.Length + 4) + $path + ' ' * [Math]::Max(0, $room - $path.Length)) 'DarkGray'
}

# The list to go through with the arrow keys. Gives back the chosen ones, or a
# letter for something else.
function Read-Choice([object[]]$Entries, [string]$Verb, [string[]]$Keys) {
    $width = [Math]::Min([Console]::WindowWidth - 1, 100)
    $ticked = New-Object 'Collections.Generic.HashSet[int]'
    if (-not $Uninstall) { for ($i = 0; $i -lt $Entries.Count; $i++) { if ($i -eq 0 -or ($Entries[$i].Has -and -not $Entries[$i].Copy)) { $null = $ticked.Add($i) } } }
    $here = 0
    $first = $true
    $rows = $Entries.Count * 2 + 3
    try { [Console]::CursorVisible = $false } catch { }
    try {
        while ($true) {
            if (-not $first) { [Console]::SetCursorPosition(0, [Console]::CursorTop - $rows) }
            $first = $false
            for ($i = 0; $i -lt $Entries.Count; $i++) {
                $lead = '  ' + $(if ($i -eq $here) { $Mark.here } else { ' ' }) + $(if ($ticked.Contains($i)) { ' [x]' } else { ' [ ]' })
                Write-Entry $Entries[$i] ($i + 1) $lead $(if ($i -eq $here) { 'Cyan' } else { 'Gray' }) $width
            }
            Say
            foreach ($help in "Up/Down  move   Space  tick   Enter  $Verb   Esc  quit", ($Keys -join '   ')) { Say "    $help".PadRight($width).Substring(0, $width) 'Cyan' }
            $key = [Console]::ReadKey($true)
            switch ($key.Key) {
                'UpArrow' { $here = ($here + $Entries.Count - 1) % $Entries.Count; break }
                'DownArrow' { $here = ($here + 1) % $Entries.Count; break }
                'Spacebar' { if (-not $ticked.Remove($here)) { $null = $ticked.Add($here) }; break }
                'Enter' {
                    if (-not $ticked.Count) { $null = $ticked.Add($here) }
                    return @(0..($Entries.Count - 1) | Where-Object { $ticked.Contains($_) } | ForEach-Object { $Entries[$_] })
                }
                'Escape' { return 'q' }
                default {
                    $letter = ([string]$key.KeyChar).ToLowerInvariant()
                    if ($letter -match '[1-9]' -and [int]$letter -le $Entries.Count) { $here = [int]$letter - 1; if (-not $ticked.Remove($here)) { $null = $ticked.Add($here) } }
                    elseif ($letter -match '^[a-z]$' -and @($Keys | Where-Object { $_.ToLowerInvariant().StartsWith($letter) })) { return $letter }
                }
            }
        }
    } finally { try { [Console]::CursorVisible = $true } catch { } }
}

function Show-Without {
    # A launcher that VISE isn't in, neither beside its program nor below it.
    $prefix = @($script:Vises | ForEach-Object { $_ + $Slash })
    $without = @($script:Games | Where-Object { $_ -notmatch '[\\/]Downloads[\\/]' } | Where-Object { $game = $_ + $Slash
        -not @($prefix | Where-Object { $_.StartsWith($game, 'OrdinalIgnoreCase') -or $game.StartsWith($_, 'OrdinalIgnoreCase') }) } | Select-Object -Unique -First 5)
    if (-not $without) { return }
    Say
    Say '    Without VISE, so this mod can''t run there yet:' 'DarkGray'
    foreach ($game in $without) { Say "        $(Get-LauncherName $game)  $game" 'DarkGray' }
}

function Read-Folder {
    Say
    Say '    Drag the folder of your launcher into this window, the one with its .exe,' 'Gray'
    $typed = Ask 'and press Enter:'
    if (-not $typed) { Stop-Here 'Nothing was changed.' }
    $typed
}

function Use-Folder([string]$Path) {
    $script:Vises.Clear(); $script:Seen.Clear(); $script:Games.Clear()
    Add-Place $Path
    if (-not $script:Vises.Count -and (Test-Folder $Path.Trim().Trim('"'))) { $null = Search-Below @($Path.Trim().Trim('"')) 4 10 -Copies; Show-Looking -Done }
    if (-not $script:Vises.Count) { Say; Say-Note "There is no VISE in $Path"; Offer-Vise; Stop-Here 'Install VISE there first, then start this again. Nothing was changed.' }
    @(Get-Entries)
}

function Limit-Entries([object[]]$Entries) { if ($Uninstall) { @($Entries | Where-Object { $_ -and $_.Has }) } else { @($Entries | Where-Object { $_ }) } }

# The places to work on.
function Select-Places {
    $everywhere = [bool]$Everywhere
    if ($Folder) { $entries = @(Limit-Entries (Use-Folder $Folder)) } else {
        Find-Quick
        $entries = @(Limit-Entries (Get-Entries))
        if ($everywhere -or -not $entries) {
            Say '    Looking through all drives, this takes up to half a minute...' 'DarkGray'
            Find-All
            $everywhere = $true
            $entries = @(Limit-Entries (Get-Entries))
        }
    }
    if (-not $entries) {
        if ($Uninstall) { Say-Note "$Name isn't in any of the places I know." } else {
            Say-Note 'I can''t find VISE on this computer.'
            Show-Without
            Offer-Vise
        }
        if ($Yes) { Stop-Here 'Nothing was changed.' }
        $entries = @(Limit-Entries (Use-Folder (Read-Folder)))
        if (-not $entries) { Stop-Here "$Name isn't in there. Nothing was changed." }
        $Folder = 'typed'
    }
    $verb = if ($Uninstall) { 'uninstall' } else { 'install' }
    $copies = $again = $false
    $keyboard = -not [Console]::IsInputRedirected -and -not [Console]::IsOutputRedirected
    while ($true) {
        $main = @($entries | Where-Object { -not $_.Copy })
        $more = @($entries | Where-Object { $_.Copy })
        if (-not $main) { $main, $more = $more, @() }
        $list = @(if ($copies) { $main + $more } else { $main })
        if ($All) { return $main | ForEach-Object { $_.Places } }
        Say
        $keys = @('A  all')
        if ($more -and -not $copies) { $keys += 'M  copies' }
        if (-not $everywhere -and -not $Folder) { $keys += 'S  search everywhere' }
        $keys += 'F  other folder'
        $hidden = if ($more -and -not $copies) { "    Not shown: $($more.Count) other $(if ($more.Count -eq 1) { 'copy' } else { 'copies' }) of VISE, most likely backups or downloads." }
        if ($keyboard -and -not $Yes -and $list.Count * 2 + 7 -lt [Console]::WindowHeight) {
            if (-not $Uninstall) { Show-Without }
            if ($hidden) { Say $hidden 'DarkGray' }
            Say
            $answer = Read-Choice $list $verb $keys
            if ($answer -isnot [string]) { return $answer | ForEach-Object { $_.Places } }
        } else {
            if (-not $again) {
                for ($i = 0; $i -lt $list.Count; $i++) { Write-Entry $list[$i] ($i + 1) '  ' 'Gray' 0 }
                if ($hidden) { Say; Say $hidden 'DarkGray' }
                if (-not $Uninstall) { Show-Without }
                Say
            }
            if ($Yes -and $list.Count -eq 1) { return $list[0].Places }
            if ($Yes) { Stop-Here 'There is more than one launcher. Say which one with -Folder, or -All for all of them.' }
            $answer = (Ask "Which to $($verb)? A number, several (1,2), $(@($keys | ForEach-Object { $_ -replace '  ', ' for ' }) -join ', '):").Trim().ToLowerInvariant()
        }
        if (-not $answer -or $answer[0] -eq 'q') { Stop-Here 'Nothing was changed.' }
        $numbers = @([regex]::Matches($answer, '\d{1,3}') | ForEach-Object { [int]$_.Value } | Select-Object -Unique)
        if ($numbers -and -not @($numbers | Where-Object { $_ -lt 1 -or $_ -gt $list.Count })) { return $numbers | ForEach-Object { $list[$_ - 1].Places } }
        switch ($answer[0]) {
            'a' { return $list | ForEach-Object { $_.Places } }
            'm' { $copies = $true; $again = $false }
            's' {
                Say
                Say '    Looking through all drives, this takes up to half a minute...' 'DarkGray'
                Find-All
                $everywhere = $true
                $again = $false
                $entries = @(Limit-Entries (Get-Entries))
            }
            'f' {
                $Folder = Read-Folder
                $entries = @(Limit-Entries (Use-Folder $Folder))
                if (-not $entries) { Stop-Here "$Name isn't in there. Nothing was changed." }
                return $entries | ForEach-Object { $_.Places }
            }
            default { Say-Note 'That isn''t one of them.'; $again = $true }
        }
    }
}

# ----------------------------------------------------------------- the work

function Test-Closed([object[]]$Places) {
    foreach ($place in $Places) {
        $root = $place.Game + $Slash
        $running = @(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root, 'OrdinalIgnoreCase') -and $_.Name -notlike '*launcher*' })
        if ($running) { Stop-Here "The game is running ($($running[0].Name)). Close it, then start this again." }
    }
    Say-Good 'The game is closed'
}

function Test-Settings([object]$Place) { [bool]@($Settings | Where-Object { Test-File (Join-All $Place.Plugins $_) }) }

# Moves a mod into the .disabled folder next to it, where nothing loads it.
function Disable-Mod([string]$Path) {
    $off = Join-Path (Split-Path -Parent $Path) '.disabled'
    New-Item -ItemType Directory -Force -Path $off | Out-Null
    $to = Join-Path $off (Split-Path -Leaf $Path)
    for ($n = 2; Test-Path -LiteralPath $to; $n++) { $to = Join-Path $off "$(Split-Path -Leaf $Path).$n" }
    Move-Item -LiteralPath $Path -Destination $to
    Say-Good "Moved to $to"
}

function Test-Clashes([object]$Place) {
    foreach ($dir in @($Place.Plugins, (Join-All $Place.Game 'mods')) | Select-Object -Unique) {
        foreach ($clash in $Clashes) {
            $at = Join-All $dir $clash
            if (-not (Test-File $at)) { continue }
            Say-Note "$clash does the same job, so the two can't run together."
            Say "      $at" 'DarkGray'
            if (Confirm-Yes 'Switch it off?') { Disable-Mod $at } else { Stop-Here 'Nothing was installed.' }
        }
    }
}

function Install-To([object]$Place, [object[]]$Files) {
    $size = ($Files | Measure-Object Length -Sum).Sum
    $done = 0
    foreach ($file in $Files) {
        $to = Join-All $Place.Plugins $file.Path
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $to) | Out-Null
        Copy-Item -LiteralPath (Join-All $Package $file.Path) -Destination $to -Force
        if ($Windows) { Unblock-File -LiteralPath $to }
        if ((New-Object IO.FileInfo $to).Length -ne $file.Length) { Stop-Here "$to didn't arrive whole. Is the drive full?" }
        $done += $file.Length
        Show-Progress ([int](100 * $done / $size))
    }
    Say-Good "$($Place.Label)"
    Say "      $($Place.Plugins)" 'DarkGray'
}

function Uninstall-From([object]$Place, [object[]]$Files, [bool]$Keep) {
    foreach ($file in $Files) { $at = Join-All $Place.Plugins $file.Path; if (Test-File $at) { Remove-Item -LiteralPath $at -Force } }
    if (-not $Keep) { foreach ($own in $Settings + $Logs) { $at = Join-All $Place.Plugins $own; if (Test-File $at) { Remove-Item -LiteralPath $at -Force } } }
    # The folders that are empty now, the deepest first.
    $ours = Join-All $Place.Plugins $Data
    if (Test-Folder $ours) {
        @(Get-ChildItem -LiteralPath $ours -Recurse -Directory | ForEach-Object { $_.FullName }) + $ours | Sort-Object Length -Descending |
            Where-Object { -not (Get-ChildItem -LiteralPath $_ -Force) } | ForEach-Object { Remove-Item -LiteralPath $_ }
    }
    Say-Good "$($Place.Label)"
    Say "      $($Place.Plugins)" 'DarkGray'
}

try {
    Show-Title
    if (-not (Test-Folder $Package)) { Stop-Here 'The plugins folder is missing. Unpack the whole zip first, then start this again.' }
    $files = @(Get-ChildItem -LiteralPath $Package -Recurse -File | ForEach-Object { [pscustomobject]@{ Path = $_.FullName.Substring($Package.Length + 1); Length = $_.Length } })

    Show-Step 'Looking for your launcher and VISE'
    $places = @(Select-Places)

    if ($Uninstall) {
        Show-Step 'Checking'
        Test-Closed $places
        $own = @($places | Where-Object { Test-Settings $_ })
        $keep = -not $own -or (Confirm-Yes 'Keep your settings, in case you come back?')
        Show-Step "Taking $Name out"
        foreach ($place in $places) { Uninstall-From $place $files $keep }
        Say
        Say "  $Name is uninstalled." 'Green'
        exit 0
    }

    Show-Step 'Checking'
    Test-Closed $places
    foreach ($place in $places) { Test-Clashes $place }
    Say-Good 'No other mod is in the way'
    if (@($places | Where-Object { Test-Settings $_ })) { Say-Good 'Your settings stay as they are' }

    Show-Step "Copying $Name"
    foreach ($place in $places) { Install-To $place $files }

    Show-Step 'Done'
    Say "    $Name $Version is installed." 'Green'
    Say
    Write-Host '    In the game  ' -ForegroundColor White -NoNewline; Say 'set Subtitles to On in its settings'
    Write-Host '    Mod options  ' -ForegroundColor White -NoNewline; Say 'F4 or Insert > Extensions & Custom Menus > Subtitles Plus'
    Write-Host '    Help         ' -ForegroundColor White -NoNewline; Say 'https://github.com/nemojinn/subtitles-plus/issues' 'Cyan'
} catch {
    Stop-Here "It didn't work: $($_.Exception.Message)"
}
