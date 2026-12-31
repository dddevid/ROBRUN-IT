# ROB RUN Traduzione Italiana

Patch per avere ROB RUN in italiano (build `0.7.5.4095`, 5.278 stringhe).

Se stai cercando la versione albanese, la trovi qui: [dddevid/ROBRUN-SQ](https://github.com/dddevid/ROBRUN-SQ).

Il gioco non ha ancora l'italiano ufficiale e i traduttori OCR a schermo fanno abbastanza pena sui menu, quindi ho fatto una patch che sostituisce direttamente il file della lingua inglese. Niente overlay, nessuna perdita di frame.

## Installazione

1. Scarica `ROBRUN-IT-Installer.exe` dalle [Releases](../../releases/latest).
2. Chiudi il gioco se è aperto.
3. Lancia l'installer e premi Invio. Se Windows rompe le scatole con SmartScreen fai "Ulteriori informazioni" e "Esegui comunque".
4. Apri ROB RUN da Steam e lascia la lingua impostata su English (la patch sovrascrive proprio quella).

Per toglierla riapri `ROBRUN-IT-Installer.exe` e scegli `2`, oppure fai una verifica dei file da Steam.

## Come funziona

ROB RUN usa Unity Localization e mette tutti i testi dentro un singolo bundle:

```text
ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64\localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle
```

Gli script in `tools/` leggono la tabella binaria `StaticStrings_en-US`, cambiano solo le stringhe lasciando stare tag e variabili (`<color=...>`, `{0}`) e risalvano il file.

Dalla build su Unity `6000.3.29f1` il gioco controlla anche il CRC del bundle in `StreamingAssets\aa\catalog.bin`. Se il file cambia senza aggiornare il catalogo, all'avvio crasha tutto. L'installer in Rust (`installer-rs/`) fa una copia `.original_bak` di entrambi i file e azzera il controllo CRC in `catalog.bin`.

Il `.bundle` è già compilato dentro l'exe, quindi per usare la traduzione non serve installare Python.

## Modificare i testi o ricompilare

Se esce un aggiornamento del gioco o vuoi sistemare qualche traduzione in `strings/strings_it.json` (o `tools/glossary.json`):

```bash
pip install -r tools/requirements.txt

python tools/extract.py --game "D:\SteamLibrary\steamapps\common\Rob Run" -o strings/strings_en.json
python tools/translate.py -i strings/strings_en.json -o strings/strings_it.json
python tools/build.py --game "D:\SteamLibrary\steamapps\common\Rob Run" --out dist
copy dist\bundle\localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle patch\
```

Per rifare anche l'eseguibile:

```bash
cd installer-rs
cargo build --release
```

## Robe da sapere

Quando Steam aggiorna il gioco probabilmente ti rimette i file originali in inglese. Rilancia l'installer e torna tutto come prima.

Il gioco ha Easy Anti-Cheat. Non tocco eseguibili né DLL, però due file nella cartella del gioco vengono comunque modificati (`..._assets_all.bundle` e `catalog.bin`). Tienine conto.

## Crediti

L'idea di sostituire il bundle della lingua viene da [`jiangsk1998/ROBRUN-ZH`](https://github.com/jiangsk1998/ROBRUN-ZH). Qui è stata rifatta per l'italiano, per leggere il formato binario senza TypeTree di Unity `6000.3.29f1` e per patchare `catalog.bin`.

Questo progetto non è affiliato in alcun modo con ROB RUN, Kefir o altri sviluppatori/entità collegate.

