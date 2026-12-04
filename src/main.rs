mod billing;
mod db;
mod gui;
mod models;
mod web;

use db::Database;
use gui::CyberCafeApp;

const DB_PATH: &str = "cybercafe.db";
const WEB_PORT: u16 = 8080;

fn main() {
    tracing_subscriber::fmt::init();

    let db = Database::open(DB_PATH).expect("No se pudo abrir la base de datos");

    // Launch web server in background thread
    std::thread::spawn(|| {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(web::start_server(WEB_PORT, DB_PATH));
    });

    tracing::info!("Panel web disponible en http://localhost:{WEB_PORT}");

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CiberCafe")
            .with_inner_size([1024.0, 700.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };

    eframe::run_native(
        "CiberCafe",
        options,
        Box::new(|_cc| Ok(Box::new(CyberCafeApp::new(db)))),
    ).expect("Error al iniciar la aplicación");
}
