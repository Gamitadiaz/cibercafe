mod billing;
mod client;
mod db;
mod gui;
mod models;
mod web;

use db::Database;
use gui::CyberCafeApp;
use std::sync::atomic::{AtomicU8, Ordering};

const DB_PATH: &str = "cybercafe.db";
const WEB_PORT: u16 = 8080;

static SELECTED_MODE: AtomicU8 = AtomicU8::new(0);

fn main() {
    tracing_subscriber::fmt::init();

    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("--server") | Some("-s") => run_server(),
        Some("--client") | Some("-c") => run_client(),
        Some("--install-autostart") => install_autostart(),
        Some("--remove-autostart") => remove_autostart(),
        _ => run_selector(),
    }
}

fn install_autostart() {
    let exe = std::env::current_exe().unwrap_or_default();
    let startup = dirs_or_startup();
    let lnk_content = format!("@echo off\nstart \"\" \"{}\" --client", exe.display());
    let bat_path = startup.join("CiberCafe-Client.bat");
    if std::fs::write(&bat_path, lnk_content).is_ok() {
        println!("Auto-inicio instalado: {}", bat_path.display());
    } else {
        println!("Error: no se pudo crear el archivo de inicio automatico");
    }
}

fn remove_autostart() {
    let startup = dirs_or_startup();
    let bat_path = startup.join("CiberCafe-Client.bat");
    if bat_path.exists() {
        std::fs::remove_file(&bat_path).ok();
        println!("Auto-inicio removido");
    } else {
        println!("No habia auto-inicio configurado");
    }
}

fn dirs_or_startup() -> std::path::PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        std::path::PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
    } else {
        std::path::PathBuf::from(".")
    }
}

fn run_selector() {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CiberCafe - Seleccionar Modo")
            .with_inner_size([480.0, 360.0])
            .with_resizable(false),
        ..Default::default()
    };

    eframe::run_native(
        "CiberCafe",
        options,
        Box::new(|_cc| Ok(Box::new(SelectorApp))),
    )
    .ok();

    match SELECTED_MODE.load(Ordering::SeqCst) {
        1 => run_server(),
        2 => run_client(),
        _ => {}
    }
}

struct SelectorApp;

impl eframe::App for SelectorApp {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        use eframe::egui;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                ui.heading(egui::RichText::new("CiberCafe").size(32.0).strong());
                ui.add_space(10.0);
                ui.label(egui::RichText::new("Selecciona el modo de instalacion").size(16.0));
                ui.add_space(30.0);

                let btn_size = egui::vec2(320.0, 80.0);

                let server_btn = ui.add_sized(
                    btn_size,
                    egui::Button::new(
                        egui::RichText::new("Servidor (Admin)\nPC del mostrador - Gestiona todo el cibercafe")
                            .size(15.0),
                    ),
                );
                if server_btn.clicked() {
                    SELECTED_MODE.store(1, Ordering::SeqCst);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                ui.add_space(15.0);

                let client_btn = ui.add_sized(
                    btn_size,
                    egui::Button::new(
                        egui::RichText::new("Cliente (PC)\nPC del cliente - Se bloquea y desbloquea remotamente")
                            .size(15.0),
                    ),
                );
                if client_btn.clicked() {
                    SELECTED_MODE.store(2, Ordering::SeqCst);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new("Tambien: cybercafe.exe --server  o  --client")
                        .size(11.0)
                        .weak(),
                );
            });
        });
    }
}

fn run_server() {
    let db = Database::open(DB_PATH).expect("No se pudo abrir la base de datos");

    db::backup_database(DB_PATH);
    db::start_backup_thread(DB_PATH.to_string());

    std::thread::spawn(|| {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(web::start_server(WEB_PORT, DB_PATH));
    });

    tracing::info!("Panel web disponible en http://localhost:{WEB_PORT}");

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CiberCafe - Servidor")
            .with_inner_size([1024.0, 700.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "CiberCafe - Servidor",
        options,
        Box::new(|_cc| Ok(Box::new(CyberCafeApp::new(db)))),
    )
    .expect("Error al iniciar la aplicacion");
}

fn run_client() {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CiberCafe - Cliente")
            .with_inner_size([800.0, 600.0])
            .with_maximized(true)
            .with_decorations(false),
        ..Default::default()
    };

    eframe::run_native(
        "CiberCafe - Cliente",
        options,
        Box::new(|_cc| Ok(Box::new(client::CyberCafeClient::new()))),
    )
    .expect("Error al iniciar el cliente");
}
