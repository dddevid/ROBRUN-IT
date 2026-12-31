# ROB RUN — Traduzione Italiana

Ciao! Questo progetto nasce per giocare a **ROB RUN** (Steam) completamente in **italiano**, visto che al momento il gioco supporta ufficialmente solo 6 lingue (inglese, francese, tedesco, portoghese, russo e spagnolo).

A differenza dei traduttori a schermo basati su OCR, questa traduzione sostituisce direttamente il pacchetto lingua interno del gioco: **nessun ritardo, nessun testo sovrapposto male e supporto completo a schermo intero**, con tutte le **5.278 righe** della versione `0.7.5.4095` tradotte in italiano.

---

## Come si installa (30 secondi)

Non devi scaricare Python né estrarre archivi complicati: l'installer in Rust contiene già tutto al suo interno.

1. Scarica **`ROBRUN-IT-Installer.exe`** dalla pagina delle **[Releases](../../releases/latest)**.
2. **Chiudi completamente ROB RUN** (se è aperto).
3. Avvia **`ROBRUN-IT-Installer.exe`**.
   - Se Windows mostra l'avviso *SmartScreen*, clicca su **Ulteriori informazioni** → **Esegui comunque** (è un eseguibile compilato da questo repository, senza firma digitale a pagamento).
4. Premi **1** (oppure semplicemente **Invio**) per installare.
5. Apri il gioco da Steam e **lascia la lingua del gioco impostata su English** (la patch sostituisce la tabella inglese con quella italiana).

### Come tornare all'inglese (Disinstallazione)

Hai due modi semplicissimi:
- Avvia di nuovo **`ROBRUN-IT-Installer.exe`** e scegli **`2`** (*Disinstalla e ripristina Inglese originale*): rimette a posto i backup `.original_bak` creati automaticamente.
- Oppure su Steam: tasto destro su **ROB RUN** → **Proprietà** → **File installati** → **Verifica integrità dei file di gioco**.

---

## Come funziona sotto il cofano

ROB RUN è sviluppato in Unity e gestisce tutti i testi dell'interfaccia tramite **Unity Localization** dentro un unico file Addressables:

```text
ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64\
    localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle
```

Ecco cosa fa questo progetto, passo dopo passo:

1. **Estrazione e modifica dei testi (`extract.py` / `build.py`):**  
   Invece di toccare file eseguibili o DLL (come `GameAssembly.dll`), leggiamo la tabella binaria `StaticStrings_en-US` dentro il file `.bundle` e sostituiamo solo le stringhe `m_Localized`, mantenendo intatti tutti i tag di formattazione (`<color=...>`, `<uppercase>`) e i segnaposto dinamici (`{0}`, `{1:choose(...)}`).
2. **Gestione del controllo CRC (`catalog.bin`):**  
   Nelle build recenti di ROB RUN (Unity `6000.3.29f1`), Unity controlla il CRC e la dimensione esatta del bundle in `StreamingAssets\aa\catalog.bin`. Se il file cambia, il gioco rifiuta di caricarlo all'avvio. L'installer fa una copia di sicurezza di `catalog.bin` (`catalog.bin.original_bak`) e aggiorna quella singola voce disabilitando il controllo CRC per il file della lingua.
3. **Installer autonomo in Rust (`installer-rs/`):**  
   Il file `.bundle` tradotto viene incorporato direttamente nell'eseguibile (`include_bytes!`). L'installer trova automaticamente la cartella di Steam leggendo il registro di Windows e `libraryfolders.vdf`, crea i backup originali e applica la traduzione.

---

## Struttura del progetto

```text
ROBRUN-IT/
├── installer-rs/          Codice sorgente dell'installer in Rust
│   ├── Cargo.toml
│   └── src/main.rs
├── installer/             Script PowerShell / .bat alternativi
├── patch/                 Il file .bundle già tradotto in italiano
├── strings/
│   ├── strings_en.json    Le 5.278 stringhe originali estratte dal gioco
│   └── strings_it.json    Le traduzioni in italiano
└── tools/
    ├── extract.py         Estrae i testi dal gioco (supporta anche TypeTree strippato)
    ├── translate.py       Traduzione automatica con protezione tag/segnaposto
    ├── build.py           Ricompattazione binaria del bundle
    └── glossary.json      Glossario manuale con priorità sulla traduzione automatica
```

---

## Vuoi migliorare qualche traduzione o ricompilare tutto?

Se trovi una frase migliorabile o se il gioco riceve un aggiornamento con nuovi testi:

```bash
pip install -r tools/requirements.txt

# 1. Estrai i testi aggiornati dal gioco
python tools/extract.py --game "D:\SteamLibrary\steamapps\common\Rob Run" -o strings/strings_en.json

# 2. Traduci solo le eventuali righe nuove
python tools/translate.py -i strings/strings_en.json -o strings/strings_it.json

# 3. Ricrea il bundle nella cartella patch/
python tools/build.py --game "D:\SteamLibrary\steamapps\common\Rob Run" --out dist
copy dist\bundle\localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle patch\

# 4. (Opzionale) Ricompila l'installer .exe in Rust
cd installer-rs
cargo build --release
```

---

## Note importanti

- **Aggiornamenti del gioco:** quando Steam aggiorna ROB RUN, potrebbe sovrascrivere il file della lingua e `catalog.bin` riportando il gioco in inglese. Ti basta riavviare l'installer (o estrarre i nuovi testi se l'aggiornamento ne ha aggiunti di nuovi).
- **Easy Anti-Cheat (EAC):** questa modifica non tocca alcun file `.exe` o `.dll` e non inietta nulla in memoria, ma modifica comunque due file di risorse nella cartella del gioco (`..._assets_all.bundle` e `catalog.bin`). Usala sempre a tua discrezione.

---

## Ringraziamenti

L'idea di sostituire il bundle Addressables di Unity Localization è ispirata a [`jiangsk1998/ROBRUN-ZH`](https://github.com/jiangsk1998/ROBRUN-ZH), adattata qui per l'italiano, per il formato binario di Unity `6000.3.29f1` (senza TypeTree) e con l'aggiornamento automatico di `catalog.bin`.
