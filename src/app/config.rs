use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::flags::FlagsEngine;

// ─── Watchdog Config ──────────────────────────────────────────────────────────

/// شروط إعادة التشغيل التلقائي
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RestartRule {
    /// إعادة التشغيل إذا تجاوز CPU عتبة لمدة معينة
    CpuThreshold {
        percent:      f32,
        duration_secs: u64,
    },
    /// إعادة التشغيل إذا تجاوز RAM عتبة
    RamThreshold {
        percent:      f32,
        duration_secs: u64,
    },
    /// إعادة التشغيل عند انهيار العملية
    OnCrash {
        enabled: bool,
    },
    /// إعادة التشغيل بجدول زمني (بعد N ثانية من آخر بداية)
    ScheduledRestart {
        interval_secs: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchdogConfig {
    pub enabled:              bool,
    /// كم ثانية بين كل قراءة للـ CPU/RAM
    pub check_interval_secs:  u64,
    pub rules:                Vec<RestartRule>,
    /// أقصى عدد مرات إعادة تشغيل في الساعة (0 = غير محدود)
    pub max_restarts_per_hour: u8,
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            enabled:              false,
            check_interval_secs:  30,
            rules:                vec![
                RestartRule::OnCrash { enabled: true },
                RestartRule::CpuThreshold { percent: 95.0, duration_secs: 120 },
                RestartRule::RamThreshold { percent: 90.0, duration_secs: 60  },
            ],
            max_restarts_per_hour: 5,
        }
    }
}

// ─── Webhook Config ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub enabled:           bool,
    pub url:               String,
    /// كل كم ثانية يُرسَل batch من السجلات
    pub send_interval_secs: u64,
    /// اسم السيرفر يظهر في رسائل Discord
    pub server_name:       String,
    /// لون الـ embed (hex)
    pub embed_color:       u32,
}

impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            enabled:           false,
            url:               String::new(),
            send_interval_secs: 60,
            server_name:       "Java Server".to_string(),
            embed_color:       0x5865F2, // Discord Blurple
        }
    }
}

// ─── ServerConfig ─────────────────────────────────────────────────────────────

/// الإعدادات الكاملة لسيرفر واحد — تُحفظ في TOML
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// المعرف الفريد للسيرفر
    #[serde(default = "Uuid::new_v4")]
    pub id:          Uuid,
    /// اسم السيرفر (للعرض فقط)
    pub name:        String,
    /// مسار ملف JAR
    pub jar_path:    String,
    /// مسار مجلد العمل (working directory)
    pub working_dir: String,
    /// مسار أو اسم برنامج java
    pub java_exe:    String,
    /// إعدادات الفلاغات
    pub flags:       FlagsEngine,
    /// إعدادات Watchdog
    pub watchdog:    WatchdogConfig,
    /// إعدادات Webhook
    pub webhook:     WebhookConfig,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            id:          Uuid::new_v4(),
            name:        "My Server".to_string(),
            jar_path:    String::new(),
            working_dir: String::new(),
            java_exe:    "java".to_string(),
            flags:       FlagsEngine::default(),
            watchdog:    WatchdogConfig::default(),
            webhook:     WebhookConfig::default(),
        }
    }
}

impl ServerConfig {
    /// يحمّل الـ config من ملف TOML
    pub fn load_from_file(path: &std::path::Path) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let cfg: Self = toml::from_str(&content)?;
        Ok(cfg)
    }

    /// يحفظ الـ config إلى ملف TOML
    #[allow(dead_code)]
    pub fn save_to_file(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// يُعيد مسار ملف الـ config الافتراضي في AppData
    pub fn default_config_path() -> std::path::PathBuf {
        if let Some(dirs) = directories::ProjectDirs::from("com", "jsm", "JavaServerManager") {
            let config_dir = dirs.config_dir().to_path_buf();
            let _ = std::fs::create_dir_all(&config_dir);
            config_dir.join("server_config.toml")
        } else {
            std::path::PathBuf::from("server_config.toml")
        }
    }
}

// ─── AppConfig (Multi-Server) ──────────────────────────────────────────────────

/// إعدادات التطبيق الكلية التي تجرّب قائمة بالـ ServerConfigs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_server_id: Option<Uuid>,
    pub servers:          Vec<ServerConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let default_server = ServerConfig::default();
        let id = default_server.id;
        Self {
            active_server_id: Some(id),
            servers:          vec![default_server],
        }
    }
}

impl AppConfig {
    /// يحمّل إعدادات التطبيق متعددة السيرفرات مع ترحيل تلقائي من الملفات القديمة
    pub fn load_from_file(path: &std::path::Path) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        
        // 1. محاولة قراءة AppConfig الجديد
        if let Ok(mut app_cfg) = toml::from_str::<AppConfig>(&content) {
            if app_cfg.servers.is_empty() {
                app_cfg.servers.push(ServerConfig::default());
            }
            if app_cfg.active_server_id.is_none()
                || !app_cfg.servers.iter().any(|s| Some(s.id) == app_cfg.active_server_id)
            {
                app_cfg.active_server_id = Some(app_cfg.servers[0].id);
            }
            return Ok(app_cfg);
        }

        // 2. تجربة الترحيل من ملف single ServerConfig قديم
        if let Ok(single_cfg) = toml::from_str::<ServerConfig>(&content) {
            let id = single_cfg.id;
            return Ok(AppConfig {
                active_server_id: Some(id),
                servers:          vec![single_cfg],
            });
        }

        // 3. أيضاً التحقق من المسار القديم server_config.toml إن وُجد
        let legacy_path = ServerConfig::default_config_path();
        if legacy_path.exists() && legacy_path != path {
            if let Ok(single_cfg) = ServerConfig::load_from_file(&legacy_path) {
                let id = single_cfg.id;
                return Ok(AppConfig {
                    active_server_id: Some(id),
                    servers:          vec![single_cfg],
                });
            }
        }

        anyhow::bail!("Invalid configuration format")
    }

    /// يحفظ الإعدادات في ملف app_config.toml
    pub fn save_to_file(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// يُعيد مسار ملف AppConfig الرئيسي
    pub fn default_app_config_path() -> std::path::PathBuf {
        if let Some(dirs) = directories::ProjectDirs::from("com", "jsm", "JavaServerManager") {
            let config_dir = dirs.config_dir().to_path_buf();
            let _ = std::fs::create_dir_all(&config_dir);
            config_dir.join("app_config.toml")
        } else {
            std::path::PathBuf::from("app_config.toml")
        }
    }
}
