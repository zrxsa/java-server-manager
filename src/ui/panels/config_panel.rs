use egui::{Color32, RichText, Ui};

use crate::app::config::ServerConfig;

/// لوحة الإعدادات: مسار JAR، Java، مجلد العمل، Discord Webhook
pub struct ConfigPanel;

impl ConfigPanel {
    pub fn show(ui: &mut Ui, config: &mut ServerConfig) {
        ui.heading(
            RichText::new("🔧 Server Configuration")
                .size(18.0)
                .color(Color32::from_rgb(180, 220, 255))
        );
        ui.separator();

        egui::Grid::new("config_grid")
            .num_columns(2)
            .spacing([12.0, 10.0])
            .min_col_width(100.0)
            .show(ui, |ui| {
                // اسم السيرفر
                ui.label(RichText::new("Server Name:").strong());
                ui.text_edit_singleline(&mut config.name);
                ui.end_row();

                // مسار JAR
                ui.label(RichText::new("JAR Path:").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut config.jar_path)
                            .hint_text("C:\\servers\\server.jar")
                            .desired_width(ui.available_width() - 70.0)
                    );
                    // زر Browse (يفتح dialog على Windows)
                    if ui.button("Browse…").clicked() {
                        if let Some(path) = rfd_pick_file() {
                            config.jar_path = path;
                        }
                    }
                });
                ui.end_row();

                // Working Directory
                ui.label(RichText::new("Working Dir:").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut config.working_dir)
                            .hint_text("C:\\servers\\")
                            .desired_width(ui.available_width() - 70.0)
                    );
                    if ui.button("Browse…").clicked() {
                        if let Some(path) = rfd_pick_folder() {
                            config.working_dir = path;
                        }
                    }
                });
                ui.end_row();

                // Java Executable
                ui.label(RichText::new("Java Executable:").strong());
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut config.java_exe)
                            .hint_text("java")
                            .desired_width(ui.available_width() - 70.0)
                    );
                    if ui.button("Browse…").clicked() {
                        if let Some(path) = rfd_pick_file() {
                            config.java_exe = path;
                        }
                    }
                });
                ui.end_row();
            });

        ui.add_space(12.0);
        ui.separator();

        // ── Discord Webhook ────────────────────────────────────────────────
        ui.collapsing(
            RichText::new("🔔 Discord Webhook").size(15.0).strong(),
            |ui| {
                egui::Grid::new("webhook_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Enabled:");
                        ui.checkbox(&mut config.webhook.enabled, "");
                        ui.end_row();

                        ui.label("Webhook URL:");
                        ui.add(
                            egui::TextEdit::singleline(&mut config.webhook.url)
                                .hint_text("https://discord.com/api/webhooks/…")
                                .desired_width(f32::INFINITY)
                                .password(true)
                        );
                        ui.end_row();

                        ui.label("Server Name:");
                        ui.text_edit_singleline(&mut config.webhook.server_name);
                        ui.end_row();

                        ui.label("Send interval:");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut config.webhook.send_interval_secs)
                                    .range(10..=3600)
                                    .suffix("s")
                            );
                        });
                        ui.end_row();
                    });

                if config.webhook.enabled && config.webhook.url.is_empty() {
                    ui.colored_label(
                        Color32::from_rgb(255, 160, 80),
                        "⚠ Webhook enabled but URL is empty!"
                    );
                }
            }
        );

        ui.add_space(12.0);
        ui.separator();

        // ── زر حفظ الإعدادات ─────────────────────────────────────────────
        ui.horizontal(|ui| {
            if ui.button("💾 Save Config").clicked() {
                let path = ServerConfig::default_config_path();
                match config.save_to_file(&path) {
                    Ok(()) => tracing::info!("Config saved to {:?}", path),
                    Err(e) => tracing::error!("Failed to save config: {}", e),
                }
            }

            if ui.button("🔄 Load Config").clicked() {
                let path = ServerConfig::default_config_path();
                match ServerConfig::load_from_file(&path) {
                    Ok(c) => *config = c,
                    Err(e) => tracing::error!("Failed to load config: {}", e),
                }
            }

            ui.label(
                RichText::new(format!(
                    "Config path: {}",
                    ServerConfig::default_config_path().display()
                ))
                .size(10.0)
                .color(Color32::from_rgb(120, 120, 120))
            );
        });
    }
}

// ── File dialogs (stub لغير Windows أو بدون rfd) ────────────────────────────

fn rfd_pick_file() -> Option<String> {
    // هذا stub — يمكن استبداله بـ `rfd::FileDialog::new().pick_file()`
    // إذا أضفت `rfd` crate للـ Cargo.toml
    None
}

fn rfd_pick_folder() -> Option<String> {
    None
}
