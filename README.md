# ROB RUN — Traduzione Italiana

Traduzione non ufficiale in italiano per **ROB RUN** (versione `0.7.5.4095`, tutte le 5.278 stringhe di gioco).

Dato che gli sviluppatori non hanno ancora aggiunto l'italiano e i traduttori OCR a schermo scattano o sovrappongono male i testi, questa patch sostituisce direttamente il file della lingua inglese del gioco. Il risultato è identico a una traduzione nativa: zero ritardi, font originali e funziona a schermo intero.

## Installazione

1. Scarica **`ROBRUN-IT-Installer.exe`** dalle [Releases](../../releases/latest).
2. Chiudi **ROB RUN** se è aperto.
3. Avvia l'installer (se Windows blocca l'eseguibile perché non è firmato: *Ulteriori informazioni* → *Esegui comunque*) e premi **Invio**.
4. Apri il gioco da Steam lasciando la lingua su **English** — la patch sostituisce proprio quella tabella.

Per tornare all'inglese ti basta riaprire `ROBRUN-IT-Installer.exe` e scegliere l'opzione **2**, oppure fare *Verifica integrità dei file di gioco* da Steam.

## Come funziona

ROB RUN usa Unity Localization e tiene tutti i testi dell'interfaccia dentro un solo file:

```text
ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64\
    localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle
```

Invece di toccare eseguibili o DLL, gli script in `tools/` leggono la tabella binaria `StaticStrings_en-US`, sostituiscono i testi mantenendo intatti tag e variabili (`<color=...>`, `{0}`, ecc.) e ricompattano il file.

Sulle build recenti (Unity `6000.3.29f1`) il gioco controlla anche il CRC del bundle dentro `StreamingAssets\aa\catalog.bin` e crasha all'avvio se il file è stato modificato. L'installer in Rust (`installer-rs/`) fa automaticamente una copia `.original_bak` di entrambi i file e azzera quel controllo in `catalog.bin`, così il gioco parte senza errori.

Il `.bundle` tradotto è già compilato dentro `ROBRUN-IT-Installer.exe`, quindi per installarlo non serve Python né altro.

## Aggiornare o modificare le traduzioni

Se esce una patch del gioco o vuoi correggere qualche frase in `strings/strings_it.json` (o nel glossario `tools/glossary.json`):

```bash
pip install -r tools/requirements.txt

# estrae i testi dal gioco (usa il backup originale se presente)
python tools/extract.py --game "D:\SteamLibrary\steamapps\common\Rob Run" -o strings/strings_en.json

# traduce solo le righe nuove
python tools/translate.py -i strings/strings_en.json -o strings/strings_it.json

# ricompatta il bundle
python tools/build.py --game "D:\SteamLibrary\steamapps\common\Rob Run" --out dist
copy dist\bundle\localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle patch\
```

Se vuoi ricompilare anche l'eseguibile dopo aver rigenerato `patch/`:

```bash
cd installer-rs
cargo build --release
```

## Note

- Quando Steam aggiorna il gioco probabilmente ripristinerà i file originali: ti basterà rilanciare l'installer.
- Il gioco usa Easy Anti-Cheat. Qui non vengono toccati `.exe` o `.dll`, ma vengono comunque modificati due file nella cartella del gioco (`..._assets_all.bundle` e `catalog.bin`): usala a tuo rischio.

## Crediti

L'idea di base arriva da [`jiangsk1998/ROBRUN-ZH`](https://github.com/jiangsk1998/ROBRUN-ZH), poi adattata per l'italiano, per il formato binario senza TypeTree di Unity `6000.3.29f1` e con la patch automatica di `catalog.bin`.
