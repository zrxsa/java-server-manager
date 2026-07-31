/// LogEntry — سطر واحد من مخرجات السيرفر
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LogEntry {
    pub timestamp: chrono::DateTime<chrono::Local>,
    pub level:     LogLevel,
    pub source:    LogSource,
    pub content:   String,
}

impl LogEntry {
    pub fn new(content: impl Into<String>, source: LogSource) -> Self {
        let content = content.into();
        let level   = LogLevel::from_str(&content);
        Self { timestamp: chrono::Local::now(), level, source, content }
    }
}

/// مستوى السجل المكتشف من نص السطر
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Debug,
    Unknown,
}

impl LogLevel {
    /// الكشف عن مستوى السجل بشكل بسيط من محتوى السطر
    pub fn from_str(s: &str) -> Self {
        let upper = s.to_uppercase();
        if upper.contains("[ERROR]") || upper.contains("SEVERE") || upper.contains("EXCEPTION") {
            Self::Error
        } else if upper.contains("[WARN]") || upper.contains("WARNING") {
            Self::Warn
        } else if upper.contains("[DEBUG]") || upper.contains("[FINE]") {
            Self::Debug
        } else if upper.contains("[INFO]") {
            Self::Info
        } else {
            Self::Unknown
        }
    }

    /// لون egui مرتبط بكل مستوى
    pub fn color(&self) -> egui::Color32 {
        match self {
            Self::Error   => egui::Color32::from_rgb(255, 100, 100),
            Self::Warn    => egui::Color32::from_rgb(255, 200, 80),
            Self::Debug   => egui::Color32::from_rgb(140, 140, 200),
            Self::Info    => egui::Color32::from_rgb(140, 220, 140),
            Self::Unknown => egui::Color32::from_rgb(200, 200, 200),
        }
    }
}

/// مصدر السطر: stdout أو stderr
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LogSource {
    Stdout,
    Stderr,
}

/// فلتر عرض السجلات
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LogFilter {
    pub show_info:    bool,
    pub show_warn:    bool,
    pub show_error:   bool,
    pub show_debug:   bool,
    pub show_unknown: bool,
    pub keyword:      String,
}

impl Default for LogFilter {
    fn default() -> Self {
        Self {
            show_info:    true,
            show_warn:    true,
            show_error:   true,
            show_debug:   false,
            show_unknown: true,
            keyword:      String::new(),
        }
    }
}

impl LogFilter {
    /// يُعيد true إذا كان السطر يجتاز الفلتر
    pub fn matches(&self, entry: &LogEntry) -> bool {
        let level_ok = match entry.level {
            LogLevel::Info    => self.show_info,
            LogLevel::Warn    => self.show_warn,
            LogLevel::Error   => self.show_error,
            LogLevel::Debug   => self.show_debug,
            LogLevel::Unknown => self.show_unknown,
        };
        if !level_ok { return false; }
        if self.keyword.is_empty() { return true; }
        entry.content.to_lowercase().contains(&self.keyword.to_lowercase())
    }
}
