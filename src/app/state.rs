use crate::console::{LogEntry, LogFilter, RingBuffer, DEFAULT_BUFFER_CAPACITY};

// ─── حالة العملية ─────────────────────────────────────────────────────────────

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessStatus {
    Stopped,
    Starting,
    Running,
    Stopping,
    Crashed,
}

impl ProcessStatus {
    pub fn label(&self) -> &str {
        match self {
            Self::Stopped  => "Stopped",
            Self::Starting => "Starting…",
            Self::Running  => "Running",
            Self::Stopping => "Stopping…",
            Self::Crashed  => "Crashed",
        }
    }

    pub fn color(&self) -> egui::Color32 {
        match self {
            Self::Running  => egui::Color32::from_rgb(80, 220, 120),
            Self::Stopped  => egui::Color32::from_rgb(160, 160, 160),
            Self::Starting => egui::Color32::from_rgb(255, 200, 60),
            Self::Stopping => egui::Color32::from_rgb(255, 150, 60),
            Self::Crashed  => egui::Color32::from_rgb(255, 80, 80),
        }
    }
}

// ─── لقطة الموارد ─────────────────────────────────────────────────────────────

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct ResourceSnapshot {
    pub cpu_percent:    f32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub sampled_at:     Option<std::time::Instant>,
}

impl ResourceSnapshot {
    pub fn ram_percent(&self) -> f32 {
        if self.ram_total_bytes == 0 { return 0.0; }
        (self.ram_used_bytes as f32 / self.ram_total_bytes as f32) * 100.0
    }

    pub fn ram_used_mb(&self) -> f64 {
        self.ram_used_bytes as f64 / 1_048_576.0
    }

    pub fn ram_total_mb(&self) -> f64 {
        self.ram_total_bytes as f64 / 1_048_576.0
    }
}

// ─── رسائل القناة (Async → GUI) ───────────────────────────────────────────────

/// الرسائل التي تُرسلها المهام الخلفية إلى حلقة GUI
pub enum AppMessage {
    /// سطر جديد من stdout أو stderr
    LogLine(LogEntry),
    /// العملية بدأت بنجاح
    ProcessStarted(u32),
    /// العملية انتهت
    ProcessStopped { exit_code: Option<i32>, crashed: bool },
    /// تحديث موارد
    ResourceUpdate(ResourceSnapshot),
    /// Watchdog طلب إعادة تشغيل
    WatchdogRestart(String),
    /// خطأ داخلي
    InternalError(String),
}

// ─── حالة التطبيق المركزية ───────────────────────────────────────────────────

/// الحالة الكاملة للتطبيق — مُشتركة بين GUI وجميع المهام الخلفية
pub struct AppState {
    /// حالة العملية الحالية
    pub process_status: ProcessStatus,
    /// PID العملية الجارية
    pub pid: Option<u32>,
    /// وقت آخر بداية
    pub start_time: Option<std::time::Instant>,
    /// عدد مرات إعادة التشغيل في الجلسة الحالية
    pub restart_count: u32,
    /// لقطة الموارد الأخيرة
    pub resource: ResourceSnapshot,
    /// Ring Buffer للسجلات
    pub console_buffer: RingBuffer<LogEntry>,
    /// فلتر عرض الكونسول
    pub log_filter: LogFilter,
    /// سجل الأحداث للـ Webhook (يُفرَّغ عند الإرسال)
    pub webhook_pending: Vec<LogEntry>,
    /// آخر وقت إرسال Webhook
    pub last_webhook_sent: Option<std::time::Instant>,
    /// نص يُدخَل في stdin السيرفر
    pub console_input: String,
    /// مؤشر إذا كان الـ Watchdog يعمل
    #[allow(dead_code)]
    pub watchdog_active: bool,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            process_status:   ProcessStatus::Stopped,
            pid:              None,
            start_time:       None,
            restart_count:    0,
            resource:         ResourceSnapshot::default(),
            console_buffer:   RingBuffer::new(DEFAULT_BUFFER_CAPACITY),
            log_filter:       LogFilter::default(),
            webhook_pending:  Vec::new(),
            last_webhook_sent: None,
            console_input:    String::new(),
            watchdog_active:  false,
        }
    }

    /// مدة تشغيل السيرفر منذ آخر بداية
    pub fn uptime(&self) -> Option<std::time::Duration> {
        self.start_time.map(|t| t.elapsed())
    }

    pub fn uptime_str(&self) -> String {
        match self.uptime() {
            None => "—".to_string(),
            Some(d) => {
                let secs  = d.as_secs();
                let hours = secs / 3600;
                let mins  = (secs % 3600) / 60;
                let s     = secs % 60;
                format!("{:02}:{:02}:{:02}", hours, mins, s)
            }
        }
    }
}
