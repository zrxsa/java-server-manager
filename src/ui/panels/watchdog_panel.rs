use egui::{Color32, RichText, Ui};

use crate::app::config::{RestartRule, WatchdogConfig, WebhookConfig};
use crate::app::{AppState, ResourceSnapshot};

/// لوحة Watchdog: مراقبة الموارد + قواعد إعادة التشغيل
pub struct WatchdogPanel;

impl WatchdogPanel {
    pub fn show(
        ui:     &mut Ui,
        state:  &AppState,
        config: &mut WatchdogConfig,
    ) {
        ui.heading(
            RichText::new("🐶 Watchdog & Auto-Restart")
                .size(18.0)
                .color(Color32::from_rgb(255, 180, 80))
        );
        ui.separator();

        // ── تفعيل/تعطيل Watchdog ────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.checkbox(&mut config.enabled, "Enable Watchdog");
            ui.separator();
            ui.label("Check interval:");
            ui.add(
                egui::DragValue::new(&mut config.check_interval_secs)
                    .range(5..=300)
                    .suffix("s")
            );
            ui.separator();
            ui.label("Max restarts/hour:");
            ui.add(
                egui::DragValue::new(&mut config.max_restarts_per_hour)
                    .range(0..=20)
            );
        });

        ui.add_space(8.0);

        // ── مقاييس الموارد الحية ──────────────────────────────────────────
        egui::Frame::none().fill(egui::Color32::from_rgb(15, 17, 25)).inner_margin(egui::Margin::same(10.0))
            .show(ui, |ui| {
                ui.columns(2, |cols| {
                    // CPU Gauge
                    resource_gauge(
                        &mut cols[0],
                        "CPU Usage",
                        state.resource.cpu_percent,
                        100.0,
                        "%",
                        Color32::from_rgb(80, 180, 255),
                    );
                    // RAM Gauge
                    resource_gauge(
                        &mut cols[1],
                        "RAM Usage",
                        state.resource.ram_percent(),
                        100.0,
                        &format!(
                            "% ({:.0}/{:.0} MB)",
                            state.resource.ram_used_mb(),
                            state.resource.ram_total_mb()
                        ),
                        Color32::from_rgb(180, 120, 255),
                    );
                });
            });

        ui.add_space(8.0);

        // ── قواعد إعادة التشغيل ───────────────────────────────────────────
        ui.heading(
            RichText::new("Rules Engine")
                .size(15.0)
                .color(Color32::from_rgb(220, 180, 100))
        );

        let mut to_remove: Option<usize> = None;

        for (i, rule) in config.rules.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                egui::Frame::default()
                    .inner_margin(egui::Margin { left: 8.0, right: 8.0, top: 6.0, bottom: 6.0 })
                    .rounding(4.0)
                    .fill(Color32::from_rgba_unmultiplied(60, 60, 80, 200))
                    .show(ui, |ui| {
                        match rule {
                            RestartRule::OnCrash { enabled } => {
                                ui.horizontal(|ui| {
                                    ui.checkbox(enabled, "🔴 Restart on crash / unexpected exit");
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("🗑").clicked() { to_remove = Some(i); }
                                    });
                                });
                            }

                            RestartRule::CpuThreshold { percent, duration_secs } => {
                                ui.horizontal(|ui| {
                                    ui.label("📈 CPU > ");
                                    ui.add(egui::DragValue::new(percent).range(10.0..=100.0).suffix("%"));
                                    ui.label("for");
                                    ui.add(egui::DragValue::new(duration_secs).range(10..=3600).suffix("s"));
                                    ui.label("→ Restart");
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("🗑").clicked() { to_remove = Some(i); }
                                    });
                                });
                            }

                            RestartRule::RamThreshold { percent, duration_secs } => {
                                ui.horizontal(|ui| {
                                    ui.label("💾 RAM > ");
                                    ui.add(egui::DragValue::new(percent).range(10.0..=100.0).suffix("%"));
                                    ui.label("for");
                                    ui.add(egui::DragValue::new(duration_secs).range(10..=3600).suffix("s"));
                                    ui.label("→ Restart");
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("🗑").clicked() { to_remove = Some(i); }
                                    });
                                });
                            }

                            RestartRule::ScheduledRestart { interval_secs } => {
                                ui.horizontal(|ui| {
                                    ui.label("⏰ Restart every");
                                    ui.add(egui::DragValue::new(interval_secs).range(60..=86400).suffix("s"));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("🗑").clicked() { to_remove = Some(i); }
                                    });
                                });
                            }
                        }
                    });
            });
            ui.add_space(4.0);
        }

        if let Some(i) = to_remove {
            config.rules.remove(i);
        }

        // ── إضافة قاعدة جديدة ─────────────────────────────────────────────
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Add rule:");
            if ui.button("+ On Crash").clicked() {
                config.rules.push(RestartRule::OnCrash { enabled: true });
            }
            if ui.button("+ CPU Threshold").clicked() {
                config.rules.push(RestartRule::CpuThreshold {
                    percent: 95.0, duration_secs: 120,
                });
            }
            if ui.button("+ RAM Threshold").clicked() {
                config.rules.push(RestartRule::RamThreshold {
                    percent: 90.0, duration_secs: 60,
                });
            }
            if ui.button("+ Scheduled").clicked() {
                config.rules.push(RestartRule::ScheduledRestart { interval_secs: 3600 });
            }
        });

        ui.add_space(8.0);

        // ── سجل إعادة التشغيل ──────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.label("Session restarts:");
            ui.label(
                RichText::new(state.restart_count.to_string())
                    .strong()
                    .color(Color32::from_rgb(255, 160, 80))
                    .size(16.0)
            );
        });
    }
}

/// رسم مقياس نسبة مئوية (progress bar)
fn resource_gauge(ui: &mut Ui, label: &str, value: f32, max: f32, suffix: &str, color: Color32) {
    let pct = (value / max).clamp(0.0, 1.0);

    ui.label(RichText::new(label).size(13.0).color(Color32::from_rgb(200, 200, 220)));

    let bar_color = if pct > 0.9 {
        Color32::from_rgb(255, 80, 80)
    } else if pct > 0.7 {
        Color32::from_rgb(255, 180, 60)
    } else {
        color
    };

    let progress = egui::ProgressBar::new(pct)
        .text(format!("{:.1}{}", value, suffix))
        .fill(bar_color);
    ui.add(progress);
}
