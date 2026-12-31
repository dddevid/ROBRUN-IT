#requires -Version 5.1
<#
    ROB RUN Pacchetto Lingua Italiano - Script di installazione

    Uso:
        Doppio clic su "Installa Traduzione.bat" (consigliato)
        oppure: powershell -ExecutionPolicy Bypass -File install.ps1 [-GamePath "D:\SteamLibrary\steamapps\common\Rob Run"]

    Comportamento:
        1. Individua automaticamente Rob Run nelle librerie Steam (registro + libraryfolders.vdf + dischi comuni)
        2. Alla prima installazione salva il backup del file originale come *.original_bak
        3. Sostituisce il pacchetto lingua inglese con la versione tradotta in italiano
        4. Salva il log completo in: %TEMP%\ROBRUN-IT-install.log
#>
param(
    [string]$GamePath = '',
    [switch]$NoPause
)

$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch {}

$BundleName = 'localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle'
$RelDir     = 'ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64'
$Root       = Split-Path -Parent $MyInvocation.MyCommand.Path
$LogPath    = Join-Path $env:TEMP 'ROBRUN-IT-install.log'

try { Start-Transcript -LiteralPath $LogPath -Force | Out-Null } catch {}

function Write-Title($text) {
    Write-Host ''
    Write-Host ('=' * 52) -ForegroundColor Cyan
    Write-Host "  $text" -ForegroundColor Cyan
    Write-Host ('=' * 52) -ForegroundColor Cyan
}

function Wait-Exit {
    if (-not $NoPause) {
        Write-Host ''
        Write-Host 'Premi Invio per uscire...' -ForegroundColor DarkGray
        try { [void](Read-Host) } catch {}
    }
}

function Stop-Log {
    try { Stop-Transcript | Out-Null } catch {}
}

function Fail($msg, $hint) {
    Write-Host ''
    Write-Host "[Errore] $msg" -ForegroundColor Red
    if ($hint) { Write-Host $hint -ForegroundColor Yellow }
    Write-Host ''
    Write-Host "Log: $LogPath" -ForegroundColor DarkGray
    Stop-Log
    Wait-Exit
    exit 1
}

Write-Title 'ROB RUN Traduzione Italiana - Installazione'
Write-Host "Percorso script: $Root" -ForegroundColor DarkGray

try {
    # ---------- 1. Trova il bundle tradotto ----------
    $candidates = @(
        (Join-Path $Root ('bundle\' + $BundleName)),
        (Join-Path $Root $BundleName),
        (Join-Path $Root ('..\bundle\' + $BundleName)),
        (Join-Path $Root ('..\patch\' + $BundleName))
    )
    $Source = $null
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath $c) { $Source = (Resolve-Path -LiteralPath $c).Path; break }
    }
    if (-not $Source) {
        Fail "Impossibile trovare il file $BundleName" @"
Assicurati di aver estratto completamente l'archivio prima di eseguire lo script.
Percorsi cercati:
$($candidates -join "`n")
"@
    }
    Write-Host "File traduzione: $Source" -ForegroundColor DarkGray

    # ---------- 2. Individua la cartella del gioco ----------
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
        if (Test-Path -LiteralPath (Join-Path $GamePath $BundleName)) {
            $Target = $GamePath
        } elseif (Test-Path -LiteralPath (Join-Path $GamePath $RelDir)) {
            $Target = Join-Path $GamePath $RelDir
        } else {
            Fail "Cartella di gioco non valida: $GamePath" 'Specifica la cartella principale di Rob Run (contenente ROB RUN_Data).'
        }
    } else {
        foreach ($lib in (Get-SteamLibraries)) {
            $dir = Join-Path $lib ('steamapps\common\Rob Run\' + $RelDir)
            if (Test-Path -LiteralPath (Join-Path $dir $BundleName)) { $Target = $dir; break }
        }
    }

    if (-not $Target) {
        Fail 'Cartella di ROB RUN non trovata.' @"
Assicurati che il gioco sia installato tramite Steam, oppure esegui manualmente:
  powershell -ExecutionPolicy Bypass -File install.ps1 -GamePath "X:\SteamLibrary\steamapps\common\Rob Run"
Oppure copia manualmente il file $BundleName in:
  <Libreria Steam>\steamapps\common\Rob Run\$RelDir\
"@
    }

    Write-Host ''
    Write-Host 'Cartella di gioco: ' -NoNewline
    Write-Host $Target -ForegroundColor Green

    # ---------- 3. Controlla se il gioco è in esecuzione ----------
    $running = @()
    foreach ($n in @('ROB RUN', 'start_protected_game')) {
        $p = Get-Process -Name $n -ErrorAction SilentlyContinue
        if ($p) { $running += $n }
    }
    if ($running.Count -gt 0) {
        Fail ("Il gioco è attualmente in esecuzione ($($running -join ', ')).") 'Chiudi completamente ROB RUN prima di installare la traduzione.'
    }

    # ---------- 4. Backup + Sostituzione ----------
    $Dest   = Join-Path $Target $BundleName
    $Backup = Join-Path $Target ($BundleName + '.original_bak')

    if (-not (Test-Path -LiteralPath $Dest)) {
        Fail "File lingua non trovato nel gioco: $Dest" 'Verifica l integrità dei file di gioco su Steam e riprova.'
    }

    if (Test-Path -LiteralPath $Backup) {
        Write-Host 'Backup originale già presente, verrà mantenuto.' -ForegroundColor DarkGray
    } else {
        Copy-Item -LiteralPath $Dest -Destination $Backup -Force
        Write-Host 'Backup del pacchetto originale creato -> *.original_bak' -ForegroundColor DarkGray
    }

    Copy-Item -LiteralPath $Source -Destination $Dest -Force

    # ---------- 4b. Aggiorna catalog.bin per disabilitare il controllo CRC del bundle ----------
    $AaDir      = Split-Path -Parent $Target
    $Catalog    = Join-Path $AaDir 'catalog.bin'
    $CatalogBak = Join-Path $AaDir 'catalog.bin.original_bak'
    if (Test-Path -LiteralPath $Catalog) {
        if (-not (Test-Path -LiteralPath $CatalogBak)) {
            Copy-Item -LiteralPath $Catalog -Destination $CatalogBak -Force
            Write-Host 'Backup di catalog.bin creato -> catalog.bin.original_bak' -ForegroundColor DarkGray
        }
        $catBytes = [System.IO.File]::ReadAllBytes($CatalogBak)
        # Pattern: CRC 0x6d875bad (ad 5b 87 6d) + Size 152964 (84 55 02 00)
        $oldPattern = [byte[]]@(0xad, 0x5b, 0x87, 0x6d, 0x84, 0x55, 0x02, 0x00)
        $newSize = [int](Get-Item -LiteralPath $Dest).Length
        $sizeBytes = [BitConverter]::GetBytes([uint32]$newSize)
        $newPattern = [byte[]]@(0x00, 0x00, 0x00, 0x00, $sizeBytes[0], $sizeBytes[1], $sizeBytes[2], $sizeBytes[3])

        $foundAt = -1
        for ($i = 0; $i -le ($catBytes.Length - $oldPattern.Length); $i++) {
            $match = $true
            for ($j = 0; $j -lt $oldPattern.Length; $j++) {
                if ($catBytes[$i + $j] -ne $oldPattern[$j]) { $match = $false; break }
            }
            if ($match) { $foundAt = $i; break }
        }
        if ($foundAt -ge 0) {
            for ($j = 0; $j -lt $newPattern.Length; $j++) {
                $catBytes[$foundAt + $j] = $newPattern[$j]
            }
            [System.IO.File]::WriteAllBytes($Catalog, $catBytes)
            Write-Host "catalog.bin aggiornato (CRC disabilitato all'offset $foundAt, nuova dimensione $newSize byte)" -ForegroundColor DarkGray
        } else {
            Write-Host '[Avviso] Pattern CRC non trovato in catalog.bin (potrebbe essere già patchato o di una versione diversa).' -ForegroundColor Yellow
        }
    }

    # ---------- 5. Verifica ----------
    $srcSize = (Get-Item -LiteralPath $Source).Length
    $dstSize = (Get-Item -LiteralPath $Dest).Length
    if ($srcSize -ne $dstSize) {
        Fail 'Dimensione file non corrispondente dopo la copia (possibile blocco antivirus).' 'Aggiungi la cartella di gioco alle eccezioni dell antivirus e riprova.'
    }

    Write-Host ''
    Write-Host '[Successo] Traduzione italiana installata!' -ForegroundColor Green
    Write-Host 'Avvia ROB RUN da Steam (lascia la lingua del gioco su English).'
    Write-Host ''
    Write-Host 'Per ripristinare inglese: esegui "Disinstalla Traduzione.bat"' -ForegroundColor DarkGray
    Write-Host 'Nota: dopo un aggiornamento del gioco su Steam potrebbe essere necessario reinstallare.' -ForegroundColor DarkGray
    Write-Host ''
    Stop-Log
    Wait-Exit
    exit 0

} catch {
    Write-Host ''
    Write-Host '[Errore] Eccezione durante l installazione:' -ForegroundColor Red
    Write-Host ("  " + $_.Exception.Message) -ForegroundColor Red
    Write-Host ''
    Write-Host "Log completo: $LogPath" -ForegroundColor DarkGray
    Stop-Log
    Wait-Exit
    exit 1
}
