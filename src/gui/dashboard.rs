use eframe::egui::{self, Color32, RichText, Vec2};

use crate::billing;
use crate::models::*;
use super::CyberCafeApp;

const CARD_SIZE: Vec2 = Vec2::new(140.0, 120.0);

fn state_color(state: HostState) -> Color32 {
    match state {
        HostState::Free => Color32::from_rgb(56, 142, 60),
        HostState::Occupied => Color32::from_rgb(211, 47, 47),
        HostState::Offline => Color32::from_rgb(97, 97, 97),
    }
}

fn state_color_hover(state: HostState) -> Color32 {
    match state {
        HostState::Free => Color32::from_rgb(76, 175, 80),
        HostState::Occupied => Color32::from_rgb(239, 83, 80),
        HostState::Offline => Color32::from_rgb(130, 130, 130),
    }
}

impl CyberCafeApp {
    pub(super) fn render_login(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() / 3.0);
                ui.heading(RichText::new("🖥 CiberCafe").size(32.0));
                ui.add_space(20.0);

                ui.set_max_width(300.0);

                ui.label("Usuario:");
                let user_re = ui.text_edit_singleline(&mut self.login_user);
                ui.add_space(8.0);

                ui.label("Contraseña:");
                let pass_re = ui.add(egui::TextEdit::singleline(&mut self.login_pass).password(true));
                ui.add_space(12.0);

                let enter = user_re.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    || pass_re.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

                if ui.button(RichText::new("Iniciar Sesión").size(16.0)).clicked() || enter {
                    self.do_login();
                }

                if !self.login_error.is_empty() {
                    ui.add_space(8.0);
                    ui.colored_label(Color32::from_rgb(239, 83, 80), &self.login_error);
                }

                ui.add_space(20.0);
                ui.label(RichText::new("admin / admin").weak().small());
            });
        });
    }

    pub(super) fn render_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(RichText::new("🖥 CiberCafe").strong());
                ui.separator();

                if let Some(ref op) = self.current_operator {
                    ui.label(format!("Operador: {}", op.display_name));
                }
                ui.separator();

                let total = self.db.get_shift_total(
                    self.current_operator.as_ref().map(|o| o.id).unwrap_or(0)
                );
                ui.label(format!("Caja del día: {}", billing::format_currency(total)));

                ui.separator();
                let active_count = self.active_sessions.len();
                let total_count = self.hosts.len();
                ui.label(format!("PCs activas: {active_count}/{total_count}"));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cerrar Sesión").clicked() {
                        self.current_operator = None;
                        self.screen = super::Screen::Login;
                        self.selected_host = None;
                    }
                    ui.separator();
                    let now = chrono::Local::now();
                    ui.label(now.format("%H:%M:%S").to_string());
                });
            });

            // Tab navigation
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active_tab, super::Tab::PCs, "PCs");
                ui.selectable_value(&mut self.active_tab, super::Tab::POS, "Punto de Venta");
                ui.selectable_value(&mut self.active_tab, super::Tab::Users, "Usuarios");
                ui.selectable_value(&mut self.active_tab, super::Tab::Reports, "Reportes");
                ui.selectable_value(&mut self.active_tab, super::Tab::Admin, "Admin");
            });

            if !self.status_message.is_empty() {
                ui.colored_label(Color32::from_rgb(76, 175, 80), &self.status_message);
            }
        });
    }

    pub(super) fn render_dashboard(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for group in &self.host_groups.clone() {
                    ui.add_space(8.0);
                    ui.heading(&group.name);
                    ui.separator();

                    let hosts_in_group: Vec<Host> = self.hosts.iter()
                        .filter(|h| h.group_id == group.id)
                        .cloned()
                        .collect();

                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                        for host in &hosts_in_group {
                            self.render_host_card(ui, host);
                        }
                    });
                }
            });
        });
    }

    fn render_host_card(&mut self, ui: &mut egui::Ui, host: &Host) {
        let is_selected = self.selected_host == Some(host.id);
        let session = self.active_sessions.iter().find(|s| s.host_id == host.id);

        let (rect, response) = ui.allocate_exact_size(CARD_SIZE, egui::Sense::click());

        if response.clicked() {
            self.selected_host = Some(host.id);
            self.show_new_session = false;
            self.show_end_session = false;
        }

        if ui.is_rect_visible(rect) {
            let bg = if response.hovered() {
                state_color_hover(host.state)
            } else {
                state_color(host.state)
            };

            let rounding = egui::CornerRadius::same(10);
            ui.painter().rect_filled(rect, rounding, bg);

            if is_selected {
                ui.painter().rect_stroke(rect, rounding, egui::Stroke::new(3.0_f32, Color32::WHITE), egui::StrokeKind::Outside);
            }

            let text_color = Color32::WHITE;
            let pad = 8.0;
            let top = rect.min + egui::vec2(pad, pad);

            ui.painter().text(
                top,
                egui::Align2::LEFT_TOP,
                &host.name,
                egui::FontId::proportional(18.0),
                text_color,
            );

            ui.painter().text(
                top + egui::vec2(0.0, 22.0),
                egui::Align2::LEFT_TOP,
                host.state.as_str(),
                egui::FontId::proportional(12.0),
                Color32::from_white_alpha(200),
            );

            if let Some(sess) = session {
                let user_name = self.users.iter()
                    .find(|u| u.id == sess.user_id)
                    .map(|u| u.display_name.as_str())
                    .unwrap_or("?");

                ui.painter().text(
                    top + egui::vec2(0.0, 42.0),
                    egui::Align2::LEFT_TOP,
                    user_name,
                    egui::FontId::proportional(13.0),
                    text_color,
                );

                let elapsed = billing::elapsed_seconds(sess.start_time);

                let time_text = if let Some(lim) = sess.time_limit_minutes {
                    let remaining = (lim as i64) * 60 - elapsed;
                    if remaining > 0 {
                        billing::format_duration_secs(remaining)
                    } else {
                        "00:00:00".into()
                    }
                } else {
                    billing::format_duration_secs(elapsed)
                };

                let time_color = if sess.time_limit_minutes.is_some() {
                    let remaining = (sess.time_limit_minutes.unwrap() as i64) * 60 - elapsed;
                    if remaining <= 300 { Color32::from_rgb(255, 80, 80) }
                    else { Color32::from_rgb(100, 255, 100) }
                } else {
                    Color32::from_rgb(255, 255, 100)
                };

                ui.painter().text(
                    top + egui::vec2(0.0, 58.0),
                    egui::Align2::LEFT_TOP,
                    &time_text,
                    egui::FontId::monospace(15.0),
                    time_color,
                );

                if let Some(rate) = self.bill_rates.iter().find(|r| r.id == sess.bill_rate_id) {
                    let cost = billing::current_cost(rate, sess.start_time);
                    ui.painter().text(
                        top + egui::vec2(0.0, 78.0),
                        egui::Align2::LEFT_TOP,
                        billing::format_currency(cost),
                        egui::FontId::proportional(13.0),
                        Color32::from_rgb(255, 235, 59),
                    );
                }

                if sess.time_limit_minutes.is_some() {
                    ui.painter().text(
                        top + egui::vec2(0.0, 95.0),
                        egui::Align2::LEFT_TOP,
                        format!("{}min", sess.time_limit_minutes.unwrap()),
                        egui::FontId::proportional(10.0),
                        Color32::from_white_alpha(150),
                    );
                }
            }
        }
    }
}
