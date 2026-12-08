# contexture machine installer (Windows PowerShell 5.1 and later): places the native ctx.exe for
# this platform on the PATH from the release's bare binary assets, its checksum checked, then
# hands the old workspace flags to ctx init; it never writes a workspace its caller did not ask
# it to initialize. The Windows twin of install.sh: the one line form is
#   irm https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.ps1 | iex
# and both spellings parse: the PowerShell single dash camel case (-BinDir, -NonInteractive)
# and install.sh's double dash (-bin-dir, --non-interactive).
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
try {
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
} catch {
  # an older host without Tls12 keeps its own default
}

# the source repository the version free assets live under, overridable for a mirror, an offline
# run, and the hosted proof (a file:// URL reads through the same download path)
$RepoUrl = if ($env:CTX_INSTALL_REPO_URL) { $env:CTX_INSTALL_REPO_URL } else { 'https://github.com/ahmetegesel/contexture' }
$ShippedTriples = 'x86_64-pc-windows-msvc, aarch64-pc-windows-msvc'

# a script piped into Invoke-Expression has no path; only a file run can answer a refusal with
# an exit code, so the interactive one liner stops in place with the error instead of closing
# the window it runs in
$RunAsFile = -not [string]::IsNullOrEmpty($PSCommandPath)

function Stop-Install {
  param([int]$Code, [string]$Message)
  if ($script:RunAsFile) {
    [Console]::Error.WriteLine("install.ps1: $Message")
    exit $Code
  }
  throw "install.ps1: $Message"
}

function Show-Usage {
  @'
usage: install.ps1 [options]

The contexture machine installer (Windows PowerShell 5.1 and later). It places the
native ctx.exe for this platform on the user PATH, checked against the release's
SHA256SUMS. Run it once per machine; run ctx init once per workspace.

the one line form:
  irm https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.ps1 | iex
with options (a script piped into iex takes none):
  & ([scriptblock]::Create((irm https://raw.githubusercontent.com/ahmetegesel/contexture/main/install.ps1))) -NonInteractive -Extensions none

options:
  -BinDir <path>         Install ctx here (default: $HOME\.local\bin)
  -From <folder>         Install offline from a local assets folder holding
                         contexture-<triple>.exe and SHA256SUMS
  -Tag <tag>             Download the assets of this Release tag instead of
                         releases/latest: vX.Y.Z-windows (or -windows.N) for
                         the Windows Release, or vX.Y.Z for the unix one,
                         whose asset this reads. Refused together with -From
  -NonInteractive        Forwarded to ctx init: never prompt
  -Extensions <list>     Forwarded to ctx init: comma-separated local catalog extension
                         names, or none. The Windows menu lists the local
                         .contexture\catalog folder only, and the shipped shell
                         extensions are out of scope on Windows
  --plugins <list>       The old name for -Extensions, forwarded to ctx init
  -Dir <path>            Forwarded to ctx init: target workspace directory (default .)
  -DryRun                Forwarded to ctx init: print the workspace plan and write no
                         workspace file; the machine placement still lands
  -Help, -h, -?          Print this usage message and exit

ctx init runs on Windows. When one of the workspace flags above is present, ctx init
runs after placement with that flag set, so the published one line prompts still end
in an initialized workspace: the loader, the drawer and its configuration, the LF
block, and the runtime anchor as one runtime.exe copy with the seven storage and data
entries as hard links (plain copies on a volume without hard links). A shell-era
drawer is pointed at ctx migrate instead. Without one of the flags, only ctx.exe is
placed; run ctx init in a workspace after.

shipped Windows platforms: x86_64-pc-windows-msvc, aarch64-pc-windows-msvc. A machine
of another architecture, or a host that is not Windows, refuses before any write. Set
CTX_PLATFORM to one of the two triples to override the architecture pick (an x64
PowerShell under emulation on an arm64 host); a value outside the two refuses before
any write. A checksum mismatch or a missing asset refuses before ctx.exe is placed.
'@
}

$NonInteractive = $false
$WorkspaceFlagGiven = $false
$ExtensionsGiven = $false
$ExtensionsFlag = ''
$ExtensionsValue = ''
$DirGiven = $false
$DirValue = ''
$DryRun = $false
$FromGiven = $false
$FromValue = ''
$BinGiven = $false
$BinValue = ''
$TagGiven = $false
$TagValue = ''

# one option token in the install.sh spelling (--name=value) or the PowerShell spelling
# (-Name value): the name lowercased with its hyphens removed, so -BinDir and --bin-dir meet
# at bindir, and the inline value when the token carries one
function Split-Option {
  param([string]$Token)
  if ($Token -match '^--?([A-Za-z][A-Za-z-]*)([=:])(.*)$') {
    return @(($matches[1].ToLowerInvariant() -replace '-', ''), $matches[3])
  }
  if ($Token -match '^--?([A-Za-z][A-Za-z-]*)$') {
    return @(($matches[1].ToLowerInvariant() -replace '-', ''), $null)
  }
  return $null
}

$i = 0
while ($i -lt $args.Count) {
  $token = [string]$args[$i]
  if ($token -eq '-?' -or $token -eq '/?') {
    Show-Usage
    return
  }
  $opt = Split-Option $token
  if ($null -eq $opt) {
    Stop-Install 1 "unexpected argument: $token (run with -Help for usage)"
  }
  $name = $opt[0]
  $inline = $opt[1]
  switch ($name) {
    'help' { Show-Usage; return }
    'h' { Show-Usage; return }
    'noninteractive' {
      if ($null -ne $inline) { Stop-Install 1 "-NonInteractive takes no value" }
      $NonInteractive = $true
      $WorkspaceFlagGiven = $true
    }
    'dryrun' {
      if ($null -ne $inline) { Stop-Install 1 "-DryRun takes no value" }
      $DryRun = $true
      $WorkspaceFlagGiven = $true
    }
    'extensions' {
      if ($null -eq $inline) {
        if ($i + 1 -ge $args.Count) { Stop-Install 1 "--extensions requires a value" }
        $i++
        $inline = [string]$args[$i]
      }
      $ExtensionsGiven = $true
      $WorkspaceFlagGiven = $true
      $ExtensionsFlag = '--extensions'
      $ExtensionsValue = $inline
    }
    'plugins' {
      if ($null -eq $inline) {
        if ($i + 1 -ge $args.Count) { Stop-Install 1 "--plugins requires a value" }
        $i++
        $inline = [string]$args[$i]
      }
      $ExtensionsGiven = $true
      $WorkspaceFlagGiven = $true
      $ExtensionsFlag = '--plugins'
      $ExtensionsValue = $inline
    }
    'dir' {
      if ($null -eq $inline) {
        if ($i + 1 -ge $args.Count) { Stop-Install 1 "--dir requires a value" }
        $i++
        $inline = [string]$args[$i]
      }
      $DirGiven = $true
      $WorkspaceFlagGiven = $true
      $DirValue = $inline
    }
    'from' {
      if ($null -eq $inline) {
        if ($i + 1 -ge $args.Count) { Stop-Install 1 "--from requires a value" }
        $i++
        $inline = [string]$args[$i]
      }
      $FromGiven = $true
      $FromValue = $inline
    }
    'bindir' {
      if ($null -eq $inline) {
        if ($i + 1 -ge $args.Count) { Stop-Install 1 "--bin-dir requires a value" }
        $i++
        $inline = [string]$args[$i]
      }
      $BinGiven = $true
      $BinValue = $inline
    }
    'tag' {
      if ($null -eq $inline) {
        if ($i + 1 -ge $args.Count) { Stop-Install 1 "--tag requires a value" }
        $i++
        $inline = [string]$args[$i]
      }
      $TagGiven = $true
      $TagValue = $inline
    }
    default {
      Stop-Install 1 "unknown option: $token (run with -Help for usage)"
    }
  }
  $i++
}

if ($FromGiven -and -not $FromValue) { Stop-Install 1 '--from requires a non-empty folder' }
if ($ExtensionsGiven -and -not $ExtensionsValue) { Stop-Install 1 "$ExtensionsFlag requires a non-empty value" }
if ($DirGiven -and -not $DirValue) { Stop-Install 1 '--dir requires a non-empty path' }
if ($TagGiven) {
  if (-not $TagValue) { Stop-Install 1 '--tag requires a non-empty tag' }
  if ($TagValue -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+(-windows(\.[0-9]+)?)?$') {
    Stop-Install 1 "--tag names no Release tag: $TagValue (the pair is vX.Y.Z and vX.Y.Z-windows, or -windows.N for a rebuild)"
  }
  if ($FromGiven) { Stop-Install 1 '--tag and --from name two sources; pass the flag for the one to read' }
}
$ReleasePath = if ($TagGiven) { "releases/download/$TagValue" } else { 'releases/latest/download' }

# the PowerShell installer is the Windows twin: on macOS and Linux install.sh is the machine
# installer, and a host that is not Windows refuses before any other read
$onWindows = $true
try {
  $onWindows = [System.Runtime.InteropServices.RuntimeInformation]::IsOSPlatform([System.Runtime.InteropServices.OSPlatform]::Windows)
} catch {
  $onWindows = ($env:OS -eq 'Windows_NT')
}
if (-not $onWindows) {
  Stop-Install 1 'install.ps1 is the Windows machine installer; on macOS or Linux run install.sh'
}

# the triple: CTX_PLATFORM first, checked against the two shipped Windows triples, else the OS's
# native architecture: the machine environment's PROCESSOR_ARCHITECTURE (an x64 PowerShell on an
# arm64 host reads AMD64 in the process environment and ARM64 from the machine, and .NET
# Framework's OSArchitecture can report the emulated X64 there), then the process's
# PROCESSOR_ARCHITEW6432, then OSArchitecture, then PROCESSOR_ARCHITECTURE
$triple = ''
if ($env:CTX_PLATFORM) {
  switch ($env:CTX_PLATFORM.ToLowerInvariant()) {
    'x86_64-pc-windows-msvc' { $triple = 'x86_64-pc-windows-msvc' }
    'aarch64-pc-windows-msvc' { $triple = 'aarch64-pc-windows-msvc' }
    default {
      Stop-Install 1 "CTX_PLATFORM names an unsupported platform: $($env:CTX_PLATFORM) (the shipped Windows platforms: $ShippedTriples)"
    }
  }
}
if (-not $triple) {
  $arch = ''
  $machineArch = [Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE', 'Machine')
  if ($machineArch) {
    $arch = $machineArch
  } elseif ($env:PROCESSOR_ARCHITEW6432) {
    $arch = $env:PROCESSOR_ARCHITEW6432
  } else {
    try {
      $arch = [string][System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    } catch {
      $arch = $env:PROCESSOR_ARCHITECTURE
    }
  }
  switch ($arch) {
    'Arm64' { $triple = 'aarch64-pc-windows-msvc' }
    'ARM64' { $triple = 'aarch64-pc-windows-msvc' }
    'X64' { $triple = 'x86_64-pc-windows-msvc' }
    'AMD64' { $triple = 'x86_64-pc-windows-msvc' }
    default {
      Stop-Install 1 "no ctx release ships for Windows $arch (the shipped Windows platforms: $ShippedTriples)"
    }
  }
}
$Asset = "contexture-$triple.exe"
$PlacedName = 'ctx.exe'

# the sum of one file, in lowercase hex; a tool failure answers nothing, so the caller names it
function Get-Sha256 {
  param([string]$Path)
  try {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
  } catch {
    return ''
  }
}

# Test-Sum answers nothing when the file matches SHA256SUMS and the refusal text otherwise:
# the line for the asset, its hash, and the file's own hash; a line may carry a star before the
# name (sha256sum's binary marker), which is trimmed
function Test-Sum {
  param([string]$File, [string]$SumsPath, [string]$Name, [string]$Where)
  $want = ''
  try {
    $lines = [System.IO.File]::ReadAllLines($SumsPath)
  } catch {
    return "cannot read SHA256SUMS ($Where)"
  }
  foreach ($line in $lines) {
    $trimmed = $line.Trim()
    if ($trimmed -eq '' -or $trimmed.StartsWith('#')) { continue }
    if ($trimmed -match '^\\?([0-9A-Fa-f]{64})[ \t]+\*?(.+)$') {
      $hash = $matches[1].ToLowerInvariant()
      $listed = $matches[2].Trim()
      if ($listed -ieq $Name) { $want = $hash; break }
    }
  }
  if (-not $want) { return "SHA256SUMS names no ${Name} ($Where)" }
  $got = Get-Sha256 $File
  if (-not $got) { return "cannot compute the sha256 of ${Name}" }
  if ($got -ne $want) { return "checksum mismatch for ${Name}: SHA256SUMS says $want, the download is $got" }
  return $null
}

function Remove-Staged {
  param([string]$Path)
  if ($Path -and (Test-Path -LiteralPath $Path)) {
    Remove-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue
  }
}

# the download reads http(s) and file:// URLs alike, so CTX_INSTALL_REPO_URL serves a mirror,
# an offline folder, and the hosted proof through the one path the release URL takes
function Get-RemoteFile {
  param([string]$Url, [string]$OutFile)
  $client = New-Object System.Net.WebClient
  try {
    $client.Headers.Add('User-Agent', 'contexture-installer')
    $client.DownloadFile($Url, $OutFile)
  } finally {
    $client.Dispose()
  }
}

# the --from source is read and checked before the bin folder is created: a missing asset, a
# missing SHA256SUMS, or a bad sum refuses before any write, as the platform checks above do
if ($FromGiven) {
  if (-not (Test-Path -LiteralPath $FromValue -PathType Container)) {
    Stop-Install 1 "--from must be a local assets folder, not an archive or file: $FromValue (it must hold the platform's bare ctx asset and SHA256SUMS)"
  }
  $fromDir = (Resolve-Path -LiteralPath $FromValue).ProviderPath
  $sumsFile = Join-Path $fromDir 'SHA256SUMS'
  if (-not (Test-Path -LiteralPath $sumsFile -PathType Leaf)) {
    Stop-Install 2 "the local assets folder has no SHA256SUMS: $fromDir"
  }
  $srcAsset = Join-Path $fromDir $Asset
  if (-not (Test-Path -LiteralPath $srcAsset -PathType Leaf)) {
    Stop-Install 2 "the local assets folder has no $Asset for ${triple}: $fromDir (it must hold the platform's bare ctx asset and SHA256SUMS)"
  }
  $problem = Test-Sum $srcAsset $sumsFile $Asset $fromDir
  if ($null -ne $problem) { Stop-Install 2 $problem }
}

if ($BinGiven) {
  if (-not $BinValue) { Stop-Install 1 '--bin-dir requires a non-empty path' }
  try {
    $binDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($BinValue)
  } catch {
    Stop-Install 1 "cannot resolve the bin folder ${BinValue}: $($_.Exception.Message)"
  }
} else {
  if (-not $HOME) { Stop-Install 2 'HOME is not set; pass -BinDir <folder>' }
  $binDir = Join-Path $HOME '.local\bin'
}

try {
  [System.IO.Directory]::CreateDirectory($binDir) | Out-Null
  $binDir = (Resolve-Path -LiteralPath $binDir).ProviderPath
} catch {
  Stop-Install 2 "cannot create the bin folder ${binDir}: $($_.Exception.Message)"
}
$probe = Join-Path $binDir ('.ctx.install.probe.' + $PID)
try {
  [System.IO.File]::WriteAllText($probe, '')
  Remove-Item -LiteralPath $probe -Force -ErrorAction Stop
} catch {
  Remove-Staged $probe
  Stop-Install 2 "the bin folder is not writable: $binDir"
}

# the staged binary sits beside its destination, so the final rename is one move on the same
# volume and a reader never meets a half written ctx.exe
$dest = Join-Path $binDir $PlacedName
$tmpAsset = Join-Path $binDir ('.ctx.install.' + $PID + '.exe')
$tmpSum = Join-Path $binDir ('.ctx.SHA256SUMS.' + $PID)

if ($FromGiven) {
  try {
    Copy-Item -LiteralPath $srcAsset -Destination $tmpAsset -Force -ErrorAction Stop
  } catch {
    Stop-Install 2 "cannot stage $Asset in ${binDir} (check its permissions and free space, then retry): $($_.Exception.Message)"
  }
} else {
  $assetUrl = "$RepoUrl/$ReleasePath/$Asset"
  $sumsUrl = "$RepoUrl/$ReleasePath/SHA256SUMS"
  try {
    Get-RemoteFile $assetUrl $tmpAsset
  } catch {
    Remove-Staged $tmpAsset
    Stop-Install 2 "failed to download $Asset for ${triple} from ${assetUrl}; the Windows assets ship in a vX.Y.Z-windows Release paired with the base release, so pass -Tag vX.Y.Z-windows, or -From <folder> with a local asset (the release has no such asset or the network failed)"
  }
  try {
    Get-RemoteFile $sumsUrl $tmpSum
  } catch {
    Remove-Staged $tmpSum
    Remove-Staged $tmpAsset
    Stop-Install 2 "failed to download SHA256SUMS from $sumsUrl"
  }
  $problem = Test-Sum $tmpAsset $tmpSum $Asset $assetUrl
  if ($null -ne $problem) {
    Remove-Staged $tmpSum
    Remove-Staged $tmpAsset
    Stop-Install 2 $problem
  }
  Remove-Staged $tmpSum
}

try {
  Move-Item -LiteralPath $tmpAsset -Destination $dest -Force -ErrorAction Stop
} catch {
  Remove-Staged $tmpAsset
  Stop-Install 2 "cannot place ctx at ${dest}: close every running ctx.exe, then retry (a running ctx.exe cannot be replaced, and the bin folder must be writable)"
}

Write-Host "Installed ctx for $triple at $dest"

# the PATH write is the user's, never the machine's: the bin folder joins the user PATH only
# when neither PATH already carries it, and the current process follows so a later call in the
# same session finds it; an existing terminal reads the old PATH until it is reopened
function Test-PathEntry {
  param([string]$Value, [string]$Dir)
  if ([string]::IsNullOrEmpty($Value)) { return $false }
  $want = $Dir.TrimEnd('\')
  foreach ($entry in ($Value -split ';')) {
    $candidate = $entry.Trim().Trim('"').TrimEnd('\')
    if ($candidate -and ($candidate -ieq $want)) { return $true }
  }
  return $false
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
if (Test-PathEntry $machinePath $binDir) {
  if (-not (Test-PathEntry $env:Path $binDir)) { $env:Path = "$binDir;$env:Path" }
  Write-Host 'ctx is on your PATH.'
} elseif (Test-PathEntry $userPath $binDir) {
  if (-not (Test-PathEntry $env:Path $binDir)) { $env:Path = "$binDir;$env:Path" }
  Write-Host 'ctx is on your PATH.'
} else {
  $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) { $binDir } else { $userPath.TrimEnd(';') + ';' + $binDir }
  try {
    [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    $env:Path = "$binDir;$env:Path"
    Write-Host "Added $binDir to your user PATH; open a new terminal to use ctx."
  } catch {
    Stop-Install 2 "ctx was installed at ${dest}, but the user PATH could not be updated: add ${binDir} by hand ($($_.Exception.Message))"
  }
}

if ($WorkspaceFlagGiven) {
  $initArgs = @('init')
  if ($NonInteractive) { $initArgs += '--non-interactive' }
  if ($ExtensionsGiven) { $initArgs += "$ExtensionsFlag=$ExtensionsValue" }
  if ($DirGiven) { $initArgs += "--dir=$DirValue" }
  if ($DryRun) { $initArgs += '--dry-run' }
  Write-Host 'Setting up the workspace with ctx init...'
  & $dest @initArgs
  $initRc = $LASTEXITCODE
  if ($initRc -ne 0) {
    Stop-Install $initRc "ctx was installed at ${dest}, but ctx init exited $initRc; the machine install stands."
  }
} else {
  Write-Host 'Next: run ctx init in a workspace to set it up.'
}
