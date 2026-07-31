use egui::{Color32, FontId, Frame, RichText, Visuals};
use tokio::runtime::Handle;
use uuid::Uuid;

use crate::app::config::{AppConfig, ServerConfig};
use crate::app::instance::{ServerInstance, Tab};
use crate::app::ProcessStatus;
use crate::ui::panels::{ConfigPanel, WatchdogPanel};

// ─── هيكل التطبيق الرئيسي (Multi-Server) ───────────────────────────────────────

pub struct JavaServerManagerApp {
    app_config: AppConfig,
    instances:  Vec<ServerInstance>,
    active_id:  Option<Uuid>,
    rt_handle:  Handle,
}

impl JavaServerManagerApp {
    pub fn new(cc: &eframe::CreationContext, rt_handle: Handle) -> Self {
        apply_theme(&cc.egui_ctx);

        let config_path = AppConfig::default_app_config_path();
        let app_config  = AppConfig::load_from_file(&config_path).unwrap_or_default();

        let mut instances = Vec::new();
        for s_cfg in &app_config.servers {
            instances.push(ServerInstance::new(s_cfg.clone()));
        }

        let active_id = app_config
            .active_server_id
            .or_else(|| instances.first().map(|i| i.id));

        Self {
            app_config,
            instances,
            active_id,
            rt_handle,
        }
    }

    /// الحصول على المرجع للملف المُنَفَّذ الحالي
    fn active_instance_mut(&mut self) -> Option<&mut ServerInstance> {
        if let Some(id) = self.active_id {
            self.instances.iter_mut().find(|inst| inst.id == id)
        } else {
            None
        }
    }

    /// الحصول على مرجع للقراءة للملف المنفذ الحالي
    fn active_instance(&self) -> Option<&ServerInstance> {
        if let Some(id) = self.active_id {
            self.instances.iter().find(|inst| inst.id == id)
        } else {
            None
        }
    }

    /// إضافة سيرفر جديد
    fn add_new_server(&mut self) {
        let count = self.instances.len() + 1;
        let mut new_cfg = ServerConfig::default();
        new_cfg.name = format!("Server #{}", count);

        let new_id = new_cfg.id;
        self.app_config.servers.push(new_cfg.clone());
        self.instances.push(ServerInstance::new(new_cfg));
        self.active_id = Some(new_id);
        self.app_config.active_server_id = Some(new_id);
    }

    /// استنساخ السيرفر الحالي
    fn clone_active_server(&mut self) {
        if let Some(active) = self.active_instance() {
            let mut cloned_cfg = active.config.clone();
            cloned_cfg.id   = Uuid::new_v4();
            cloned_cfg.name = format!("{} (Copy)", cloned_cfg.name);

            let new_id = cloned_cfg.id;
            self.app_config.servers.push(cloned_cfg.clone());
            self.instances.push(ServerInstance::new(cloned_cfg));
            self.active_id = Some(new_id);
            self.app_config.active_server_id = Some(new_id);
        }
    }

    /// حذف سيرفر
    fn delete_active_server(&mut self, ctx: &egui::Context) {
        if self.instances.len() <= 1 {
            return; // لا يمكن حذف السيرفر الأخير
        }

        if let Some(id) = self.active_id {
            if let Some(pos) = self.instances.iter().position(|i| i.id == id) {
                let mut inst = self.instances.remove(pos);
                inst.stop_server(&self.rt_handle, ctx);
                inst.on_exit();

                self.app_config.servers.retain(|s| s.id != id);

                let new_active = self.instances.first().map(|i| i.id);
                self.active_id = new_active;
                self.app_config.active_server_id = new_active;
            }
        }
    }

    /// مزامنة التغييرات في السيرفرات الحالية مع app_config
    fn sync_configs(&mut self) {
        for inst in &self.instances {
            if let Some(cfg) = self.app_config.servers.iter_mut().find(|s| s.id == inst.id) {
                *cfg = inst.config.clone();
            }
        }
        self.app_config.active_server_id = self.active_id;
    }

    // ─── رسم الشريط الجانبي للسيرفرات ─────────────────────────────────────

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("server_sidebar")
            .resizable(true)
            .default_width(220.0)
            .min_width(180.0)
            .max_width(320.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.heading(
                        RichText::new("🖥 Servers")
                            .size(15.0)
                            .strong()
                            .color(Color32::from_rgb(180, 200, 240)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("({})", self.instances.len()))
                                .size(12.0)
                                .color(Color32::from_rgb(140, 140, 150)),
                        );
                    });
                });
                ui.separator();

                // قائمة السيرفرات
                let active_id = self.active_id;
                let mut selected_id = active_id;

                egui::ScrollArea::vertical()
                    .id_source("sidebar_scroll")
                    .show(ui, |ui| {
                        for inst in &self.instances {
                            let is_active = active_id == Some(inst.id);
                            let st        = inst.state.lock();
                            let status    = &st.process_status;
                            let name      = &inst.config.name;

                            let fill_color = if is_active {
                                Color32::from_rgb(40, 48, 70)
                            } else {
                                Color32::from_rgb(25, 28, 38)
                            };

                            Frame::none()
                                .fill(fill_color)
                                .rounding(6.0)
                                .inner_margin(8.0)
                                .outer_margin(egui::vec2(0.0, 3.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        // مؤشر الحالة الحية
                                        ui.label(
                                            RichText::new("●")
                                                .size(12.0)
                                                .color(status.color()),
                                        );

                                        let text_color = if is_active {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(200, 200, 210)
                                        };

                                        // زر اختيار السيرفر
                                        if ui
                                            .selectable_label(
                                                is_active,
                                                RichText::new(name).size(13.5).color(text_color).strong(),
                                            )
                                            .clicked()
                                        {
                                            selected_id = Some(inst.id);
                                        }
                                    });

                                    // تفاصيل الموارد السريعة أسفل اسم السيرفر
                                    if *status == ProcessStatus::Running {
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(format!(
                                                "CPU: {:.0}%  RAM: {:.0} MB",
                                                st.resource.cpu_percent,
                                                st.resource.ram_used_mb()
                                            ))
                                            .size(10.5)
                                            .color(Color32::from_rgb(150, 160, 180)),
                                        );
                                    }
                                });
                        }
                    });

                self.active_id = selected_id;

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button(RichText::new("➕ Add").color(Color32::from_rgb(100, 220, 140)))
                            .clicked()
                        {
                            self.add_new_server();
                        }

                        if ui
                            .button(RichText::new("📋 Clone").color(Color32::from_rgb(120, 180, 255)))
                            .clicked()
                        {
                            self.clone_active_server();
                        }

                        let delete_enabled = self.instances.len() > 1;
                        if ui
                            .add_enabled(
                                delete_enabled,
                                egui::Button::new(
                                    RichText::new("🗑 Delete").color(Color32::from_rgb(255, 100, 100)),
                                ),
                            )
                            .clicked()
                        {
                            self.delete_active_server(ctx);
                        }
                    });
                    ui.separator();
                });
            });
    }

    // ─── رسم شريط التحكم العلوي ───────────────────────────────────────────

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        let running_count = self
            .instances
            .iter()
            .filter(|i| {
                matches!(
                    i.state.lock().process_status,
                    ProcessStatus::Running | ProcessStatus::Starting
                )
            })
            .count();
        let total_count = self.instances.len();

        let total_ram_mb: f64 = self
            .instances
            .iter()
            .map(|i| i.state.lock().resource.ram_used_mb())
            .sum();

        let rt_handle = self.rt_handle.clone();

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // عنوان التطبيق
                ui.label(
                    RichText::new("⚡ Java Server Manager")
                        .size(16.0)
                        .strong()
                        .color(Color32::from_rgb(130, 180, 255)),
                );

                ui.separator();

                // ملخص إجمالي السيرفرات الشغالة
                ui.label(
                    RichText::new(format!(
                        "Active: {}/{}  |  Total RAM: {:.0} MB",
                        running_count, total_count, total_ram_mb
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(160, 170, 190)),
                );

                if let Some(inst) = self.active_instance_mut() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let running = matches!(
                            inst.state.lock().process_status,
                            ProcessStatus::Running | ProcessStatus::Starting
                        );
                        let stopping = matches!(
                            inst.state.lock().process_status,
                            ProcessStatus::Stopping
                        );

                        if stopping {
                            ui.add_enabled(false, egui::Button::new("⏳ Stopping…"));
                        } else if running {
                            let stop_btn = egui::Button::new(
                                RichText::new("■ Stop Server").color(Color32::from_rgb(255, 100, 100)),
                            );
                            if ui.add(stop_btn).clicked() {
                                inst.stop_server(&rt_handle, ctx);
                            }

                            let restart_btn = egui::Button::new(
                                RichText::new("🔄 Restart").color(Color32::from_rgb(255, 180, 60)),
                            );
                            if ui.add(restart_btn).clicked() {
                                inst.stop_server(&rt_handle, ctx);
                                inst.start_server(&rt_handle, ctx);
                            }
                        } else {
                            let start_btn = egui::Button::new(
                                RichText::new("▶ Start Server")
                                    .color(Color32::from_rgb(80, 220, 120))
                                    .strong(),
                            );
                            if ui.add(start_btn).clicked() {
                                inst.start_server(&rt_handle, ctx);
                            }
                        }
                    });
                }
            });
            ui.add_space(4.0);
        });
    }

    // ─── رسم شريط الحالة السفلي ───────────────────────────────────────────

    fn render_status_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if let Some(inst) = self.active_instance() {
                        let st = inst.state.lock();

                        let status = &st.process_status;
                        ui.label(
                            RichText::new(format!("● {}", status.label()))
                                .size(12.0)
                                .color(status.color())
                                .strong(),
                        );

                        ui.separator();

                        if let Some(pid) = st.pid {
                            ui.label(
                                RichText::new(format!("PID: {}", pid))
                                    .size(12.0)
                                    .color(Color32::from_rgb(180, 180, 180)),
                            );
                            ui.separator();
                        }

                        ui.label(
                            RichText::new(format!("Uptime: {}", st.uptime_str()))
                                .size(12.0)
                                .color(Color32::from_rgb(180, 180, 180)),
                        );

                        ui.separator();

                        ui.label(
                            RichText::new(format!(
                                "CPU: {:.1}%  RAM: {:.0} MB",
                                st.resource.cpu_percent,
                                st.resource.ram_used_mb()
                            ))
                            .size(12.0)
                            .color(Color32::from_rgb(180, 180, 180)),
                        );

                        ui.separator();

                        ui.label(
                            RichText::new(format!("Restarts: {}", st.restart_count))
                                .size(12.0)
                                .color(Color32::from_rgb(180, 180, 180)),
                        );
                    } else {
                        ui.label(
                            RichText::new("No active server selected")
                                .size(12.0)
                                .color(Color32::from_rgb(160, 160, 160)),
                        );
                    }
                });
            });
    }
}

// ─── تطبيق eframe::App ────────────────────────────────────────────────────────

impl eframe::App for JavaServerManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 1. معالجة الرسائل الخلفية لجميع السيرفرات لاستمرار تحديث السجلات والموارد
        for inst in &mut self.instances {
            inst.process_messages();
        }

        // 2. مزامنة التعديلات مع app_config
        self.sync_configs();

        // 3. رسم الواجهات الأساسية
        self.render_sidebar(ctx);
        self.render_top_bar(ctx);
        self.render_status_bar(ctx);

        // 4. رسم المنطقة المركزية للسيرفر المحدد
        if let Some(inst) = self.active_instance_mut() {
            // عرض منطقة الأخطاء إن وجدت
            if !inst.error_messages.is_empty() {
                egui::TopBottomPanel::top("error_panel").show(ctx, |ui| {
                    let mut to_clear = false;
                    for err in &inst.error_messages {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("❌ {}", err))
                                    .color(Color32::from_rgb(255, 100, 100)),
                            );
                            if ui.small_button("✕").clicked() {
                                to_clear = true;
                            }
                        });
                    }
                    if to_clear {
                        inst.error_messages.clear();
                    }
                });
            }

            egui::CentralPanel::default().show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut inst.active_tab, Tab::Console, "📟 Console");
                    ui.selectable_value(&mut inst.active_tab, Tab::Flags, "⚙ Flags");
                    ui.selectable_value(&mut inst.active_tab, Tab::Watchdog, "🐶 Watchdog");
                    ui.selectable_value(&mut inst.active_tab, Tab::Config, "🔧 Config");
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_source("main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        match inst.active_tab {
                            Tab::Console => {
                                let stdin_tx = inst.stdin_tx.clone();
                                let mut st   = inst.state.lock();
                                inst.console_panel.show(ui, &mut *st, &stdin_tx);
                            }
                            Tab::Flags => {
                                inst.flags_panel.show(ui, &mut inst.config);
                            }
                            Tab::Watchdog => {
                                let st = inst.state.lock();
                                WatchdogPanel::show(ui, &*st, &mut inst.config.watchdog);
                            }
                            Tab::Config => {
                                ConfigPanel::show(ui, &mut inst.config);
                            }
                        }
                    });
            });
        }

        // تحديث دوري كل ثانية لضمان تحديث الـ uptime والـ metrics
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.sync_configs();
        let path = AppConfig::default_app_config_path();
        let _    = self.app_config.save_to_file(&path);

        for inst in &mut self.instances {
            inst.on_exit();
        }
    }
}

// ─── Theme ────────────────────────────────────────────────────────────────────

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();

    visuals.window_fill      = Color32::from_rgb(18, 20, 28);
    visuals.panel_fill       = Color32::from_rgb(22, 24, 34);
    visuals.faint_bg_color   = Color32::from_rgba_unmultiplied(50, 55, 75, 180);
    visuals.extreme_bg_color = Color32::from_rgb(12, 14, 20);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(38, 42, 58);
    visuals.widgets.hovered.bg_fill  = Color32::from_rgb(55, 60, 85);
    visuals.widgets.active.bg_fill   = Color32::from_rgb(70, 78, 110);

    visuals.override_text_color = Some(Color32::from_rgb(215, 218, 228));
    visuals.selection.bg_fill   = Color32::from_rgba_unmultiplied(80, 120, 220, 120);
    visuals.hyperlink_color     = Color32::from_rgb(130, 180, 255);

    visuals.widgets.noninteractive.rounding = egui::Rounding::same(4.0);
    visuals.widgets.inactive.rounding       = egui::Rounding::same(4.0);
    visuals.widgets.hovered.rounding        = egui::Rounding::same(4.0);
    visuals.widgets.active.rounding         = egui::Rounding::same(4.0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.5));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(13.0));
    style.spacing.item_spacing = egui::vec2(8.0, 5.0);
    ctx.set_style(style);
}
