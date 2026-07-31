use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::flags::models::{Flag, FlagSet, MemoryConfig};
use crate::flags::presets;

/// المحرك المركزي لإدارة فلاغات JVM
///
/// يحتوي على:
/// - إعدادات الذاكرة (Xmx/Xms) بشكل مستقل
/// - قائمة FlagSets (presets + مخصصة)
/// - وسائط إضافية للسيرفر نفسه (بعد -jar)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlagsEngine {
    pub memory:      MemoryConfig,
    pub flag_sets:   Vec<FlagSet>,
    /// وسائط تُمرَّر للسيرفر بعد اسم الـ JAR
    pub server_args: Vec<String>,
    /// وسائط إضافية تُمرَّر لـ JVM مباشرة (قبل -jar)
    pub extra_jvm_args: Vec<String>,
}

impl Default for FlagsEngine {
    fn default() -> Self {
        Self {
            memory:         MemoryConfig::default(),
            flag_sets:      vec![presets::aikars_flags()],
            server_args:    vec!["--nogui".to_string()],
            extra_jvm_args: Vec::new(),
        }
    }
}

#[allow(dead_code)]
impl FlagsEngine {
    // ── API عام ──────────────────────────────────────────────────────────────

    /// يُضيف مجموعة فلاغات جاهزة (preset)
    pub fn add_preset(&mut self, set: FlagSet) {
        self.flag_sets.push(set);
    }

    /// يُضيف فلاغ مخصص واحد إلى آخر FlagSet أو ينشئ واحداً جديداً
    pub fn add_custom_flag(&mut self, flag: Flag) {
        if let Some(set) = self
            .flag_sets
            .iter_mut()
            .find(|s| s.name == "Custom")
        {
            set.flags.push(flag);
        } else {
            let mut set = FlagSet::new("Custom", vec![flag]);
            set.enabled = true;
            self.flag_sets.push(set);
        }
    }

    /// يُعيد reference على FlagSet بمعرّفه
    pub fn get_set_mut(&mut self, id: Uuid) -> Option<&mut FlagSet> {
        self.flag_sets.iter_mut().find(|s| s.id == id)
    }

    /// يُعطّل/يُفعّل مجموعة بأكملها
    pub fn toggle_set(&mut self, set_id: Uuid) {
        if let Some(s) = self.flag_sets.iter_mut().find(|s| s.id == set_id) {
            s.enabled = !s.enabled;
        }
    }

    /// يُعطّل/يُفعّل فلاغ واحداً داخل أي مجموعة
    pub fn toggle_flag(&mut self, set_id: Uuid, flag_id: Uuid) {
        if let Some(s) = self.flag_sets.iter_mut().find(|s| s.id == set_id) {
            if let Some(f) = s.flags.iter_mut().find(|f| f.id == flag_id) {
                f.enabled = !f.enabled;
            }
        }
    }

    /// يحذف فلاغ مخصص (غير preset)
    pub fn remove_flag(&mut self, set_id: Uuid, flag_id: Uuid) {
        if let Some(s) = self.flag_sets.iter_mut().find(|s| s.id == set_id) {
            s.flags.retain(|f| !(f.id == flag_id && !f.is_preset));
        }
    }

    /// يحذف مجموعة كاملة (غير preset)
    pub fn remove_set(&mut self, set_id: Uuid) {
        self.flag_sets.retain(|s| {
            s.id != set_id || s.flags.iter().any(|f| f.is_preset)
        });
    }

    // ── بناء الأمر النهائي ────────────────────────────────────────────────────

    /// يبني قائمة وسائط Java الكاملة بالترتيب الصحيح:
    ///
    /// `java [memory] [jvm_flags] [extra_jvm] -jar <jar> [server_args]`
    ///
    /// يُعيد `Vec<String>` جاهزة للتمرير لـ `Command::args()`
    pub fn build_args(&self, jar_path: &str) -> Vec<String> {
        let mut args = Vec::new();

        // 1. ذاكرة
        args.push(self.memory.xmx_flag());
        args.push(self.memory.xms_flag());

        // 2. جميع الفلاغات من المجموعات المُفعَّلة
        for set in &self.flag_sets {
            if !set.enabled { continue; }
            for flag in &set.flags {
                if let Some(built) = flag.build() {
                    args.push(built);
                }
            }
        }

        // 3. وسائط JVM إضافية
        for extra in &self.extra_jvm_args {
            if !extra.trim().is_empty() {
                args.push(extra.clone());
            }
        }

        // 4. تحديد الـ JAR
        args.push("-jar".to_string());
        args.push(jar_path.to_string());

        // 5. وسائط السيرفر
        for arg in &self.server_args {
            if !arg.trim().is_empty() {
                args.push(arg.clone());
            }
        }

        args
    }

    /// يُعيد الأمر الكامل كنص للعرض في الواجهة
    pub fn preview_command(&self, java_exe: &str, jar_path: &str) -> String {
        let args = self.build_args(jar_path);
        format!("{} {}", java_exe, args.join(" "))
    }

    /// عدد الفلاغات المُفعَّلة إجمالاً
    pub fn active_flag_count(&self) -> usize {
        self.flag_sets
            .iter()
            .filter(|s| s.enabled)
            .flat_map(|s| s.flags.iter())
            .filter(|f| f.enabled)
            .count()
    }
}
