use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use governor::{DefaultDirectRateLimiter, Quota, RateLimiter};
use parking_lot::Mutex;
use tokio::sync::mpsc;

use crate::app::{AppMessage, AppState, ResourceSnapshot};
use crate::app::config::WebhookConfig;
use crate::console::LogEntry;
use crate::webhook::formatter;

/// خدمة إرسال Discord Webhook
///
/// تعمل في tokio task منفصل وترسل batch من السجلات كل N ثانية.
/// تحترم Discord rate limits عبر token-bucket limiter.
pub async fn run_webhook_sender(
    state:    Arc<Mutex<AppState>>,
    config:   WebhookConfig,
    msg_tx:   mpsc::UnboundedSender<AppMessage>,
    egui_ctx: egui::Context,
) {
    if !config.enabled || config.url.is_empty() {
        tracing::info!("Webhook sender disabled or URL empty — not starting");
        return;
    }

    let client = reqwest::Client::new();
    let interval = Duration::from_secs(config.send_interval_secs.max(10));

    // Rate limiter: 2 requests / second (آمن لـ Discord webhooks)
    let quota = Quota::per_second(NonZeroU32::new(2).unwrap());
    let limiter: DefaultDirectRateLimiter = RateLimiter::direct(quota);

    tracing::info!("Webhook sender started — interval {}s", config.send_interval_secs);

    loop {
        tokio::time::sleep(interval).await;

        // استخراج السجلات المعلّقة من الحالة
        let (entries, resource) = {
            let mut st = state.lock();
            let entries: Vec<LogEntry> = st.webhook_pending.drain(..).collect();
            let resource = st.resource.clone();
            (entries, resource)
        };

        let payload = formatter::build_discord_payload(&entries, &config, &resource);

        // انتظار rate limiter (non-blocking polling)
        loop {
            if limiter.check().is_ok() { break; }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        match client
            .post(&config.url)
            .json(&payload)
            .timeout(Duration::from_secs(10))
            .send()
            .await
        {
            Ok(resp) => {
                let status = resp.status();
                if status == 429 {
                    // Too Many Requests — استخرج Retry-After
                    if let Some(retry_after) = resp
                        .headers()
                        .get("retry-after")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse::<u64>().ok())
                    {
                        tracing::warn!("Discord rate limit — waiting {}ms", retry_after);
                        tokio::time::sleep(Duration::from_millis(retry_after)).await;
                    }
                } else if status.is_success() {
                    tracing::info!("Webhook sent ({} entries)", entries.len());
                    let mut st = state.lock();
                    st.last_webhook_sent = Some(std::time::Instant::now());
                    egui_ctx.request_repaint();
                } else {
                    tracing::error!("Webhook error: HTTP {}", status);
                }
            }
            Err(e) => {
                tracing::error!("Webhook request failed: {}", e);
                let _ = msg_tx.send(AppMessage::InternalError(
                    format!("Webhook failed: {}", e)
                ));
            }
        }
    }
}
