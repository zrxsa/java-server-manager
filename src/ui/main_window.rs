use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, FontId, RichText, Visuals};
use parking_lot::Mutex;
use tokio::runtime::Handle;
use tokio::sync::mpsc as tokio_mpsc;

use crate::app::config::ServerConfig;
use crate::app::{AppMessage, AppState, ProcessStatus};
use crate::console::{LogEntry, LogSource};
use crate::runner;
use crate::ui::panels::{ConfigPanel, ConsolePanel, FlagsPanel, WatchdogPanel};
use crate::watchdog;
use crate::webhook;

// ─── أقسام التبويب ────────────────────────────────────────────────────────────

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Config,
    Flags,
    Console,
    Watchdog,
}

// ─── هيكل التطبيق الرئيسي ────────────────────────────────────────────────────

pub struct JavaServerManagerApp {
    // إعدادات السيرفر (قابلة للتعديل من الـ GUI)
    config: ServerConfig,

    // حالة التطبيق المشتركة مع المهام الخلفية
    state: Arc<Mutex<AppState>>,

    // قناة استقبال الرسائل من المهام الخلفية
    msg_rx: std::sync::mpsc::Receiver<AppMessage>,
    msg_tx: std::sync::mpsc::SyncSender<AppMessage>,

    // قناة إرسال أوامر stdin للسيرفر
    stdin_tx: Option<tokio_mpsc::UnboundedSender<String>>,

    // handle لـ tokio runtime
    rt_handle: Handle,

    // حالة Watchdog task
    watchdog_handle: Option<tokio::task::JoinHandle<()>>,
    webhook_handle:  Option<tokio::task::JoinHandle<()>>,
    runner_handle:   Option<tokio::task::JoinHandle<()>>,

    // لوحات الـ GUI
    console_panel:  ConsolePanel,
    flags_panel:    FlagsPanel,

    // التبويب الحالي
    active_tab: Tab,

    // رسائل الأخطاء للعرض
    error_messages: Vec<String>,
}

impl JavaServerManagerApp {
    pub fn new(cc: &eframe::CreationContext, rt_handle: Handle) -> Self {
        // تطبيق Theme مخصص
        apply_theme(&cc.egui_ctx);

        // تحميل الـ config المحفوظ أو استخدام الافتراضي
        let config = ServerConfig::load_from_file(&ServerConfig::default_config_path())
            .unwrap_or_default();

        let state = Arc::new(Mutex::new(AppState::new()));

        // قناة sync للرسائل (buffer 2048)
        let (msg_tx, msg_rx) = std::sync::mpsc::sync_channel(2048);

        Self {
            config,
            state,
            msg_rx,
            msg_tx,
            stdin_tx:        None,
            rt_handle,
            watchdog_handle: None,
            webhook_handle:  None,
            runner_handle:   None,
            console_panel:   ConsolePanel::default(),
            flags_panel:     FlagsPanel::default(),
            active_tab:      Tab::Console,
            error_messages:  Vec::new(),
        }
    }

    // ─── تشغيل السيرفر ────────────────────────────────────────────────────

    fn start_server(&mut self, ctx: &egui::Context) {
        // التحقق من المدخلات الأساسية
        if self.config.jar_path.is_empty() {
            self.error_messages.push("JAR path is empty!".to_string());
            return;
        }

        let (stdin_tx, stdin_rx) = tokio_mpsc::unbounded_channel::<String>();
        self.stdin_tx = Some(stdin_tx);

        let state     = Arc::clone(&self.state);
        let config    = self.config.clone();
        let egui_ctx  = ctx.clone();

        // قناة async → sync bridge
        let msg_tx_sync = self.msg_tx.clone();
        let (async_tx, mut async_rx) = tokio_mpsc::unbounded_channel::<AppMessage>();

        // مهمة bridge: تنقل الرسائل من async → sync channel
        let bridge_ctx = egui_ctx.clone();
        let bridge_tx  = msg_tx_sync.clone();
        tokio::task::spawn(async move {
            while let Some(msg) = async_rx.recv().await {
                let _ = bridge_tx.send(msg);
                bridge_ctx.request_repaint();
            }
        });

        // ─── تشغيل العملية ────────────────────────────────────────────────
        let state_runner = Arc::clone(&state);
        let ctx_runner   = egui_ctx.clone();
        let tx_runner    = async_tx.clone();

        let handle = self.rt_handle.spawn(async move {
            if let Err(e) = runner::start_process(
                &config,
                state_runner,
                tx_runner,
                stdin_rx,
                ctx_runner,
            ).await {
                tracing::error!("Runner error: {}", e);
            }
        });
        self.runner_handle = Some(handle);

        // ─── تشغيل Watchdog إذا كان مُفعَّلاً ────────────────────────────
        if self.config.watchdog.enabled {
            let state_wd  = Arc::clone(&state);
            let wd_config = self.config.watchdog.clone();
            let tx_wd     = async_tx.clone();
            let ctx_wd    = egui_ctx.clone();

            let wd_handle = self.rt_handle.spawn(async move {
                watchdog::run_watchdog(state_wd, wd_config, tx_wd, ctx_wd, Instant::now()).await;
            });
            self.watchdog_handle = Some(wd_handle);
        }

        // ─── تشغيل Webhook Sender ─────────────────────────────────────────
        if self.config.webhook.enabled && !self.config.webhook.url.is_empty() {
            let state_wh  = Arc::clone(&state);
            let wh_config = self.config.webhook.clone();
            let tx_wh     = async_tx.clone();
            let ctx_wh    = egui_ctx.clone();

            let wh_handle = self.rt_handle.spawn(async move {
                webhook::run_webhook_sender(state_wh, wh_config, tx_wh, ctx_wh).await;
            });
            self.webhook_handle = Some(wh_handle);
        }
    }

    // ─── إيقاف السيرفر ────────────────────────────────────────────────────

    fn stop_server(&mut self, ctx: &egui::Context) {
        let pid = self.state.lock().pid;
        if let Some(pid) = pid {
            let state   = Arc::clone(&self.state);
            let ctx_cloned = ctx.clone();
            self.rt_handle.spawn(async move {
                runner::stop_process(pid, state, 30, ctx_cloned).await;
            });
        }

        // إلغاء المهام الخلفية
        if let Some(h) = self.watchdog_handle.take() { h.abort(); }
        if let Some(h) = self.webhook_handle.take()  { h.abort(); }

        self.stdin_tx = None;
    }

    // ─── معالجة رسائل القنوات ─────────────────────────────────────────────

    fn process_messages(&mut self) {
        // استنزاف جميع الرسائل المتراكمة في الـ frame الحالي
        for _ in 0..500 {
            match self.msg_rx.try_recv() {
                Ok(msg) => self.handle_message(msg),
                Err(_)  => break,
            }
        }
    }

    fn handle_message(&mut self, msg: AppMessage) {
        match msg {
            AppMessage::LogLine(entry) => {
                let mut st = self.state.lock();
                // أضف للـ Ring Buffer
                st.console_buffer.push(entry.clone());
                // أضف لقائمة webhook المعلّقة
                st.webhook_pending.push(entry);
            }

            AppMessage::ProcessStarted(pid) => {
                tracing::info!("Process started: PID {}", pid);
            }

            AppMessage::ProcessStopped { exit_code, crashed } => {
                let mut st = self.state.lock();
                st.process_status = if crashed {
                    ProcessStatus::Crashed
                } else {
                    ProcessStatus::Stopped
                };
                st.pid = None;

                // سجل رسالة في الكونسول
                let msg_text = match (crashed, exit_code) {
                    (true, Some(c)) => format!("⚠ Process crashed (exit code {})", c),
                    (true, None)    => "⚠ Process crashed (unknown exit code)".to_string(),
                    (false, Some(c)) => format!("✓ Process stopped (exit code {})", c),
                    (false, None)   => "✓ Process stopped".to_string(),
                };
                st.console_buffer.push(LogEntry::new(msg_text, LogSource::Stdout));
            }

            AppMessage::ResourceUpdate(snapshot) => {
                self.state.lock().resource = snapshot;
            }

            AppMessage::WatchdogRestart(reason) => {
                {
                    let mut st = self.state.lock();
                    st.restart_count += 1;
                    st.console_buffer.push(LogEntry::new(
                        format!("🔄 Watchdog restart: {}", reason),
                        LogSource::Stdout,
                    ));
                }
                // تحقق من حد إعادة التشغيل في الساعة
                // (مبسّط — يمكن تحسينه لاحقاً بتتبع توقيت)
                tracing::warn!("Watchdog restart triggered: {}", reason);
                // TODO: إعادة التشغيل الفعلي
            }

            AppMessage::InternalError(e) => {
                self.error_messages.push(e);
            }
        }
    }

    // ─── رسم شريط الحالة ─────────────────────────────────────────────────

    fn render_status_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let st = self.state.lock();

                    // مؤشر الحالة
                    let status = &st.process_status;
                    ui.label(
                        RichText::new(format!("● {}", status.label()))
                            .size(12.0)
                            .color(status.color())
                            .strong()
                    );

                    ui.separator();

                    if let Some(pid) = st.pid {
                        ui.label(
                            RichText::new(format!("PID: {}", pid))
                                .size(12.0)
                                .color(Color32::from_rgb(180, 180, 180))
                        );
                        ui.separator();
                    }

                    ui.label(
                        RichText::new(format!("Uptime: {}", st.uptime_str()))
                            .size(12.0)
                            .color(Color32::from_rgb(180, 180, 180))
                    );

                    ui.separator();

                    ui.label(
                        RichText::new(format!(
                            "CPU: {:.1}%  RAM: {:.0} MB",
                            st.resource.cpu_percent,
                            st.resource.ram_used_mb()
                        ))
                        .size(12.0)
                        .color(Color32::from_rgb(180, 180, 180))
                    );

                    ui.separator();

                    ui.label(
                        RichText::new(format!("Restarts: {}", st.restart_count))
                            .size(12.0)
                            .color(Color32::from_rgb(180, 180, 180))
                    );
                });
            });
    }

    // ─── رسم شريط التحكم العلوي ───────────────────────────────────────────

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // عنوان التطبيق
                ui.label(
                    RichText::new("⚡ Java Server Manager")
                        .size(16.0)
                        .strong()
                        .color(Color32::from_rgb(130, 180, 255))
                );

                ui.separator();

                // اسم السيرفر
                ui.label(
                    RichText::new(&self.config.name)
                        .size(14.0)
                        .color(Color32::from_rgb(200, 200, 200))
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // أزرار التحكم
                    let running = matches!(
                        self.state.lock().process_status,
                        ProcessStatus::Running | ProcessStatus::Starting
                    );
                    let stopping = matches!(
                        self.state.lock().process_status,
                        ProcessStatus::Stopping
                    );

                    if stopping {
                        ui.add_enabled(false, egui::Button::new("⏳ Stopping…"));
                    } else if running {
                        // زر الإيقاف
                        let stop_btn = egui::Button::new(
                            RichText::new("■ Stop").color(Color32::from_rgb(255, 100, 100))
                        );
                        if ui.add(stop_btn).clicked() {
                            self.stop_server(ctx);
                        }

                        // زر الإعادة
                        let restart_btn = egui::Button::new(
                            RichText::new("🔄 Restart").color(Color32::from_rgb(255, 180, 60))
                        );
                        if ui.add(restart_btn).clicked() {
                            self.stop_server(ctx);
                            // إعادة التشغيل ستحدث بعد توقف العملية (يمكن تحسينه)
                            self.start_server(ctx);
                        }
                    } else {
                        // زر التشغيل
                        let start_btn = egui::Button::new(
                            RichText::new("▶ Start Server")
                                .color(Color32::from_rgb(80, 220, 120))
                                .strong()
                        );
                        if ui.add(start_btn).clicked() {
                            self.start_server(ctx);
                        }
                    }
                });
            });
            ui.add_space(4.0);
        });
    }
}

// ─── تطبيق eframe::App ────────────────────────────────────────────────────────

impl eframe::App for JavaServerManagerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 1. معالجة رسائل المهام الخلفية
        self.process_messages();

        // 2. رسم الأجزاء الثابتة
        self.render_top_bar(ctx);
        self.render_status_bar(ctx);

        // 3. رسم منطقة الأخطاء
        if !self.error_messages.is_empty() {
            egui::TopBottomPanel::top("error_panel").show(ctx, |ui| {
                let mut to_clear = false;
                for err in &self.error_messages {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("❌ {}", err))
                                .color(Color32::from_rgb(255, 100, 100))
                        );
                        if ui.small_button("✕").clicked() { to_clear = true; }
                    });
                }
                if to_clear { self.error_messages.clear(); }
            });
        }

        // 4. المنطقة المركزية مع التبويبات
        egui::CentralPanel::default().show(ctx, |ui| {
            // شريط التبويبات
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active_tab, Tab::Console,  "📟 Console");
                ui.selectable_value(&mut self.active_tab, Tab::Flags,    "⚙ Flags");
                ui.selectable_value(&mut self.active_tab, Tab::Watchdog, "🐶 Watchdog");
                ui.selectable_value(&mut self.active_tab, Tab::Config,   "🔧 Config");
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_source("main_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    match self.active_tab {
                        Tab::Console => {
                            let stdin_tx = self.stdin_tx.clone();
                            let mut st   = self.state.lock();
                            self.console_panel.show(ui, &mut *st, &stdin_tx);
                        }
                        Tab::Flags => {
                            self.flags_panel.show(ui, &mut self.config);
                        }
                        Tab::Watchdog => {
                            let st = self.state.lock();
                            WatchdogPanel::show(ui, &*st, &mut self.config.watchdog);
                        }
                        Tab::Config => {
                            ConfigPanel::show(ui, &mut self.config);
                        }
                    }
                });
        });

        // طلب تحديث دوري للحفاظ على تحديث مؤشرات الوقت الحقيقي
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // حفظ الـ config عند الإغلاق
        let path = ServerConfig::default_config_path();
        let _ = self.config.save_to_file(&path);

        // إيقاف العملية إذا كانت تعمل
        let pid = self.state.lock().pid;
        if let Some(pid) = pid {
            let _ = crate::runner::windows_ctl::graceful_stop(pid, 5);
        }

        // إلغاء جميع المهام
        if let Some(h) = self.watchdog_handle.take() { h.abort(); }
        if let Some(h) = self.webhook_handle.take()  { h.abort(); }
        if let Some(h) = self.runner_handle.take()   { h.abort(); }
    }
}

// ─── Theme ────────────────────────────────────────────────────────────────────

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();

    // خلفية النافذة
    visuals.window_fill         = Color32::from_rgb(18, 20, 28);
    visuals.panel_fill          = Color32::from_rgb(22, 24, 34);
    visuals.faint_bg_color      = Color32::from_rgba_unmultiplied(50, 55, 75, 180);
    visuals.extreme_bg_color    = Color32::from_rgb(12, 14, 20);

    // الـ widgets
    visuals.widgets.inactive.bg_fill   = Color32::from_rgb(38, 42, 58);
    visuals.widgets.hovered.bg_fill    = Color32::from_rgb(55, 60, 85);
    visuals.widgets.active.bg_fill     = Color32::from_rgb(70, 78, 110);

    // ألوان النص
    visuals.override_text_color = Some(Color32::from_rgb(215, 218, 228));

    // الـ selection
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(80, 120, 220, 120);

    // الـ hyperlink
    visuals.hyperlink_color = Color32::from_rgb(130, 180, 255);

    // شكل الـ widgets
    visuals.widgets.noninteractive.rounding = egui::Rounding::same(4.0);
    visuals.widgets.inactive.rounding       = egui::Rounding::same(4.0);
    visuals.widgets.hovered.rounding        = egui::Rounding::same(4.0);
    visuals.widgets.active.rounding         = egui::Rounding::same(4.0);

    ctx.set_visuals(visuals);

    // ضبط الخط الافتراضي
    let mut style = (*ctx.style()).clone();
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::proportional(13.5),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::monospace(12.5),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::proportional(13.0),
    );
    style.spacing.item_spacing = egui::vec2(8.0, 5.0);
    ctx.set_style(style);
}
