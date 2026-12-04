mod dashboard;
mod panels;
mod pos;
mod reports;

use crate::billing;
use crate::db::Database;
use crate::models::*;
use pos::PaymentMethod;

pub struct CyberCafeApp {
    pub db: Database,
    pub screen: Screen,
    pub active_tab: Tab,

    // Auth
    pub login_user: String,
    pub login_pass: String,
    pub login_error: String,
    pub current_operator: Option<Operator>,

    // Data (cached from DB)
    pub host_groups: Vec<HostGroup>,
    pub hosts: Vec<Host>,
    pub users: Vec<User>,
    pub bill_rates: Vec<BillRate>,
    pub active_sessions: Vec<Session>,
    pub products: Vec<Product>,
    pub product_categories: Vec<ProductCategory>,
    pub discounts: Vec<Discount>,

    // UI state — PCs
    pub selected_host: Option<i64>,
    pub show_new_session: bool,
    pub show_end_session: bool,
    pub show_new_user: bool,
    pub new_session_user_idx: usize,
    pub new_session_rate_idx: usize,
    pub new_user_name: String,
    pub new_user_username: String,
    pub status_message: String,
    pub status_timer: f32,

    // UI state — POS
    pub cart: Vec<CartItem>,
    pub pos_selected_category: Option<i64>,
    pub pos_selected_discount: Option<i64>,
    pub pos_payment_method: PaymentMethod,

    // UI state — Users / balance
    pub show_topup: bool,
    pub topup_user_id: Option<i64>,
    pub topup_amount_str: String,

    // UI state — Reports
    pub report_date: String,
    pub cached_report: Option<DailyReport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Login,
    Dashboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    PCs,
    POS,
    Users,
    Reports,
}

impl CyberCafeApp {
    pub fn new(db: Database) -> Self {
        let host_groups = db.get_host_groups();
        let hosts = db.get_hosts();
        let users = db.get_users();
        let bill_rates = db.get_bill_rates();
        let active_sessions = db.get_active_sessions();
        let products = db.get_products();
        let product_categories = db.get_product_categories();
        let discounts = db.get_discounts();

        Self {
            db,
            screen: Screen::Login,
            active_tab: Tab::PCs,
            login_user: String::new(),
            login_pass: String::new(),
            login_error: String::new(),
            current_operator: None,
            host_groups,
            hosts,
            users,
            bill_rates,
            active_sessions,
            products,
            product_categories,
            discounts,
            selected_host: None,
            show_new_session: false,
            show_end_session: false,
            show_new_user: false,
            new_session_user_idx: 0,
            new_session_rate_idx: 0,
            new_user_name: String::new(),
            new_user_username: String::new(),
            status_message: String::new(),
            status_timer: 0.0,
            cart: Vec::new(),
            pos_selected_category: None,
            pos_selected_discount: None,
            pos_payment_method: PaymentMethod::Cash,
            show_topup: false,
            topup_user_id: None,
            topup_amount_str: String::new(),
            report_date: chrono::Local::now().format("%Y-%m-%d").to_string(),
            cached_report: None,
        }
    }

    pub fn refresh_data(&mut self) {
        self.hosts = self.db.get_hosts();
        self.active_sessions = self.db.get_active_sessions();
        self.users = self.db.get_users();
    }

    pub fn session_for_host(&self, host_id: i64) -> Option<&Session> {
        self.active_sessions.iter().find(|s| s.host_id == host_id)
    }

    pub fn user_by_id(&self, user_id: i64) -> Option<&User> {
        self.users.iter().find(|u| u.id == user_id)
    }

    pub fn rate_by_id(&self, rate_id: i64) -> Option<&BillRate> {
        self.bill_rates.iter().find(|r| r.id == rate_id)
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_timer = 4.0;
    }

    fn do_login(&mut self) {
        match self.db.authenticate(&self.login_user, &self.login_pass) {
            Some(op) => {
                self.current_operator = Some(op);
                self.screen = Screen::Dashboard;
                self.login_error.clear();
                self.login_pass.clear();
                self.refresh_data();
            }
            None => {
                self.login_error = "Usuario o contraseña incorrectos".into();
            }
        }
    }

    fn do_start_session(&mut self) {
        if self.users.is_empty() || self.bill_rates.is_empty() { return; }
        let Some(host_id) = self.selected_host else { return };
        let Some(ref op) = self.current_operator else { return };

        let idx_u = self.new_session_user_idx.min(self.users.len() - 1);
        let idx_r = self.new_session_rate_idx.min(self.bill_rates.len() - 1);
        let user_id = self.users[idx_u].id;
        let user_display = self.users[idx_u].display_name.clone();
        let rate_id = self.bill_rates[idx_r].id;

        self.db.start_session(user_id, host_id, op.id, rate_id);
        self.show_new_session = false;
        self.refresh_data();

        let host_name = self.hosts.iter().find(|h| h.id == host_id)
            .map(|h| h.name.clone()).unwrap_or_default();
        self.set_status(format!("Sesión iniciada: {} en {}", user_display, host_name));
    }

    fn do_end_session(&mut self) {
        let Some(host_id) = self.selected_host else { return };
        let Some(ref op) = self.current_operator else { return };

        if let Some(session) = self.active_sessions.iter().find(|s| s.host_id == host_id).cloned() {
            let rate = self.rate_by_id(session.bill_rate_id).cloned();
            let cost = rate.map(|r| billing::current_cost(&r, session.start_time))
                .unwrap_or_default();

            self.db.end_session(session.id, cost);
            self.db.record_payment(Some(session.id), session.user_id, cost, "Efectivo", op.id);
            self.show_end_session = false;
            self.refresh_data();
            self.set_status(format!("Sesión finalizada — Cobro: {}", billing::format_currency(cost)));
        }
    }

    fn do_create_user(&mut self) {
        if self.new_user_username.is_empty() || self.new_user_name.is_empty() { return; }
        if self.db.create_user(&self.new_user_username, &self.new_user_name, false).is_some() {
            self.show_new_user = false;
            self.new_user_name.clear();
            self.new_user_username.clear();
            self.refresh_data();
            self.set_status("Usuario creado");
        }
    }
}

impl eframe::App for CyberCafeApp {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        if !self.active_sessions.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }

        if self.status_timer > 0.0 {
            self.status_timer -= ctx.input(|i| i.unstable_dt);
            if self.status_timer <= 0.0 {
                self.status_message.clear();
            }
        }

        match self.screen {
            Screen::Login => self.render_login(ctx),
            Screen::Dashboard => {
                self.render_top_bar(ctx);

                match self.active_tab {
                    Tab::PCs => {
                        self.render_side_panel(ctx);
                        self.render_dashboard(ctx);
                        self.render_dialogs(ctx);
                    }
                    Tab::POS => {
                        eframe::egui::CentralPanel::default().show(ctx, |ui| {
                            self.render_pos_tab(ui);
                        });
                    }
                    Tab::Users => {
                        eframe::egui::CentralPanel::default().show(ctx, |ui| {
                            self.render_users_tab(ui);
                        });
                        self.render_topup_dialog(ctx);
                        self.render_dialogs(ctx);
                    }
                    Tab::Reports => {
                        eframe::egui::CentralPanel::default().show(ctx, |ui| {
                            self.render_reports_tab(ui);
                        });
                    }
                }
            }
        }
    }
}
