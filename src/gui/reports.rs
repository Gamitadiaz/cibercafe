use eframe::egui::{self, Color32, RichText};

use crate::billing;
use super::CyberCafeApp;

impl CyberCafeApp {
    pub(super) fn render_reports_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Reportes del Día");
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Fecha:");
            ui.text_edit_singleline(&mut self.report_date);
            if ui.button("Hoy").clicked() {
                self.report_date = chrono::Local::now().format("%Y-%m-%d").to_string();
            }
            if ui.button("Generar").clicked() {
                self.cached_report = Some(self.db.get_daily_report(&self.report_date));
            }
        });

        ui.add_space(12.0);

        if let Some(ref report) = self.cached_report {
            egui::Grid::new("report_grid").striped(true).min_col_width(200.0).show(ui, |ui| {
                ui.label("Sesiones completadas:");
                ui.label(RichText::new(report.total_sessions.to_string()).strong());
                ui.end_row();

                ui.label("Ingresos por sesiones:");
                ui.label(RichText::new(billing::format_currency(report.total_session_revenue))
                    .color(Color32::from_rgb(76, 175, 80)));
                ui.end_row();

                ui.label("Ventas de productos:");
                ui.label(RichText::new(billing::format_currency(report.total_product_sales))
                    .color(Color32::from_rgb(33, 150, 243)));
                ui.end_row();

                ui.label("Recargas de saldo:");
                ui.label(RichText::new(billing::format_currency(report.total_top_ups))
                    .color(Color32::from_rgb(255, 183, 77)));
                ui.end_row();

                ui.label("Descuentos aplicados:");
                ui.label(RichText::new(format!("-{}", billing::format_currency(report.total_discounts)))
                    .color(Color32::from_rgb(239, 83, 80)));
                ui.end_row();

                ui.separator();
                ui.separator();
                ui.end_row();

                ui.label(RichText::new("TOTAL INGRESOS:").strong().size(16.0));
                ui.label(RichText::new(billing::format_currency(report.total_revenue))
                    .strong().size(18.0).color(Color32::from_rgb(255, 235, 59)));
                ui.end_row();
            });
        } else {
            ui.label("Presiona 'Generar' para ver el reporte del día.");
        }
    }

    pub(super) fn render_users_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Usuarios");
            ui.separator();
            if ui.button("+ Nuevo Usuario").clicked() {
                self.show_new_user = true;
                self.new_user_name.clear();
                self.new_user_username.clear();
            }
        });
        ui.separator();

        egui::ScrollArea::vertical().id_salt("users_scroll").show(ui, |ui| {
            egui::Grid::new("users_grid").striped(true).min_col_width(100.0).show(ui, |ui| {
                ui.label(RichText::new("Nombre").strong());
                ui.label(RichText::new("Username").strong());
                ui.label(RichText::new("Saldo").strong());
                ui.label(RichText::new("Tipo").strong());
                ui.label(RichText::new("Acciones").strong());
                ui.end_row();

                let users = self.users.clone();
                for user in &users {
                    ui.label(&user.display_name);
                    ui.label(&user.username);
                    ui.label(RichText::new(billing::format_currency(user.balance))
                        .color(if user.balance > rust_decimal::Decimal::ZERO {
                            Color32::from_rgb(76, 175, 80)
                        } else {
                            Color32::GRAY
                        }));
                    ui.label(if user.is_guest { "Invitado" } else { "Regular" });

                    if !user.is_guest {
                        if ui.button("+ Recarga").clicked() {
                            self.topup_user_id = Some(user.id);
                            self.topup_amount_str.clear();
                            self.show_topup = true;
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
    }

    pub(super) fn render_topup_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_topup { return; }

        let mut open = true;
        egui::Window::new("Recargar Saldo")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(280.0);

                if let Some(uid) = self.topup_user_id {
                    if let Some(user) = self.users.iter().find(|u| u.id == uid) {
                        ui.label(format!("Usuario: {}", user.display_name));
                        ui.label(format!("Saldo actual: {}", billing::format_currency(user.balance)));
                    }
                }

                ui.add_space(8.0);
                ui.label("Monto a recargar ($):");
                ui.text_edit_singleline(&mut self.topup_amount_str);
                ui.add_space(8.0);

                // Quick amounts
                ui.horizontal(|ui| {
                    for amt in [20, 50, 100, 200] {
                        if ui.button(format!("${amt}")).clicked() {
                            self.topup_amount_str = amt.to_string();
                        }
                    }
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Recargar").size(15.0)).clicked() {
                        self.do_topup();
                    }
                    if ui.button("Cancelar").clicked() {
                        self.show_topup = false;
                    }
                });
            });

        if !open { self.show_topup = false; }
    }

    fn do_topup(&mut self) {
        let Some(uid) = self.topup_user_id else { return };
        let Some(ref op) = self.current_operator else { return };
        let op_id = op.id;

        let amount = match rust_decimal::Decimal::from_str_exact(&self.topup_amount_str) {
            Ok(a) if a > rust_decimal::Decimal::ZERO => a,
            _ => {
                self.set_status("Monto inválido");
                return;
            }
        };

        self.db.topup_balance(uid, amount, op_id);
        self.db.record_payment(None, uid, amount, "Recarga", op_id);
        self.show_topup = false;
        self.refresh_data();
        self.set_status(format!("Recarga de {} aplicada", billing::format_currency(amount)));
    }
}
