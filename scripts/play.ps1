# Starts the title with the settings this fork is played with (README.md, "How to run it").
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -Output       the size the title renders to itself, e.g. -Output 1920x1080 (about 16 ms less card time)
# -SeriesS      the Series S profile (1080p, a softer picture, about 5 ms faster)
# -NoPorts      leaves renderer patches 1, 2, 5, 6 and 7 off (on by default unless -Safe)
# -NoNvidia     leaves out what is set for an NVIDIA card (the card picked by name, windows in its memory)
# -More         other settings: -More @{VICTORY_PANEL='1'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [ValidatePattern('^\d+x\d+$')][string]$Output,
    [switch]$SeriesS,
    [switch]$NoPorts,
    [switch]$NoNvidia,
    [hashtable]$More = @{}
)
$settings = @{
    VICTORY_TEXTURE_NO_WAIT = '1'; VICTORY_RELAY = '2'; VICTORY_WIDE_BACK = '1'; VICTORY_CARD_REHASH_RUNS = '1'
    VICTORY_JOIN_COPIES = '1'; VICTORY_INDIRECT_WINDOW = '1'; VICTORY_RELAY_COPY = '1'; VICTORY_CARD_STEPS = '2'
    VICTORY_INDIRECT_BATCH = '2'; VICTORY_MAP_THREADS = '1'; VICTORY_TITLE_PRIORITIES = '0'; VICTORY_CARD_AWAKE = '1'
    VICTORY_SHOW_AFTER = '1'; VICTORY_AMBIENT = '0.8'; VICTORY_D3D12_DRED = 'light'
}
if ($Safe) {
    $settings.VICTORY_UNDER_WIDE = '0'; $settings.VICTORY_LAND_ECHO = '0'
} else {
    $settings.VICTORY_THIN = '1'; $settings.VICTORY_JOIN_PARTS = '8'; $settings.VICTORY_UPLOAD_AHEAD = '1'
    if (-not $NoPorts) {
        # Renderer patches 1, 2, 5, 6, 7: what every measurement in README.md was made with.
        # Patch 5 changes the translated shaders' key: run `victory shaders` once with it on.
        $settings.VICTORY_PORT_CONSTANTS = '1'; $settings.VICTORY_PORT_DESCRIPTORS = '1'
        $settings.VICTORY_PORT_CBV = '1'; $settings.VICTORY_PORT_GUARD = '1'; $settings.VICTORY_PORT_JOURNAL = '1'
    }
}
if ($RayTracing) { $settings.VICTORY_BVH_BUILDER = '1' }
if ($Output) { $settings.VICTORY_OUTPUT = $Output }

# The card: the settings above were measured on an AMD RX 7900 XTX (24 GB).
$cards = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
$nvidia = $cards | Where-Object { $_ -match 'NVIDIA' } | Select-Object -First 1
if ($nvidia -and -not $NoNvidia) {
    Write-Host "NVIDIA card: $nvidia (settings for NVIDIA; -NoNvidia leaves them out)"
    # A PC with a second card (the processor's own) is told which one to use.
    $settings.VICTORY_D3D12_ADAPTER = 'NVIDIA'
    if (-not $Safe) {
        # Windows outside buffers in the card's memory, filled by the CPU through
        # the resizable BAR (the runtime checks for it and falls back): no copy of
        # them in the PC's memory and none to send up each frame. Only while a
        # fifth of the card's memory is free (crates/victory-gpu/src/shadow.rs).
        $settings.VICTORY_WINDOWS_BAR_MB = '2048'
    }
}

# Memory: the title's address space and the layer's copies take 37-45 GB (README.md).
$ramGB = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
if ($ramGB -lt 48) {
    Write-Host "This PC has $ramGB GB of RAM; the layer uses 37-45 GB, and past it Windows pages to disk (a few fps)."
    if (-not $SeriesS) { Write-Host "  -SeriesS uses the least. Close browsers and other programs first." }
}
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$victory = Join-Path $PSScriptRoot "..\target\$Build\victory.exe"
if (-not (Test-Path $victory)) { Write-Host "No $victory. Build it first (README.md)."; exit 1 }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; exit 1 }
# (Other settings left over in this window go; where your files are stays.)
$paths = 'VICTORY_CONFIG', 'VICTORY_GAME_DIR', 'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR'
$inherited = @(Get-ChildItem Env:VICTORY_* | Where-Object { $_.Name -notin $paths })
foreach ($entry in $inherited) { Remove-Item "Env:$($entry.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$discarded = $inherited | Where-Object {
    $_.Name -notin $More.Keys -and -not $_.Value.Equals([Environment]::GetEnvironmentVariable($_.Name))
} | Sort-Object Name
if ($discarded) {
    Write-Host "Discarded inherited values for $($discarded.Name -join ', '). Use -More to pass them explicitly."
}
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # victory.toml is looked for here
$console = if ($SeriesS) { 'series-s' } else { 'series-x' }
try { & $victory run $Exe --execute --console $console } finally { Pop-Location }
