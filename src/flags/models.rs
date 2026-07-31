use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Flag Category ───────────────────────────────────────────────────────────

/// تصنيف الفلاغ لتنظيم العرض في الواجهة
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlagCategory {
    /// -Xmx / -Xms
    JvmMemory,
    /// -XX:+UseG1GC / ZGC / ShenandoahGC
    GarbageCollector,
    /// Aikar's flags وما شابهها
    Optimization,
    /// فلاغات مخصصة يضيفها المستخدم
    Custom,
}

impl FlagCategory {
    pub fn label(&self) -> &str {
        match self {
            Self::JvmMemory       => "Memory",
            Self::GarbageCollector => "GC",
            Self::Optimization    => "Optimization",
            Self::Custom          => "Custom",
        }
    }
    pub fn all() -> &'static [FlagCategory] {
        &[
            FlagCategory::JvmMemory,
            FlagCategory::GarbageCollector,
            FlagCategory::Optimization,
            FlagCategory::Custom,
        ]
    }
}

// ─── Flag ────────────────────────────────────────────────────────────────────

/// فلاغ JVM واحد قابل للتفعيل/التعطيل
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Flag {
    pub id:          Uuid,
    pub category:    FlagCategory,
    /// المفتاح كاملاً: "-XX:+UseG1GC" أو "-Xmx"
    pub key:         String,
    /// القيمة الاختيارية: "4G" لـ -Xmx4G
    pub value:       Option<String>,
    pub enabled:     bool,
    pub description: String,
    /// هل هو فلاغ نظام (من preset) — يمنع الحذف المباشر
    pub is_preset:   bool,
}

impl Flag {
    pub fn new(
        category: FlagCategory,
        key: impl Into<String>,
        value: Option<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id:          Uuid::new_v4(),
            category,
            key:         key.into(),
            value,
            enabled:     true,
            description: description.into(),
            is_preset:   false,
        }
    }

    /// يبني نص الفلاغ الكامل للأمر: "-Xmx4G" أو "-XX:+UseG1GC"
    pub fn build(&self) -> Option<String> {
        if !self.enabled { return None; }
        match &self.value {
            Some(v) if !v.is_empty() => Some(format!("{}{}", self.key, v)),
            _ => Some(self.key.clone()),
        }
    }
}

// ─── MemoryConfig ─────────────────────────────────────────────────────────────

/// إعدادات الذاكرة المنفصلة لسهولة التعديل من الواجهة
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryConfig {
    /// الذاكرة القصوى بالميغابايت
    pub max_heap_mb: u64,
    /// الذاكرة الأدنى بالميغابايت
    pub min_heap_mb: u64,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self { max_heap_mb: 2048, min_heap_mb: 512 }
    }
}

impl MemoryConfig {
    /// يُعيد "-Xmx{N}M"
    pub fn xmx_flag(&self) -> String {
        format!("-Xmx{}M", self.max_heap_mb)
    }
    /// يُعيد "-Xms{N}M"
    pub fn xms_flag(&self) -> String {
        format!("-Xms{}M", self.min_heap_mb)
    }
}

// ─── FlagSet (Preset Group) ────────────────────────────────────────────────────

/// مجموعة فلاغات مرتبطة (مثل "Aikar's Flags")
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlagSet {
    pub id:      Uuid,
    pub name:    String,
    pub flags:   Vec<Flag>,
    pub enabled: bool,
}

impl FlagSet {
    pub fn new(name: impl Into<String>, flags: Vec<Flag>) -> Self {
        Self {
            id:      Uuid::new_v4(),
            name:    name.into(),
            flags,
            enabled: true,
        }
    }
}
