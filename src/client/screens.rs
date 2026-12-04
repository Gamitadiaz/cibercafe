use eframe::egui;
use super::{CyberCafeClient, ClientScreen, PollCommand};

pub fn render_config(app: &mut CyberCafeClient, ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.heading(egui::RichText::new("CiberCafe - Configurar Cliente").size(24.0).strong());
            ui.add_space(20.0);

            if let Some(err) = &app.error_msg {
                ui.colored_label(egui::Color32::from_rgb(233, 69, 96), err);
                ui.add_space(10.0);
            }

            egui::Frame::default()
                .inner_margin(egui::Margin::same(20))
                .corner_radius(egui::CornerRadius::same(8))
                .stroke(egui::Stroke::new(1.0_f32, egui::Color32::GRAY))
                .show(ui, |ui| {
                    ui.set_width(350.0);

                    ui.label("IP del servidor:");
                    ui.text_edit_singleline(&mut app.config_ip_buf);
                    ui.add_space(8.0);

                    ui.label("Puerto:");
                    ui.text_edit_singleline(&mut app.config_port_buf);
                    ui.add_space(15.0);

                    if ui
                        .add_sized(
                            [350.0, 35.0],
                            egui::Button::new("Buscar equipos en el servidor"),
                        )
                        .clicked()
                    {
                        let port = app.config_port_buf.parse::<u16>().unwrap_or(8080);
                        let base = format!("http://{}:{}", app.config_ip_buf.trim(), port);
                        app.tx_cmd.send(PollCommand::FetchHosts(base)).ok();
                    }

                    if !app.available_hosts.is_empty() {
                        ui.add_space(15.0);
                        ui.label("Selecciona que PC es esta maquina:");

                        egui::ComboBox::from_id_salt("host_select")
                            .width(350.0)
                            .selected_text(
                                app.available_hosts
                                    .get(app.selected_host_idx)
                                    .map(|h| h.name.as_str())
                                    .unwrap_or("Seleccionar..."),
                            )
                            .show_ui(ui, |ui| {
                                for (i, host) in app.available_hosts.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut app.selected_host_idx,
                                        i,
                                        &host.name,
                                    );
                                }
                            });

                        ui.add_space(15.0);
                        if ui
                            .add_sized(
                                [350.0, 40.0],
                                egui::Button::new(
                                    egui::RichText::new("Guardar y Conectar").size(16.0),
                                ),
                            )
                            .clicked()
                        {
                            if let Some(host) = app.available_hosts.get(app.selected_host_idx) {
                                app.config.server_ip =
                                    app.config_ip_buf.trim().to_string();
                                app.config.server_port =
                                    app.config_port_buf.parse().unwrap_or(8080);
                                app.config.host_id = host.id;
                                app.config.host_name = host.name.clone();
                                app.config.save();
                                app.tx_cmd
                                    .send(PollCommand::SetConfig(app.config.clone()))
                                    .ok();
                                app.screen = ClientScreen::Locked;
                            }
                        }
                    }
                });
        });
    });
}

pub fn render_lock(app: &mut CyberCafeClient, ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));

    let dark_bg = egui::Color32::from_rgb(26, 26, 46);
    let accent = egui::Color32::from_rgb(233, 69, 96);

    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(dark_bg))
        .show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let center = rect.center();

            ui.painter().text(
                egui::pos2(center.x, center.y - 100.0),
                egui::Align2::CENTER_CENTER,
                "CiberCafe",
                egui::FontId::proportional(60.0),
                accent,
            );

            let host_text = if app.config.host_name.is_empty() {
                format!("PC #{}", app.config.host_id)
            } else {
                app.config.host_name.clone()
            };
            ui.painter().text(
                egui::pos2(center.x, center.y - 30.0),
                egui::Align2::CENTER_CENTER,
                &host_text,
                egui::FontId::proportional(36.0),
                egui::Color32::WHITE,
            );

            ui.painter().text(
                egui::pos2(center.x, center.y + 30.0),
                egui::Align2::CENTER_CENTER,
                "Equipo bloqueado",
                egui::FontId::proportional(24.0),
                egui::Color32::from_rgb(200, 200, 200),
            );

            ui.painter().text(
                egui::pos2(center.x, center.y + 70.0),
                egui::Align2::CENTER_CENTER,
                "Solicite acceso en el mostrador",
                egui::FontId::proportional(18.0),
                egui::Color32::from_rgb(150, 150, 150),
            );

            let now = chrono::Local::now().format("%H:%M:%S").to_string();
            ui.painter().text(
                egui::pos2(center.x, center.y + 130.0),
                egui::Align2::CENTER_CENTER,
                &now,
                egui::FontId::proportional(28.0),
                egui::Color32::from_rgb(100, 100, 120),
            );

            if let Some(err) = &app.error_msg {
                ui.painter().text(
                    egui::pos2(center.x, rect.max.y - 50.0),
                    egui::Align2::CENTER_CENTER,
                    err,
                    egui::FontId::proportional(13.0),
                    egui::Color32::from_rgb(255, 100, 100),
                );
            }

            ui.painter().text(
                egui::pos2(center.x, rect.max.y - 25.0),
                egui::Align2::CENTER_CENTER,
                &format!(
                    "Conectado a {}:{}",
                    app.config.server_ip, app.config.server_port
                ),
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(80, 80, 100),
            );
        });
}

pub fn render_active(app: &mut CyberCafeClient, ctx: &egui::Context) {
    egui::CentralPanel::default().show(ctx, |ui| {
        if let Some(st) = &app.status {
            if let Some(session) = &st.session {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.heading(
                        egui::RichText::new(&format!(
                            "Bienvenido, {}",
                            session.user_name
                        ))
                        .size(24.0),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(&format!(
                            "Tiempo: {}",
                            session.elapsed_fmt
                        ))
                        .size(36.0)
                        .strong(),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(&format!("Costo: {}", session.cost))
                            .size(28.0),
                    );
                    ui.add_space(5.0);
                    ui.label(
                        egui::RichText::new(&format!(
                            "Tarifa: {}",
                            session.rate_name
                        ))
                        .size(16.0)
                        .weak(),
                    );

                    if let Some(remaining) = session.remaining_secs {
                        ui.add_space(10.0);
                        let mins = remaining / 60;
                        let secs = remaining % 60;
                        let time_text = format!("Tiempo restante: {:02}:{:02}", mins, secs);
                        if remaining <= 300 {
                            ui.label(egui::RichText::new(&time_text).size(28.0).color(egui::Color32::from_rgb(233, 69, 96)).strong());
                            ui.add_space(5.0);
                            ui.label(egui::RichText::new("Tu sesion esta por terminar!").size(20.0).color(egui::Color32::from_rgb(255, 235, 59)));
                        } else {
                            ui.label(egui::RichText::new(&time_text).size(22.0).color(egui::Color32::from_rgb(100, 200, 100)));
                        }
                    }
                });
            }

            if let Some(warning) = &st.warning {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(warning).size(18.0).color(egui::Color32::from_rgb(255, 100, 100)));
                });
            }
        }
    });
}
