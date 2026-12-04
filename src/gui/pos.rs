use eframe::egui::{self, Color32, RichText};

use crate::billing;
use crate::models::*;
use super::CyberCafeApp;

impl CyberCafeApp {
    pub(super) fn render_pos_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Left: product grid
            ui.vertical(|ui| {
                ui.set_min_width(500.0);
                ui.heading("Productos");
                ui.separator();

                // Category tabs
                ui.horizontal_wrapped(|ui| {
                    let cats = self.product_categories.clone();
                    if ui.selectable_label(self.pos_selected_category.is_none(), "Todos").clicked() {
                        self.pos_selected_category = None;
                    }
                    for cat in &cats {
                        if ui.selectable_label(self.pos_selected_category == Some(cat.id), &cat.name).clicked() {
                            self.pos_selected_category = Some(cat.id);
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical().id_salt("products_scroll").show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                        let products = self.products.clone();
                        for product in &products {
                            if let Some(cat_id) = self.pos_selected_category {
                                if product.category_id != cat_id { continue; }
                            }
                            self.render_product_button(ui, product);
                        }
                    });
                });
            });

            ui.separator();

            // Right: cart
            ui.vertical(|ui| {
                ui.set_min_width(280.0);
                ui.heading("Carrito");
                ui.separator();

                if self.cart.is_empty() {
                    ui.label("Carrito vacío");
                } else {
                    let mut to_remove: Option<usize> = None;
                    let cart = self.cart.clone();
                    for (i, item) in cart.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}x {}", item.quantity, item.product.name));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✕").clicked() {
                                    to_remove = Some(i);
                                }
                                ui.label(billing::format_currency(item.subtotal()));
                            });
                        });
                    }
                    if let Some(idx) = to_remove {
                        self.cart.remove(idx);
                    }

                    ui.separator();
                    let subtotal: rust_decimal::Decimal = self.cart.iter().map(|i| i.subtotal()).sum();
                    ui.label(format!("Subtotal: {}", billing::format_currency(subtotal)));

                    // Discount selector
                    if !self.discounts.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label("Descuento:");
                            egui::ComboBox::from_id_salt("pos_discount")
                                .selected_text(
                                    self.pos_selected_discount
                                        .and_then(|id| self.discounts.iter().find(|d| d.id == id))
                                        .map(|d| d.name.as_str())
                                        .unwrap_or("Ninguno")
                                )
                                .show_ui(ui, |ui| {
                                    if ui.selectable_value(&mut self.pos_selected_discount, None, "Ninguno").clicked() {}
                                    let discs = self.discounts.clone();
                                    for d in &discs {
                                        if ui.selectable_value(&mut self.pos_selected_discount, Some(d.id), &d.name).clicked() {}
                                    }
                                });
                        });
                    }

                    let discount_amt = self.calculate_cart_discount();
                    if discount_amt > rust_decimal::Decimal::ZERO {
                        ui.colored_label(Color32::from_rgb(76, 175, 80),
                            format!("Descuento: -{}", billing::format_currency(discount_amt)));
                    }

                    let total = (subtotal - discount_amt).max(rust_decimal::Decimal::ZERO);
                    ui.add_space(4.0);
                    ui.heading(RichText::new(format!("Total: {}", billing::format_currency(total)))
                        .color(Color32::from_rgb(255, 235, 59)));
                    ui.add_space(8.0);

                    // Payment method
                    ui.horizontal(|ui| {
                        ui.label("Pago:");
                        ui.selectable_value(&mut self.pos_payment_method, PaymentMethod::Cash, "Efectivo");
                        ui.selectable_value(&mut self.pos_payment_method, PaymentMethod::Balance, "Saldo");
                    });

                    ui.add_space(8.0);
                    if ui.button(RichText::new("💰 Cobrar").size(18.0)).clicked() {
                        self.do_pos_checkout();
                    }
                }

                ui.add_space(16.0);
                if !self.cart.is_empty() {
                    if ui.button("Vaciar carrito").clicked() {
                        self.cart.clear();
                        self.pos_selected_discount = None;
                    }
                }
            });
        });
    }

    fn render_product_button(&mut self, ui: &mut egui::Ui, product: &Product) {
        let size = egui::vec2(120.0, 70.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());

        if response.clicked() {
            self.add_to_cart(product.clone());
        }

        if ui.is_rect_visible(rect) {
            let bg = if product.stock <= 0 {
                Color32::from_rgb(97, 97, 97)
            } else if response.hovered() {
                Color32::from_rgb(66, 165, 245)
            } else {
                Color32::from_rgb(33, 150, 243)
            };

            ui.painter().rect_filled(rect, egui::CornerRadius::same(8), bg);

            let pad = 6.0;
            let top = rect.min + egui::vec2(pad, pad);
            ui.painter().text(top, egui::Align2::LEFT_TOP, &product.name,
                egui::FontId::proportional(13.0), Color32::WHITE);
            ui.painter().text(top + egui::vec2(0.0, 18.0), egui::Align2::LEFT_TOP,
                billing::format_currency(product.price),
                egui::FontId::proportional(15.0), Color32::from_rgb(255, 235, 59));
            ui.painter().text(top + egui::vec2(0.0, 38.0), egui::Align2::LEFT_TOP,
                format!("Stock: {}", product.stock),
                egui::FontId::proportional(11.0), Color32::from_white_alpha(180));
        }
    }

    fn add_to_cart(&mut self, product: Product) {
        if product.stock <= 0 { return; }
        if let Some(item) = self.cart.iter_mut().find(|i| i.product.id == product.id) {
            if item.quantity < product.stock {
                item.quantity += 1;
            }
        } else {
            self.cart.push(CartItem { product, quantity: 1 });
        }
    }

    fn calculate_cart_discount(&self) -> rust_decimal::Decimal {
        let Some(disc_id) = self.pos_selected_discount else { return rust_decimal::Decimal::ZERO };
        let Some(disc) = self.discounts.iter().find(|d| d.id == disc_id) else { return rust_decimal::Decimal::ZERO };
        let subtotal: rust_decimal::Decimal = self.cart.iter().map(|i| i.subtotal()).sum();

        match disc.discount_type {
            DiscountType::Percentage => subtotal * disc.value / rust_decimal::Decimal::from(100),
            DiscountType::FixedAmount => disc.value.min(subtotal),
            DiscountType::HourPackage => rust_decimal::Decimal::ZERO,
        }
    }

    fn do_pos_checkout(&mut self) {
        if self.cart.is_empty() { return; }
        let Some(ref op) = self.current_operator else { return };
        let op_id = op.id;

        let discount_amt = self.calculate_cart_discount();
        let subtotal: rust_decimal::Decimal = self.cart.iter().map(|i| i.subtotal()).sum();
        let total = (subtotal - discount_amt).max(rust_decimal::Decimal::ZERO);

        // Check balance if paying with saldo
        if self.pos_payment_method == PaymentMethod::Balance {
            if let Some(host_id) = self.selected_host {
                if let Some(sess) = self.active_sessions.iter().find(|s| s.host_id == host_id) {
                    let user = self.users.iter().find(|u| u.id == sess.user_id);
                    if let Some(u) = user {
                        if u.balance < total {
                            self.set_status("Saldo insuficiente");
                            return;
                        }
                        self.db.deduct_balance(u.id, total);
                    }
                }
            } else {
                self.set_status("Selecciona una PC con sesión activa para pagar con saldo");
                return;
            }
        }

        let session_id = self.selected_host
            .and_then(|hid| self.active_sessions.iter().find(|s| s.host_id == hid))
            .map(|s| s.id);
        let user_id = self.selected_host
            .and_then(|hid| self.active_sessions.iter().find(|s| s.host_id == hid))
            .map(|s| s.user_id);

        self.db.create_sale(user_id, session_id, op_id, &self.cart, discount_amt);

        let method = match self.pos_payment_method {
            PaymentMethod::Cash => "Efectivo",
            PaymentMethod::Balance => "Saldo",
        };
        self.db.record_payment(session_id, user_id.unwrap_or(0), total, method, op_id);

        let item_count: i32 = self.cart.iter().map(|i| i.quantity).sum();
        self.cart.clear();
        self.pos_selected_discount = None;
        self.refresh_data();
        self.products = self.db.get_products();
        self.set_status(format!("Venta: {} artículos — {}", item_count, billing::format_currency(total)));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentMethod {
    Cash,
    Balance,
}
