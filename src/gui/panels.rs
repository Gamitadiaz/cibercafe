use eframe::egui::{self, Color32, RichText};

use crate::billing;
use crate::models::*;
use super::CyberCafeApp;

impl CyberCafeApp {
    pub(super) fn render_side_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("control_panel")
            .default_width(260.0)
            .min_width(220.0)
            .show(ctx, |ui| {
                ui.heading("Control");
                ui.separator();

                match self.selected_host {
                    Some(host_id) => {
                        let host = self.hosts.iter().find(|h| h.id == host_id).cloned();
                        let session = self.active_sessions.iter()
                            .find(|s| s.host_id == host_id).cloned();

                        if let Some(host) = host {
                            ui.heading(&host.name);
                            ui.label(format!("Estado: {}", host.state.as_str()));
                            ui.separator();

                            match session {
                                Some(sess) => self.render_active_session_info(ui, &sess),
                                None if host.state == HostState::Free => {
                                    if ui.button(RichText::new("▶ Iniciar Sesión").size(16.0)).clicked() {
                                        self.show_new_session = true;
                                        self.new_session_user_idx = 0;
                                        self.new_session_rate_idx = 0;
                                    }
                                }
                                _ => {
                                    ui.label("PC no disponible");
                                }
                            }
                        }
                    }
                    None => {
                        ui.label("Selecciona una PC del mapa");
                    }
                }

                ui.add_space(20.0);
                ui.separator();
                ui.heading("Acciones");
                if ui.button("+ Nuevo Usuario").clicked() {
                    self.show_new_user = true;
                    self.new_user_name.clear();
                    self.new_user_username.clear();
                }
            });
    }

    fn render_active_session_info(&mut self, ui: &mut egui::Ui, session: &Session) {
        let user_name = self.user_by_id(session.user_id)
            .map(|u| u.display_name.clone())
            .unwrap_or("?".into());
        let rate = self.rate_by_id(session.bill_rate_id).cloned();

        ui.label(format!("Usuario: {user_name}"));

        if let Some(ref r) = rate {
            ui.label(format!("Tarifa: {} ({}/hr)", r.name, billing::format_currency(r.price_per_hour)));
        }

        let elapsed = billing::elapsed_seconds(session.start_time);
        ui.add_space(8.0);
        ui.label(RichText::new(billing::format_duration_secs(elapsed)).monospace().size(28.0));

        if let Some(ref r) = rate {
            let cost = billing::current_cost(r, session.start_time);
            ui.label(RichText::new(billing::format_currency(cost)).size(22.0).color(Color32::from_rgb(255, 235, 59)));
        }

        ui.add_space(12.0);
        if ui.button(RichText::new("⏹ Finalizar y Cobrar").size(16.0).color(Color32::from_rgb(239, 83, 80))).clicked() {
            self.show_end_session = true;
        }
    }

    pub(super) fn render_dialogs(&mut self, ctx: &egui::Context) {
        self.render_new_session_dialog(ctx);
        self.render_end_session_dialog(ctx);
        self.render_new_user_dialog(ctx);
    }

    fn render_new_session_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_new_session { return; }

        let mut open = true;
        egui::Window::new("Iniciar Sesión")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(300.0);

                ui.label("Usuario:");
                egui::ComboBox::from_id_salt("user_select")
                    .selected_text(
                        self.users.get(self.new_session_user_idx)
                            .map(|u| u.display_name.as_str())
                            .unwrap_or("--")
                    )
                    .show_ui(ui, |ui| {
                        for (i, user) in self.users.iter().enumerate() {
                            let label = if user.is_guest {
                                format!("{} (invitado)", user.display_name)
                            } else {
                                user.display_name.clone()
                            };
                            ui.selectable_value(&mut self.new_session_user_idx, i, label);
                        }
                    });

                ui.add_space(8.0);
                ui.label("Tarifa:");
                egui::ComboBox::from_id_salt("rate_select")
                    .selected_text(
                        self.bill_rates.get(self.new_session_rate_idx)
                            .map(|r| format!("{} — {}/hr", r.name, billing::format_currency(r.price_per_hour)))
                            .unwrap_or("--".into())
                    )
                    .show_ui(ui, |ui| {
                        for (i, rate) in self.bill_rates.iter().enumerate() {
                            let label = format!("{} — {}/hr (mín {} min)",
                                rate.name, billing::format_currency(rate.price_per_hour), rate.minimum_minutes);
                            ui.selectable_value(&mut self.new_session_rate_idx, i, label);
                        }
                    });

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("▶ Iniciar").size(15.0)).clicked() {
                        self.do_start_session();
                    }
                    if ui.button("Cancelar").clicked() {
                        self.show_new_session = false;
                    }
                });
            });

        if !open { self.show_new_session = false; }
    }

    fn render_end_session_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_end_session { return; }

        let Some(host_id) = self.selected_host else {
            self.show_end_session = false;
            return;
        };
        let session = self.active_sessions.iter().find(|s| s.host_id == host_id).cloned();
        let Some(session) = session else {
            self.show_end_session = false;
            return;
        };

        let user_name = self.user_by_id(session.user_id)
            .map(|u| u.display_name.clone())
            .unwrap_or("?".into());
        let rate = self.rate_by_id(session.bill_rate_id).cloned();
        let elapsed = billing::elapsed_seconds(session.start_time);
        let cost = rate.as_ref()
            .map(|r| billing::current_cost(r, session.start_time))
            .unwrap_or_default();

        let mut open = true;
        egui::Window::new("Finalizar Sesión")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(300.0);

                ui.label(format!("Usuario: {user_name}"));
                ui.label(format!("Tiempo: {}", billing::format_duration_secs(elapsed)));

                if let Some(ref r) = rate {
                    ui.label(format!("Tarifa: {} ({}/hr)", r.name, billing::format_currency(r.price_per_hour)));
                }

                ui.add_space(8.0);
                ui.heading(RichText::new(format!("Total: {}", billing::format_currency(cost)))
                    .color(Color32::from_rgb(255, 235, 59)));
                ui.add_space(8.0);

                ui.label("Método de pago: Efectivo");

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("💰 Cobrar y Finalizar").size(15.0)).clicked() {
                        self.do_end_session();
                    }
                    if ui.button("Cancelar").clicked() {
                        self.show_end_session = false;
                    }
                });
            });

        if !open { self.show_end_session = false; }
    }

    fn render_new_user_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_new_user { return; }

        let mut open = true;
        egui::Window::new("Nuevo Usuario")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(300.0);

                ui.label("Nombre:");
                ui.text_edit_singleline(&mut self.new_user_name);
                ui.add_space(8.0);

                ui.label("Username:");
                ui.text_edit_singleline(&mut self.new_user_username);
                ui.add_space(12.0);

                ui.horizontal(|ui| {
                    if ui.button("Crear").clicked() {
                        self.do_create_user();
                    }
                    if ui.button("Cancelar").clicked() {
                        self.show_new_user = false;
                    }
                });
            });

        if !open { self.show_new_user = false; }
    }
}
