# ROB RUN in italiano 🇮🇹

**Traduzione italiana completa e gratuita per ROB RUN**: menu, missioni, oggetti e interfaccia tradotti direttamente nei file del gioco. Niente traduttore OCR a schermo, niente overlay, nessuna perdita di frame.

![Release](https://img.shields.io/github/v/release/dddevid/ROBRUN-IT)
![Licenza](https://img.shields.io/github/license/dddevid/ROBRUN-IT)
![Stringhe tradotte](https://img.shields.io/badge/stringhe_tradotte-5.278-green)
![Build del gioco](https://img.shields.io/badge/build-0.7.5.4095-blue)

### ⬇️ [Scarica l'installer dall'ultima release](../../releases/latest)

<!--
TODO screenshot (da aggiungere prima di promuovere il progetto):
salva 3-4 immagini in docs/screenshots/ (menu principale, impostazioni, una missione, inventario)
e togli i commenti qui sotto.

![Menu principale in italiano](docs/screenshots/menu.png)
![Impostazioni in italiano](docs/screenshots/impostazioni.png)
![Missione in italiano](docs/screenshots/missione.png)
-->

> Cerchi la versione albanese? La trovi qui: [dddevid/ROBRUN-SQ](https://github.com/dddevid/ROBRUN-SQ)

## Perché esiste

ROB RUN non ha ancora l'italiano ufficiale. I traduttori OCR che leggono lo schermo fanno abbastanza pena sui menu, quindi questa patch sostituisce direttamente il file della lingua inglese con i testi tradotti: il gioco mostra l'italiano come se fosse una lingua vera.

- **5.278 stringhe tradotte** (build `0.7.5.4095`)
- **Installazione in un minuto**, senza installare Python o altro
- **Disinstallazione inclusa**, oppure basta la verifica file di Steam
- **Open source**: codice, testi e strumenti sono tutti in questo repo

## Installazione

1. Scarica `ROBRUN-IT-Installer.exe` dalle [Releases](../../releases/latest).
2. Chiudi il gioco se è aperto.
3. Lancia l'installer e premi Invio. Se Windows mostra l'avviso SmartScreen, fai **"Ulteriori informazioni" → "Esegui comunque"** (succede perché l'exe non è firmato digitalmente, non perché contenga qualcosa di strano: il codice è in `installer-rs/`).
4. Apri ROB RUN da Steam e lascia la lingua impostata su **English**: la patch sovrascrive proprio quella.

Fatto. Se qualcosa va storto, l'installer tiene una copia `.original_bak` dei file originali.

## Disinstallazione

Riapri `ROBRUN-IT-Installer.exe` e scegli `2`. In alternativa, da Steam: tasto destro sul gioco → Proprietà → File installati → **Verifica integrità dei file**, e Steam rimette tutto originale.

## Compatibilità

| | |
|---|---|
| Build del gioco | `0.7.5.4095` |
| Piattaforma | Windows (Steam) |
| Testi tradotti | Menu, interfaccia, missioni, oggetti |
| Non tradotto | Voci dei personaggi (restano inglese/russo) e chat degli altri giocatori |

Quando Steam aggiorna il gioco, probabilmente rimette i file originali in inglese: rilancia l'installer e torna tutto come prima. Se esce una build nuova con testi diversi, apri una [Issue](../../issues) e aggiorno la patch.

## Domande frequenti

**Come gioco a ROB RUN in italiano?**
Scarica l'installer qui sopra, eseguilo con il gioco chiuso e lascia la lingua su English. Ci vuole un minuto.

**È ufficiale?**
No. È un progetto fan-made, non affiliato a ROB RUN o Kefir, finché (e se) l'italiano non arriva ufficialmente.

**È gratis?**
Sì, tutto: installer, testi e codice sorgente.

**Modifica i file del gioco?**
Sì, ma solo quelli dei testi: il bundle della lingua (`..._assets_all.bundle`) e `catalog.bin`. Non tocca eseguibili o DLL e non cambia niente nel gameplay, traduce e basta.

**Windows / l'antivirus segnala l'installer, è un virus?**
L'avviso SmartScreen compare per quasi tutti gli exe non firmati scaricati da internet. Il codice dell'installer è open source in `installer-rs/` e puoi ricompilarlo da solo (vedi sotto) se non ti fidi del file già pronto.

<!-- TODO: pubblica lo SHA256 dell'exe nelle note della release e aggiungi qui il comando per verificarlo:
     Get-FileHash .\ROBRUN-IT-Installer.exe -Algorithm SHA256 -->

**Ho trovato un errore di traduzione, come lo segnalo?**
Apri una [Issue](../../issues) con uno screenshot e dove l'hai visto, oppure correggi direttamente `strings/strings_it.json` e manda una pull request.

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

## Voiceline doppiate (opzionale)

Se hai dei file `.wav` doppiati in italiano, puoi convertirli in `.wem` Wwise senza installare Audiokinetic Wwise usando `wav2wem.exe` (`pas2k/wav2wem`) e installarli nei bundle audio del gioco con:

```bash
wav2wem.exe -indir final_it_wav -outdir wem_it
python tools/patch_audio.py --game "D:\SteamLibrary\steamapps\common\Rob Run" --wems wem_it
```

Anche i backup audio `.original_bak` vengono ripristinati automaticamente dalla disinstallazione dell'installer.
## Crediti

L'idea di sostituire il bundle della lingua viene da [`jiangsk1998/ROBRUN-ZH`](https://github.com/jiangsk1998/ROBRUN-ZH). Qui è stata rifatta per l'italiano, per leggere il formato binario senza TypeTree di Unity `6000.3.29f1` e per patchare `catalog.bin`.

Se la patch ti è utile, una ⭐ al repo aiuta altri giocatori italiani a trovarla.

---

Questo progetto non è affiliato in alcun modo con ROB RUN, Kefir o altri sviluppatori/entità collegate.
