use egui::{Color32, RichText, Ui};

use crate::app::AppState;
use crate::console::{LogEntry, LogLevel, LogSource};

/// لوحة الكونسول الحي — عرض سجلات السيرفر مع فلترة وإدخال أوامر
pub struct ConsolePanel {
    /// هل يتم التمرير تلقائياً لأسفل
    pub auto_scroll: bool,
}

impl Default for ConsolePanel {
    fn default() -> Self {
        Self { auto_scroll: true }
    }
}

impl ConsolePanel {
    /// `stdin_tx` لإرسال أوامر للسيرفر
    pub fn show(
        &mut self,
        ui: &mut Ui,
        state: &mut AppState,
        stdin_tx: &Option<tokio::sync::mpsc::UnboundedSender<String>>,
    ) {
        ui.heading(RichText::new("📟 Live Console").size(18.0).color(Color32::from_rgb(140, 220, 140)));
        ui.separator();

        // ── شريط الأدوات ──────────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.auto_scroll, "Auto-scroll");
            ui.separator();

            // فلاتر السريعة
            ui.label("Show:");
            ui.checkbox(&mut state.log_filter.show_info,  "INFO");
            ui.checkbox(&mut state.log_filter.show_warn,  "WARN");
            ui.checkbox(&mut state.log_filter.show_error, "ERROR");
            ui.checkbox(&mut state.log_filter.show_debug, "DEBUG");

            ui.separator();
            ui.label("Filter:");
            ui.add(
                egui::TextEdit::singleline(&mut state.log_filter.keyword)
                    .desired_width(150.0)
                    .hint_text("keyword…")
            );

            ui.separator();
            if ui.button("🗑 Clear").clicked() {
                state.console_buffer.clear();
            }

            // عداد السجلات
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} / {} lines",
                        state.console_buffer.len(),
                        state.console_buffer.capacity()
                    ))
                    .size(11.0)
                    .color(Color32::from_rgb(150, 150, 150))
                );
            });
        });

        ui.add_space(4.0);

        // ── منطقة عرض السجلات ────────────────────────────────────────────
        let available = ui.available_height() - 50.0; // مساحة لحقل الإدخال

        let scroll_area = egui::ScrollArea::vertical()
            .id_source("console_scroll")
            .max_height(available)
            .auto_shrink([false, false])
            .stick_to_bottom(self.auto_scroll);

        scroll_area.show(ui, |ui| {
            // نسخ نقطرية للعرض فقط (بدون lock طويل)
            let entries: Vec<LogEntry> = state
                .console_buffer
                .iter_all()
                .filter(|e| state.log_filter.matches(e))
                .cloned()
                .collect();

            for entry in &entries {
                let ts_str   = entry.timestamp.format("%H:%M:%S").to_string();
                let src_icon = match entry.source {
                    LogSource::Stdout => "▶",
                    LogSource::Stderr => "⚠",
                };
                let color = entry.level.color();

                ui.horizontal(|ui| {
                    // Timestamp
                    ui.label(
                        RichText::new(&ts_str)
                            .monospace()
                            .size(11.0)
                            .color(Color32::from_rgb(100, 100, 120))
                    );

                    // Source icon
                    ui.label(
                        RichText::new(src_icon)
                            .size(11.0)
                            .color(match entry.source {
                                LogSource::Stderr => Color32::from_rgb(255, 160, 80),
                                LogSource::Stdout => Color32::from_rgb(100, 180, 255),
                            })
                    );

                    // Content
                    ui.label(
                        RichText::new(&entry.content)
                            .monospace()
                            .size(12.0)
                            .color(color)
                    );
                });
            }
        });

        ui.separator();

        // ── حقل إدخال الأوامر ─────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.label(">");
            let response = ui.add(
                egui::TextEdit::singleline(&mut state.console_input)
                    .desired_width(ui.available_width() - 80.0)
                    .hint_text("Type command…")
                    .font(egui::TextStyle::Monospace)
            );

            let send_clicked = ui.button("Send ↵").clicked();
            let enter_pressed = response.lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));

            if (send_clicked || enter_pressed) && !state.console_input.is_empty() {
                let cmd = state.console_input.clone();
                state.console_input.clear();

                // إضافة الأمر في الكونسول المحلي
                state.console_buffer.push(LogEntry::new(
                    format!("> {}", cmd),
                    LogSource::Stdout,
                ));

                // إرسال للعملية عبر stdin channel
                if let Some(tx) = stdin_tx {
                    let _ = tx.send(cmd);
                }
            }
        });
    }
}
