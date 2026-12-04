mod screens;

use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub server_ip: String,
    pub server_port: u16,
    pub host_id: i64,
    pub host_name: String,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            server_ip: "192.168.1.100".into(),
            server_port: 8080,
            host_id: 0,
            host_name: String::new(),
        }
    }
}

impl ClientConfig {
    fn config_path() -> std::path::PathBuf {
        let mut p = std::env::current_exe().unwrap_or_default();
        p.set_file_name("client_config.json");
        p
    }

    pub fn load() -> Option<Self> {
        let data = std::fs::read_to_string(Self::config_path()).ok()?;
        serde_json::from_str(&data).ok()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            std::fs::write(Self::config_path(), json).ok();
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}", self.server_ip, self.server_port)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientHostInfo {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientSessionInfo {
    pub user_name: String,
    pub start_time: String,
    pub elapsed_secs: i64,
    pub elapsed_fmt: String,
    pub cost: String,
    pub rate_name: String,
    pub time_limit_minutes: Option<i32>,
    pub remaining_secs: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientStatusResponse {
    pub host_name: String,
    pub host_state: String,
    pub session: Option<ClientSessionInfo>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ServerMessage {
    Status(ClientStatusResponse),
    HostList(Vec<ClientHostInfo>),
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClientScreen {
    Config,
    Locked,
    Active,
}

pub struct CyberCafeClient {
    pub screen: ClientScreen,
    pub config: ClientConfig,
    pub config_ip_buf: String,
    pub config_port_buf: String,
    pub status: Option<ClientStatusResponse>,
    pub error_msg: Option<String>,
    pub available_hosts: Vec<ClientHostInfo>,
    pub selected_host_idx: usize,
    rx: mpsc::Receiver<ServerMessage>,
    tx_cmd: mpsc::Sender<PollCommand>,
    last_poll: Instant,
    is_unlocked: bool,
    warning_beeped: bool,
}

pub enum PollCommand {
    SetConfig(ClientConfig),
    FetchHosts(String),
}

impl CyberCafeClient {
    pub fn new() -> Self {
        let (tx_msg, rx_msg) = mpsc::channel();
        let (tx_cmd, rx_cmd) = mpsc::channel::<PollCommand>();

        let config = ClientConfig::load().unwrap_or_default();
        let has_config = config.host_id > 0;

        let initial_config = config.clone();
        std::thread::spawn(move || {
            poll_loop(initial_config, tx_msg, rx_cmd);
        });

        Self {
            screen: if has_config {
                ClientScreen::Locked
            } else {
                ClientScreen::Config
            },
            config_ip_buf: config.server_ip.clone(),
            config_port_buf: config.server_port.to_string(),
            config,
            status: None,
            error_msg: None,
            available_hosts: Vec::new(),
            selected_host_idx: 0,
            rx: rx_msg,
            tx_cmd,
            last_poll: Instant::now(),
            is_unlocked: false,
            warning_beeped: false,
        }
    }

    fn process_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                ServerMessage::Status(st) => {
                    let was_active = self.screen == ClientScreen::Active;
                    let is_occupied = st.host_state == "Ocupado";

                    if is_occupied && st.session.is_some() {
                        self.screen = ClientScreen::Active;
                        if !self.is_unlocked {
                            self.is_unlocked = true;
                        }
                    } else {
                        self.screen = ClientScreen::Locked;
                        if was_active {
                            self.is_unlocked = false;
                        }
                    }
                    self.status = Some(st);
                    self.error_msg = None;
                }
                ServerMessage::HostList(hosts) => {
                    self.available_hosts = hosts;
                    self.error_msg = None;
                }
                ServerMessage::Error(e) => {
                    self.error_msg = Some(e);
                }
            }
        }
    }
}

impl eframe::App for CyberCafeClient {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        self.process_messages();

        match self.screen {
            ClientScreen::Config => screens::render_config(self, ctx),
            ClientScreen::Locked => {
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::WindowLevel(eframe::egui::WindowLevel::AlwaysOnTop));
                screens::render_lock(self, ctx);
            }
            ClientScreen::Active => {
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::WindowLevel(eframe::egui::WindowLevel::Normal));
                screens::render_active(self, ctx);

                if let Some(st) = &self.status {
                    if st.warning.is_some() && !self.warning_beeped {
                        self.warning_beeped = true;
                        play_beep();
                    } else if st.warning.is_none() {
                        self.warning_beeped = false;
                    }
                }
            }
        }

        if self.screen == ClientScreen::Active {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(true));
        }

        if self.screen == ClientScreen::Locked {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::CancelClose);
            }
        }

        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

fn play_beep() {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::thread::spawn(|| {
            std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", "[System.Media.SystemSounds]::Exclamation.Play()"])
                .creation_flags(0x08000000)
                .spawn().ok();
        });
    }
}

fn poll_loop(
    mut config: ClientConfig,
    tx: mpsc::Sender<ServerMessage>,
    rx_cmd: mpsc::Receiver<PollCommand>,
) {
    loop {
        while let Ok(cmd) = rx_cmd.try_recv() {
            match cmd {
                PollCommand::SetConfig(c) => config = c,
                PollCommand::FetchHosts(base_url) => {
                    match ureq::get(&format!("{base_url}/api/hosts")).call() {
                        Ok(resp) => {
                            if let Ok(hosts) = resp.into_json::<Vec<serde_json::Value>>() {
                                let list: Vec<ClientHostInfo> = hosts
                                    .iter()
                                    .map(|h| ClientHostInfo {
                                        id: h["id"].as_i64().unwrap_or(0),
                                        name: h["name"]
                                            .as_str()
                                            .unwrap_or("?")
                                            .to_string(),
                                    })
                                    .collect();
                                tx.send(ServerMessage::HostList(list)).ok();
                            }
                        }
                        Err(e) => {
                            tx.send(ServerMessage::Error(format!(
                                "Sin conexion: {e}"
                            )))
                            .ok();
                        }
                    }
                }
            }
        }

        if config.host_id > 0 {
            let url = format!(
                "{}/api/client/{}",
                config.base_url(),
                config.host_id
            );
            match ureq::get(&url).call() {
                Ok(resp) => {
                    if let Ok(status) = resp.into_json::<ClientStatusResponse>() {
                        tx.send(ServerMessage::Status(status)).ok();
                    }
                }
                Err(e) => {
                    tx.send(ServerMessage::Error(format!(
                        "Sin conexion al servidor: {e}"
                    )))
                    .ok();
                }
            }
        }

        std::thread::sleep(Duration::from_secs(3));
    }
}
