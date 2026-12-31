#requires -Version 5.1
<#
    ROB RUN Pacchetto Lingua Italiano - Script di disinstallazione
#>
param(
    [string]$GamePath = '',
    [switch]$NoPause
)

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch {}

$BundleName = 'localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle'
$RelDir     = 'ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64'

function Wait-Exit {
    if (-not $NoPause) {
        Write-Host ''
        Write-Host 'Premi Invio per uscire...' -ForegroundColor DarkGray
        try { [void](Read-Host) } catch {}
    }
}

function Get-SteamLibraries {
    $libs = New-Object System.Collections.Generic.List[string]
    $steamRoots = New-Object System.Collections.Generic.List[string]
    foreach ($key in @('HKCU:\Software\Valve\Steam', 'HKLM:\SOFTWARE\WOW6432Node\Valve\Steam')) {
        try {
            $p = (Get-ItemProperty -Path $key -ErrorAction Stop).SteamPath
            if ($p) { $steamRoots.Add(($p -replace '/', '\')) }
        } catch {}
    }
    foreach ($base in @('C:\Program Files (x86)\Steam', 'C:\Program Files\Steam')) {
        if (Test-Path -LiteralPath $base) { $steamRoots.Add($base) }
    }
    foreach ($r in $steamRoots) {
        if (-not (Test-Path -LiteralPath $r)) { continue }
        if (-not $libs.Contains($r)) { $libs.Add($r) }
        $vdf = Join-Path $r 'steamapps\libraryfolders.vdf'
        if (Test-Path -LiteralPath $vdf) {
            try {
                $text = Get-Content -LiteralPath $vdf -Raw -Encoding UTF8
                foreach ($m in [regex]::Matches($text, '"path"\s+"([^"]+)"')) {
                    $p = $m.Groups[1].Value -replace '\\\\', '\'
                    if ($p -and -not $libs.Contains($p)) { $libs.Add($p) }
                }
            } catch {}
        }
    }
    foreach ($d in @('C', 'D', 'E', 'F', 'G', 'H')) {
        foreach ($name in @('SteamLibrary', 'game', 'Games', 'Steam')) {
            $p = "${d}:\$name"
            if (Test-Path -LiteralPath $p) {
                if (-not $libs.Contains($p)) { $libs.Add($p) }
            }
        }
    }
    return $libs
}

$Target = $null
if ($GamePath) {
    $GamePath = $GamePath.TrimEnd('\')
    if (Test-Path -LiteralPath (Join-Path $GamePath $BundleName)) { $Target = $GamePath }
    elseif (Test-Path -LiteralPath (Join-Path $GamePath $RelDir)) { $Target = Join-Path $GamePath $RelDir }
} else {
    foreach ($lib in (Get-SteamLibraries)) {
        $dir = Join-Path $lib ('steamapps\common\Rob Run\' + $RelDir)
        if (Test-Path -LiteralPath (Join-Path $dir $BundleName)) { $Target = $dir; break }
    }
}

if (-not $Target) {
    Write-Host '[Errore] Cartella di ROB RUN non trovata.' -ForegroundColor Red
    Wait-Exit
    exit 1
}

$Dest = Join-Path $Target $BundleName
$Backup = Join-Path $Target ($BundleName + '.original_bak')

if (Test-Path -LiteralPath $Backup) {
    Move-Item -LiteralPath $Backup -Destination $Dest -Force
    Write-Host '[Successo] Pacchetto lingua originale inglese ripristinato.' -ForegroundColor Green
} else {
    Write-Host '[Avviso] Nessun backup (.original_bak) trovato. Usa "Verifica integrita dei file" su Steam.' -ForegroundColor Yellow
}

$AaDir      = Split-Path -Parent $Target
$Catalog    = Join-Path $AaDir 'catalog.bin'
$CatalogBak = Join-Path $AaDir 'catalog.bin.original_bak'
if (Test-Path -LiteralPath $CatalogBak) {
    Move-Item -LiteralPath $CatalogBak -Destination $Catalog -Force
    Write-Host '[Successo] catalog.bin originale ripristinato.' -ForegroundColor Green
}

Wait-Exit
