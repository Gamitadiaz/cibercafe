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

        if let Some(lim) = session.time_limit_minutes {
            let remaining = (lim as i64) * 60 - elapsed;
            let rem_text = if remaining > 0 { billing::format_duration_secs(remaining) } else { "00:00:00".into() };
            let rem_color = if remaining <= 300 { Color32::from_rgb(255, 80, 80) } else { Color32::from_rgb(100, 255, 100) };
            ui.label(format!("Sesion prepago: {} min", lim));
            ui.label(RichText::new(format!("Restante: {}", rem_text)).monospace().size(24.0).color(rem_color));
            if remaining <= 300 && remaining > 0 {
                ui.colored_label(Color32::from_rgb(255, 80, 80), "La sesion esta por terminar!");
            }
        } else {
            ui.label(RichText::new(billing::format_duration_secs(elapsed)).monospace().size(28.0));
        }

        if let Some(ref r) = rate {
            let cost = billing::current_cost(r, session.start_time);
            ui.label(RichText::new(billing::format_currency(cost)).size(22.0).color(Color32::from_rgb(255, 235, 59)));
        }

        ui.add_space(12.0);
        if ui.button(RichText::new("Finalizar y Cobrar").size(16.0).color(Color32::from_rgb(239, 83, 80))).clicked() {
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

                ui.add_space(8.0);
                ui.label("Tiempo limite (minutos, vacio = ilimitado):");
                ui.text_edit_singleline(&mut self.new_session_time_limit);

                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Iniciar").size(15.0)).clicked() {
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

    pub(super) fn render_receipt_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_receipt { return; }
        let Some(receipt) = &self.last_receipt else { self.show_receipt = false; return; };
        let receipt_text = receipt.clone();

        let mut open = true;
        egui::Window::new("Recibo")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    ui.monospace(&receipt_text);
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Imprimir").clicked() {
                        print_receipt(&receipt_text);
                    }
                    if ui.button("Cerrar").clicked() {
                        self.show_receipt = false;
                    }
                });
            });

        if !open { self.show_receipt = false; }
    }

    pub(super) fn render_admin_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Administracion");
            ui.add_space(12.0);

            // --- Zones ---
            ui.heading(RichText::new("Zonas").size(18.0));
            egui::Grid::new("zones_grid").striped(true).show(ui, |ui| {
                ui.label(RichText::new("ID").strong());
                ui.label(RichText::new("Nombre").strong());
                ui.label(RichText::new("PCs").strong());
                ui.end_row();
                for g in &self.host_groups.clone() {
                    let pc_count = self.hosts.iter().filter(|h| h.group_id == g.id).count();
                    ui.label(g.id.to_string());
                    ui.label(&g.name);
                    ui.label(pc_count.to_string());
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Nueva zona:");
                ui.text_edit_singleline(&mut self.new_zone_name);
                if ui.button("Crear").clicked() && !self.new_zone_name.is_empty() {
                    self.db.create_host_group(&self.new_zone_name);
                    self.new_zone_name.clear();
                    self.refresh_data();
                    self.set_status("Zona creada");
                }
            });

            ui.add_space(16.0);
            ui.separator();

            // --- PCs ---
            ui.heading(RichText::new("PCs / Equipos").size(18.0));
            egui::Grid::new("pcs_grid").striped(true).show(ui, |ui| {
                ui.label(RichText::new("ID").strong());
                ui.label(RichText::new("Nombre").strong());
                ui.label(RichText::new("Zona").strong());
                ui.label(RichText::new("Estado").strong());
                ui.end_row();
                for h in &self.hosts.clone() {
                    let zone = self.host_groups.iter().find(|g| g.id == h.group_id).map(|g| g.name.as_str()).unwrap_or("?");
                    ui.label(h.id.to_string());
                    ui.label(&h.name);
                    ui.label(zone);
                    ui.label(h.state.as_str());
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Nueva PC:");
                ui.text_edit_singleline(&mut self.new_pc_name);
                ui.label("Zona:");
                egui::ComboBox::from_id_salt("pc_zone_sel")
                    .selected_text(self.host_groups.get(self.new_pc_zone_idx).map(|g| g.name.as_str()).unwrap_or("--"))
                    .show_ui(ui, |ui| {
                        for (i, g) in self.host_groups.iter().enumerate() {
                            ui.selectable_value(&mut self.new_pc_zone_idx, i, &g.name);
                        }
                    });
                if ui.button("Crear").clicked() && !self.new_pc_name.is_empty() && !self.host_groups.is_empty() {
                    let gid = self.host_groups[self.new_pc_zone_idx.min(self.host_groups.len()-1)].id;
                    self.db.create_host(&self.new_pc_name, gid);
                    self.new_pc_name.clear();
                    self.refresh_data();
                    self.set_status("PC creada");
                }
            });

            ui.add_space(16.0);
            ui.separator();

            // --- Rates ---
            ui.heading(RichText::new("Tarifas").size(18.0));
            egui::Grid::new("rates_grid").striped(true).show(ui, |ui| {
                ui.label(RichText::new("ID").strong());
                ui.label(RichText::new("Nombre").strong());
                ui.label(RichText::new("$/hora").strong());
                ui.label(RichText::new("Min. min").strong());
                ui.end_row();
                for r in &self.bill_rates.clone() {
                    ui.label(r.id.to_string());
                    ui.label(&r.name);
                    ui.label(billing::format_currency(r.price_per_hour));
                    ui.label(r.minimum_minutes.to_string());
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Nueva tarifa:");
                ui.text_edit_singleline(&mut self.new_rate_name);
                ui.label("$/hr:");
                ui.add(egui::TextEdit::singleline(&mut self.new_rate_price).desired_width(60.0));
                ui.label("Min:");
                ui.add(egui::TextEdit::singleline(&mut self.new_rate_min).desired_width(40.0));
                if ui.button("Crear").clicked() && !self.new_rate_name.is_empty() {
                    if let Ok(price) = self.new_rate_price.parse::<rust_decimal::Decimal>() {
                        let min_min = self.new_rate_min.parse().unwrap_or(10);
                        self.db.create_bill_rate(&self.new_rate_name, price, min_min);
                        self.new_rate_name.clear();
                        self.new_rate_price.clear();
                        self.new_rate_min = "10".into();
                        self.refresh_data();
                        self.set_status("Tarifa creada");
                    }
                }
            });
        });
    }
}

fn print_receipt(text: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let path = std::env::temp_dir().join("cybercafe_receipt.txt");
        if std::fs::write(&path, text).is_ok() {
            std::process::Command::new("notepad")
                .arg("/p")
                .arg(&path)
                .creation_flags(0x08000000)
                .spawn()
                .ok();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = text;
    }
}
