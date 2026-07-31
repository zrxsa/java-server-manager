use serde_json::json;

use crate::app::config::WebhookConfig;
use crate::app::ResourceSnapshot;
use crate::console::{LogEntry, LogLevel};

/// يبني payload مناسب لـ Discord Webhook من batch من السجلات
pub fn build_discord_payload(
    entries:   &[LogEntry],
    cfg:       &WebhookConfig,
    resource:  &ResourceSnapshot,
) -> serde_json::Value {
    if entries.is_empty() {
        return json!({
            "username": "Server Manager",
            "embeds": [{
                "title": format!("📊 {} — Heartbeat", cfg.server_name),
                "color": cfg.embed_color,
                "description": "No new log entries.",
                "footer": { "text": format!("CPU: {:.1}% | RAM: {:.0}/{:.0} MB",
                    resource.cpu_percent,
                    resource.ram_used_mb(),
                    resource.ram_total_mb(),
                )},
            }]
        });
    }

    // اكتشاف أعلى مستوى خطورة في الـ batch
    let highest_level = entries.iter().map(|e| &e.level).max_by_key(|l| match l {
        LogLevel::Error   => 4,
        LogLevel::Warn    => 3,
        LogLevel::Info    => 2,
        LogLevel::Debug   => 1,
        LogLevel::Unknown => 0,
    }).cloned().unwrap_or(LogLevel::Unknown);

    let embed_color = match highest_level {
        LogLevel::Error => 0xFF4444u32,
        LogLevel::Warn  => 0xFFCC00u32,
        LogLevel::Info  => cfg.embed_color,
        _               => cfg.embed_color,
    };

    let title_icon = match highest_level {
        LogLevel::Error => "🔴",
        LogLevel::Warn  => "🟡",
        LogLevel::Info  => "🟢",
        _               => "⚪",
    };

    // بناء نص السجلات (Discord embed max 4096 chars)
    let mut description = String::new();
    for entry in entries.iter().rev().take(25) {
        let ts   = entry.timestamp.format("%H:%M:%S");
        let lvl  = match entry.level {
            LogLevel::Error   => "ERR",
            LogLevel::Warn    => "WRN",
            LogLevel::Info    => "INF",
            LogLevel::Debug   => "DBG",
            LogLevel::Unknown => "   ",
        };
        let line = format!("`[{}] [{}]` {}\n", ts, lvl, truncate(&entry.content, 200));
        if description.len() + line.len() > 3900 {
            description.push_str("*…truncated*\n");
            break;
        }
        description.push_str(&line);
    }

    json!({
        "username": "Server Manager",
        "avatar_url": "https://i.imgur.com/4M34hi2.png",
        "embeds": [{
            "title": format!("{} {} — Log Report", title_icon, cfg.server_name),
            "color": embed_color,
            "description": description,
            "fields": [
                {
                    "name": "📈 CPU",
                    "value": format!("{:.1}%", resource.cpu_percent),
                    "inline": true
                },
                {
                    "name": "💾 RAM",
                    "value": format!("{:.0} / {:.0} MB", resource.ram_used_mb(), resource.ram_total_mb()),
                    "inline": true
                },
                {
                    "name": "📄 Entries",
                    "value": format!("{}", entries.len()),
                    "inline": true
                }
            ],
            "footer": {
                "text": format!("Java Server Manager • {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))
            }
        }]
    })
}

fn truncate(s: &str, max_chars: usize) -> &str {
    if s.len() <= max_chars {
        s
    } else {
        &s[..s.char_indices()
               .map(|(i, _)| i)
               .nth(max_chars)
               .unwrap_or(s.len())]
    }
}
