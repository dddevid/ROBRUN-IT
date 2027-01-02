#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod unityfs;

use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

const TEXT_BUNDLE_BYTES: &[u8] = include_bytes!(
    "../../patch/localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle"
);
const WEM_PACK_BYTES: &[u8] = include_bytes!("../../patch/wem_pack.bin");

const TEXT_BUNDLE_NAME: &str =
    "localization-string-tables-english(unitedstates)(en-us)_assets_all.bundle";
const STREAM_BUNDLE_NAME: &str = "wwisedata_windows_assets_all.bundle";
const BATTLE_BUNDLE_NAME: &str = "wwisedata_windows_battle_assets_all.bundle";
const REL_DIR: &str = r"ROB RUN_Data\StreamingAssets\aa\StandaloneWindows64";

#[derive(Clone, Default)]
struct AppState {
    busy: bool,
    progress: f32,
    status: String,
    logs: Vec<String>,
    done_ok: Option<bool>,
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

fn find_game_root() -> Option<PathBuf> {
    for lib in find_steam_libraries() {
        let root = lib.join("steamapps").join("common").join("Rob Run");
        if root.join(REL_DIR).join(TEXT_BUNDLE_NAME).exists() {
            return Some(root);
        }
    }
    None
}

fn resolve_target_dir(game_path: &str) -> Option<PathBuf> {
    let pb = PathBuf::from(game_path.trim().trim_matches('"'));
    if pb.join(TEXT_BUNDLE_NAME).exists() {
        Some(pb)
    } else if pb.join(REL_DIR).join(TEXT_BUNDLE_NAME).exists() {
        Some(pb.join(REL_DIR))
    } else {
        None
    }
}

fn is_game_running() -> bool {
    let Ok(out) = Command::new("tasklist").output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
    text.contains("rob run.exe") || text.contains("start_protected_game.exe")
}

fn ensure_backup(path: &Path) -> Result<PathBuf, String> {
    let bak = PathBuf::from(format!("{}.original_bak", path.display()));
    if !bak.exists() {
        fs::copy(path, &bak).map_err(|e| format!("Errore backup {}: {e}", path.display()))?;
    }
    Ok(bak)
}

fn patch_catalog_entry(
    aa_dir: &Path,
    old_crc_le: [u8; 4],
    old_size: u32,
    new_size: u32,
) -> Result<(), String> {
    let catalog = aa_dir.join("catalog.bin");
    if !catalog.exists() {
        return Ok(());
    }
    let catalog_bak = ensure_backup(&catalog)?;
    let orig = fs::read(&catalog_bak).map_err(|e| format!("Errore lettura catalog.bin.original_bak: {e}"))?;
    let mut cur = fs::read(&catalog).map_err(|e| format!("Errore lettura catalog.bin: {e}"))?;

    let mut old_pat = [0u8; 8];
    old_pat[..4].copy_from_slice(&old_crc_le);
    old_pat[4..].copy_from_slice(&old_size.to_le_bytes());

    let mut new_pat = [0u8; 8];
    new_pat[4..].copy_from_slice(&new_size.to_le_bytes());

    if let Some(pos) = orig.windows(8).position(|w| w == old_pat) {
        cur[pos..pos + 8].copy_from_slice(&new_pat);
        fs::write(&catalog, &cur).map_err(|e| format!("Errore scrittura catalog.bin: {e}"))?;
    }
    Ok(())
}

fn log_msg(state: &Arc<Mutex<AppState>>, progress: f32, msg: impl Into<String>) {
    let m = msg.into();
    if let Ok(mut st) = state.lock() {
        st.progress = progress;
        st.status = m.clone();
        st.logs.push(m);
    }
}

fn run_install(
    target_dir: PathBuf,
    install_text: bool,
    install_voice: bool,
    state: Arc<Mutex<AppState>>,
) {
    let res: Result<(), String> = (|| {
        if is_game_running() {
            return Err("ROB RUN è aperto! Chiudi completamente il gioco prima di installare.".into());
        }
        let aa_dir = target_dir
            .parent()
            .ok_or_else(|| "Percorso cartella aa non valido".to_string())?;

        if install_text {
            log_msg(&state, 0.15, "Installazione testi italiani (5.278 stringhe)...");
            let dest = target_dir.join(TEXT_BUNDLE_NAME);
            ensure_backup(&dest)?;
            fs::write(&dest, TEXT_BUNDLE_BYTES)
                .map_err(|e| format!("Errore scrittura bundle testi: {e}"))?;
            patch_catalog_entry(
                aa_dir,
                [0xad, 0x5b, 0x87, 0x6d],
                152964,
                TEXT_BUNDLE_BYTES.len() as u32,
            )?;
            log_msg(&state, 0.35, "Testi italiani installati.");
        }

        if install_voice {
            log_msg(&state, 0.45, "Caricamento pacchetto voiceline (58 tracce)...");
            let (stream_wems, battle_wems) = unityfs::load_wem_pack(WEM_PACK_BYTES);

            log_msg(&state, 0.55, "Patching spot radio (wwisedata_windows_assets_all.bundle)...");
            let stream_path = target_dir.join(STREAM_BUNDLE_NAME);
            let stream_bak = ensure_backup(&stream_path)?;
            let stream_orig = fs::read(&stream_bak)
                .map_err(|e| format!("Errore lettura {STREAM_BUNDLE_NAME}: {e}"))?;
            let stream_orig_sz = stream_orig.len() as u32;
            let (new_stream, n_stream) = unityfs::patch_stream_bundle(&stream_orig, &stream_wems)?;
            fs::write(&stream_path, &new_stream)
                .map_err(|e| format!("Errore scrittura {STREAM_BUNDLE_NAME}: {e}"))?;
            patch_catalog_entry(
                aa_dir,
                [0x46, 0x74, 0x0a, 0x4e],
                stream_orig_sz,
                new_stream.len() as u32,
            )?;
            log_msg(&state, 0.75, format!("Spot radio aggiornati ({n_stream} tracce)."));

            log_msg(&state, 0.80, "Patching voci polizia/combattimento (Battle bundle)...");
            let battle_path = target_dir.join(BATTLE_BUNDLE_NAME);
            let battle_bak = ensure_backup(&battle_path)?;
            let battle_orig = fs::read(&battle_bak)
                .map_err(|e| format!("Errore lettura {BATTLE_BUNDLE_NAME}: {e}"))?;
            let battle_orig_sz = battle_orig.len() as u32;
            let (new_battle, n_battle) = unityfs::patch_battle_bundle(&battle_orig, &battle_wems)?;
            fs::write(&battle_path, &new_battle)
                .map_err(|e| format!("Errore scrittura {BATTLE_BUNDLE_NAME}: {e}"))?;
            patch_catalog_entry(
                aa_dir,
                [0x12, 0x3e, 0xe6, 0x1c],
                battle_orig_sz,
                new_battle.len() as u32,
            )?;
            log_msg(&state, 0.95, format!("Voci Battle aggiornate ({n_battle} tracce)."));
        }

        log_msg(
            &state,
            1.0,
            "Installazione completata! Avvia ROB RUN da Steam (lascia la lingua su English).",
        );
        Ok(())
    })();

    if let Ok(mut st) = state.lock() {
        st.busy = false;
        match res {
            Ok(()) => st.done_ok = Some(true),
            Err(e) => {
                st.done_ok = Some(false);
                st.status = format!("Errore: {e}");
                st.logs.push(format!("ERRORE: {e}"));
            }
        }
    }
}

fn run_uninstall(target_dir: PathBuf, state: Arc<Mutex<AppState>>) {
    let res: Result<(), String> = (|| {
        if is_game_running() {
            return Err("ROB RUN è aperto! Chiudi completamente il gioco prima di disinstallare.".into());
        }
        log_msg(&state, 0.3, "Ripristino file originali...");
        for name in [TEXT_BUNDLE_NAME, STREAM_BUNDLE_NAME, BATTLE_BUNDLE_NAME] {
            let dest = target_dir.join(name);
            let bak = PathBuf::from(format!("{}.original_bak", dest.display()));
            if bak.exists() {
                fs::copy(&bak, &dest)
                    .map_err(|e| format!("Errore ripristino {name}: {e}"))?;
                let _ = fs::remove_file(&bak);
                log_msg(&state, 0.6, format!("Ripristinato {name}."));
            }
        }
        if let Some(aa_dir) = target_dir.parent() {
            let cat = aa_dir.join("catalog.bin");
            let cat_bak = aa_dir.join("catalog.bin.original_bak");
            if cat_bak.exists() {
                fs::copy(&cat_bak, &cat).map_err(|e| format!("Errore ripristino catalog.bin: {e}"))?;
                let _ = fs::remove_file(&cat_bak);
                log_msg(&state, 0.9, "Ripristinato catalog.bin originale.");
            }
        }
        log_msg(&state, 1.0, "Disinstallazione completata! Il gioco è tornato in inglese originale.");
        Ok(())
    })();

    if let Ok(mut st) = state.lock() {
        st.busy = false;
        match res {
            Ok(()) => st.done_ok = Some(true),
            Err(e) => {
                st.done_ok = Some(false);
                st.status = format!("Errore: {e}");
                st.logs.push(format!("ERRORE: {e}"));
            }
        }
    }
}

struct InstallerApp {
    game_path: String,
    install_text: bool,
    install_voice: bool,
    state: Arc<Mutex<AppState>>,
}

impl InstallerApp {
    fn new() -> Self {
        let detected = find_game_root()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            game_path: detected,
            install_text: true,
            install_voice: true,
            state: Arc::new(Mutex::new(AppState {
                status: "Pronto per l'installazione.".into(),
                ..Default::default()
            })),
        }
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let st = self.state.lock().unwrap().clone();
        if st.busy {
            ctx.request_repaint();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(6.0);
            ui.heading("ROB RUN — Traduzione Italiana");
            ui.label(
                egui::RichText::new("Build 0.7.5.4095 • 5.278 stringhe + 58 voiceline doppiate")
                    .weak(),
            );
            ui.separator();

            ui.label("Cartella di ROB RUN:");
            ui.horizontal(|ui| {
                ui.add_enabled(
                    !st.busy,
                    egui::TextEdit::singleline(&mut self.game_path).desired_width(370.0),
                );
                if ui
                    .add_enabled(!st.busy, egui::Button::new("Sfoglia..."))
                    .clicked()
                {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.game_path = folder.to_string_lossy().to_string();
                    }
                }
            });

            let valid_dir = resolve_target_dir(&self.game_path);
            if valid_dir.is_some() {
                ui.colored_label(egui::Color32::from_rgb(100, 220, 120), "✓ Gioco trovato");
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(240, 120, 100),
                    "✗ Cartella non valida (seleziona la cartella di Rob Run)",
                );
            }

            ui.add_space(8.0);
            ui.group(|ui| {
                ui.label(egui::RichText::new("Cosa installare:").strong());
                ui.add_enabled(
                    !st.busy,
                    egui::Checkbox::new(&mut self.install_text, "Testi e menu in italiano (5.278 stringhe)"),
                );
                ui.add_enabled(
                    !st.busy,
                    egui::Checkbox::new(
                        &mut self.install_voice,
                        "Doppiaggio voiceline in italiano (58 tracce radio & polizia)",
                    ),
                );
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let can_install = !st.busy && valid_dir.is_some() && (self.install_text || self.install_voice);
                if ui
                    .add_enabled(
                        can_install,
                        egui::Button::new(egui::RichText::new("  Installa Traduzione  ").strong())
                            .min_size(egui::vec2(180.0, 34.0)),
                    )
                    .clicked()
                {
                    if let Some(td) = valid_dir.clone() {
                        {
                            let mut s = self.state.lock().unwrap();
                            s.busy = true;
                            s.progress = 0.05;
                            s.done_ok = None;
                            s.logs.clear();
                        }
                        let st_clone = Arc::clone(&self.state);
                        let it = self.install_text;
                        let iv = self.install_voice;
                        thread::spawn(move || run_install(td, it, iv, st_clone));
                    }
                }

                let can_uninstall = !st.busy && valid_dir.is_some();
                if ui
                    .add_enabled(
                        can_uninstall,
                        egui::Button::new("Ripristina Inglese").min_size(egui::vec2(150.0, 34.0)),
                    )
                    .clicked()
                {
                    if let Some(td) = valid_dir {
                        {
                            let mut s = self.state.lock().unwrap();
                            s.busy = true;
                            s.progress = 0.1;
                            s.done_ok = None;
                            s.logs.clear();
                        }
                        let st_clone = Arc::clone(&self.state);
                        thread::spawn(move || run_uninstall(td, st_clone));
                    }
                }
            });

            ui.add_space(10.0);
            if st.busy || st.progress > 0.0 {
                ui.add(egui::ProgressBar::new(st.progress).show_percentage());
            }

            let status_color = match st.done_ok {
                Some(true) => egui::Color32::from_rgb(100, 220, 120),
                Some(false) => egui::Color32::from_rgb(240, 100, 100),
                None => egui::Color32::LIGHT_GRAY,
            };
            ui.colored_label(status_color, &st.status);

            if !st.logs.is_empty() {
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(110.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &st.logs {
                            ui.label(egui::RichText::new(line).small().monospace());
                        }
                    });
            }
        });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--install" || a == "--uninstall") {
        let Some(root) = find_game_root() else {
            eprintln!("Rob Run not found");
            std::process::exit(1);
        };
        let td = root.join(REL_DIR);
        let st = Arc::new(Mutex::new(AppState::default()));
        if args.iter().any(|a| a == "--uninstall") {
            run_uninstall(td, st.clone());
        } else {
            run_install(td, true, true, st.clone());
        }
        let s = st.lock().unwrap();
        for l in &s.logs {
            println!("{l}");
        }
        if s.done_ok != Some(true) {
            std::process::exit(1);
        }
        return;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([500.0, 390.0])
            .with_resizable(false),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "ROB RUN — Traduzione Italiana",
        options,
        Box::new(|_cc| Ok(Box::new(InstallerApp::new()))),
    );
}
