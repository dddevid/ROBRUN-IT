use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const BUNDLE_BYTES: &[u8] = include_bytes!(
    "../../patch/localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle"
);
const BUNDLE_NAME: &str =
    "localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle";
const REL_DIR: &str = r"ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64";

fn pause() {
    print!("\nPremi Invio per uscire...");
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
}

fn read_line_trimmed() -> String {
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
    line.trim().trim_matches('"').to_string()
}

fn query_reg_steam_path(key: &str) -> Option<String> {
    let out = Command::new("reg")
        .args(["query", key, "/v", "SteamPath"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains("SteamPath") {
            if let Some(idx) = line.find("REG_SZ") {
                let val = line[idx + 6..].trim().replace('/', "\\");
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

fn find_steam_libraries() -> Vec<PathBuf> {
    let mut libs: Vec<PathBuf> = Vec::new();
    let mut roots: Vec<PathBuf> = Vec::new();

    for key in [
        r"HKCU\Software\Valve\Steam",
        r"HKLM\SOFTWARE\WOW6432Node\Valve\Steam",
    ] {
        if let Some(p) = query_reg_steam_path(key) {
            let pb = PathBuf::from(p);
            if pb.exists() && !roots.contains(&pb) {
                roots.push(pb);
            }
        }
    }
    for base in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        let pb = PathBuf::from(base);
        if pb.exists() && !roots.contains(&pb) {
            roots.push(pb);
        }
    }

    for r in &roots {
        if !libs.contains(r) {
            libs.push(r.clone());
        }
        let vdf = r.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(vdf) {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("\"path\"") {
                    let parts: Vec<&str> = trimmed.split('"').collect();
                    if parts.len() >= 4 {
                        let p = PathBuf::from(parts[3].replace("\\\\", "\\"));
                        if p.exists() && !libs.contains(&p) {
                            libs.push(p);
                        }
                    }
                }
            }
        }
    }

    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        for folder in ["SteamLibrary", "Games", "game", "Steam"] {
            let p = PathBuf::from(format!("{drive}:\\{folder}"));
            if p.exists() && !libs.contains(&p) {
                libs.push(p);
            }
        }
    }
    libs
}

fn find_game_target_dir() -> Option<PathBuf> {
    for lib in find_steam_libraries() {
        let dir = lib.join("steamapps").join("common").join("Rob Run").join(REL_DIR);
        if dir.join(BUNDLE_NAME).exists() {
            return Some(dir);
        }
    }
    None
}

fn is_game_running() -> bool {
    let Ok(out) = Command::new("tasklist").output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    text.contains("rob run.exe") || text.contains("start_protected_game.exe")
}

fn patch_catalog_bin(aa_dir: &Path, new_bundle_size: u32) -> Result<(), String> {
    let catalog = aa_dir.join("catalog.bin");
    if !catalog.exists() {
        return Ok(());
    }
    let catalog_bak = aa_dir.join("catalog.bin.original_bak");
    if !catalog_bak.exists() {
        fs::copy(&catalog, &catalog_bak)
            .map_err(|e| format!("Impossibile creare backup di catalog.bin: {e}"))?;
        println!("Backup di catalog.bin creato -> catalog.bin.original_bak");
    }

    let mut bytes = fs::read(&catalog_bak)
        .map_err(|e| format!("Impossibile leggere catalog.bin.original_bak: {e}"))?;

    // Pattern originale: CRC 0x6d875bad (ad 5b 87 6d) + Size 152964 (84 55 02 00)
    let old_pattern: [u8; 8] = [0xad, 0x5b, 0x87, 0x6d, 0x84, 0x55, 0x02, 0x00];
    let size_le = new_bundle_size.to_le_bytes();
    let new_pattern: [u8; 8] = [0, 0, 0, 0, size_le[0], size_le[1], size_le[2], size_le[3]];

    if let Some(pos) = bytes.windows(old_pattern.len()).position(|w| w == old_pattern) {
        bytes[pos..pos + 8].copy_from_slice(&new_pattern);
        fs::write(&catalog, &bytes)
            .map_err(|e| format!("Impossibile scrivere catalog.bin: {e}"))?;
        println!(
            "catalog.bin aggiornato (CRC disabilitato all'offset {pos}, dimensione {new_bundle_size} byte)"
        );
    } else {
        println!("[Avviso] Pattern CRC non trovato in catalog.bin (versione diversa o già modificato).");
    }
    Ok(())
}

fn install(target_dir: &Path) -> Result<(), String> {
    if is_game_running() {
        return Err(
            "ROB RUN è attualmente in esecuzione. Chiudi completamente il gioco prima di installare."
                .to_string(),
        );
    }

    let dest = target_dir.join(BUNDLE_NAME);
    if !dest.exists() {
        return Err(format!(
            "File lingua originale non trovato: {}",
            dest.display()
        ));
    }

    let backup = target_dir.join(format!("{BUNDLE_NAME}.original_bak"));
    if backup.exists() {
        println!("Backup originale già presente, verrà mantenuto.");
    } else {
        fs::copy(&dest, &backup)
            .map_err(|e| format!("Impossibile creare il backup originale: {e}"))?;
        println!("Backup creato -> {BUNDLE_NAME}.original_bak");
    }

    fs::write(&dest, BUNDLE_BYTES)
        .map_err(|e| format!("Impossibile scrivere il file tradotto: {e}"))?;

    let aa_dir = target_dir
        .parent()
        .ok_or_else(|| "Percorso cartella aa non valido".to_string())?;
    patch_catalog_bin(aa_dir, BUNDLE_BYTES.len() as u32)?;

    println!("\n[Successo] Traduzione italiana installata!");
    println!("Avvia ROB RUN da Steam lasciando la lingua impostata su English.");
    Ok(())
}

fn uninstall(target_dir: &Path) -> Result<(), String> {
    if is_game_running() {
        return Err(
            "ROB RUN è attualmente in esecuzione. Chiudi completamente il gioco prima di disinstallare."
                .to_string(),
        );
    }

    let dest = target_dir.join(BUNDLE_NAME);
    let backup = target_dir.join(format!("{BUNDLE_NAME}.original_bak"));
    if backup.exists() {
        fs::rename(&backup, &dest)
            .map_err(|e| format!("Impossibile ripristinare il bundle originale: {e}"))?;
        println!("[Successo] Pacchetto lingua inglese originale ripristinato.");
    } else {
        println!("[Avviso] Nessun backup (.original_bak) trovato.");
    }

    for audio_bundle in [
        "wwisedata_windows_assets_all.bundle",
        "wwisedata_windows_battle_assets_all.bundle",
    ] {
        let adest = target_dir.join(audio_bundle);
        let abak = target_dir.join(format!("{audio_bundle}.original_bak"));
        if abak.exists() {
            fs::rename(&abak, &adest)
                .map_err(|e| format!("Impossibile ripristinare {audio_bundle}: {e}"))?;
            println!("[Successo] {audio_bundle} originale ripristinato.");
        }
    }

    if let Some(aa_dir) = target_dir.parent() {
        let catalog = aa_dir.join("catalog.bin");
        let catalog_bak = aa_dir.join("catalog.bin.original_bak");
        if catalog_bak.exists() {
            fs::rename(&catalog_bak, &catalog)
                .map_err(|e| format!("Impossibile ripristinare catalog.bin: {e}"))?;
            println!("[Successo] catalog.bin originale ripristinato.");
        }
    }
    Ok(())
}

fn main() {
    println!("====================================================");
    println!("  ROB RUN - Traduzione Italiana (v1.0)");
    println!("====================================================\n");

    let args: Vec<String> = std::env::args().collect();
    let auto_uninstall = args.iter().any(|a| a == "--uninstall");
    let auto_install = args.iter().any(|a| a == "--install");

    let target_dir = match find_game_target_dir() {
        Some(dir) => dir,
        None => {
            println!("Cartella di ROB RUN non trovata automaticamente.");
            print!("Inserisci il percorso della cartella di Rob Run (es. D:\\SteamLibrary\\steamapps\\common\\Rob Run): ");
            let _ = io::stdout().flush();
            let input = read_line_trimmed();
            let pb = PathBuf::from(&input);
            if pb.join(BUNDLE_NAME).exists() {
                pb
            } else if pb.join(REL_DIR).join(BUNDLE_NAME).exists() {
                pb.join(REL_DIR)
            } else {
                eprintln!("[Errore] Cartella non valida o file di gioco non trovato.");
                pause();
                std::process::exit(1);
            }
        }
    };

    println!("Cartella individuata:\n  {}\n", target_dir.display());

    let res = if auto_uninstall {
        uninstall(&target_dir)
    } else if auto_install {
        install(&target_dir)
    } else {
        println!("Scegli un'operazione:");
        println!("  [1] Installa Traduzione Italiana");
        println!("  [2] Disinstalla e ripristina Inglese originale");
        println!("  [0] Esci");
        print!("\nScelta (premi Invio per [1]): ");
        let _ = io::stdout().flush();
        match read_line_trimmed().as_str() {
            "" | "1" => install(&target_dir),
            "2" => uninstall(&target_dir),
            _ => {
                println!("Uscita.");
                return;
            }
        }
    };

    if let Err(err) = res {
        eprintln!("\n[Errore] {err}");
        pause();
        std::process::exit(1);
    }

    if !auto_install && !auto_uninstall {
        pause();
    }
}
