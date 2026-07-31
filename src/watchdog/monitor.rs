use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use sysinfo::{Pid, System, ProcessesToUpdate};
use tokio::sync::mpsc;

use crate::app::{AppMessage, AppState, ResourceSnapshot};
use crate::app::config::{RestartRule, WatchdogConfig};

/// خدمة مراقبة الموارد وتطبيق قواعد إعادة التشغيل
///
/// تعمل في tokio task منفصلة وتُرسل:
/// - `AppMessage::ResourceUpdate` كل `check_interval_secs`
/// - `AppMessage::WatchdogRestart` عند تطبيق أي قاعدة
pub async fn run_watchdog(
    state:    Arc<Mutex<AppState>>,
    config:   WatchdogConfig,
    msg_tx:   mpsc::UnboundedSender<AppMessage>,
    egui_ctx: egui::Context,
    start_time: Instant,
) {
    let mut sys = System::new();
    let ram_total = sys.total_memory();
    let interval = Duration::from_secs(config.check_interval_secs);

    // متتبّعات زمنية لشروط الاستمرار (CPU/RAM عالي لمدة معينة)
    let mut cpu_high_since:  Option<Instant> = None;
    let mut ram_high_since:  Option<Instant> = None;

    // متتبّع إعادة التشغيل المجدولة
    let mut last_scheduled = start_time;

    tracing::info!("Watchdog started");

    loop {
        tokio::time::sleep(interval).await;

        // الحصول على PID العملية الحالية
        let pid = {
            let st = state.lock();
            match st.pid {
                Some(p) => p,
                None    => {
                    // العملية توقفت — تحقق من OnCrash
                    if should_restart_on_crash(&config, &state) {
                        let _ = msg_tx.send(AppMessage::WatchdogRestart(
                            "Process crashed — auto-restart triggered".to_string(),
                        ));
                        egui_ctx.request_repaint();
                    }
                    continue;
                }
            }
        };

        // قراءة موارد العملية
        let sysinfo_pid = Pid::from_u32(pid);
        sys.refresh_processes(ProcessesToUpdate::Some(&[sysinfo_pid]));

        let snapshot = if let Some(proc) = sys.process(sysinfo_pid) {
            ResourceSnapshot {
                cpu_percent:     proc.cpu_usage(),
                ram_used_bytes:  proc.memory(),
                ram_total_bytes: ram_total,
                sampled_at:      Some(Instant::now()),
            }
        } else {
            ResourceSnapshot::default()
        };

        // حفظ اللقطة في الحالة
        {
            let mut st = state.lock();
            st.resource = snapshot.clone();
        }

        let _ = msg_tx.send(AppMessage::ResourceUpdate(snapshot.clone()));
        egui_ctx.request_repaint();

        // ─── تطبيق قواعد إعادة التشغيل ─────────────────────────────────
        for rule in &config.rules {
            match rule {
                RestartRule::CpuThreshold { percent, duration_secs } => {
                    if snapshot.cpu_percent > *percent {
                        let since = cpu_high_since.get_or_insert(Instant::now());
                        if since.elapsed().as_secs() >= *duration_secs {
                            cpu_high_since = None;
                            let reason = format!(
                                "CPU {:.1}% > {:.1}% for {}s",
                                snapshot.cpu_percent, percent, duration_secs
                            );
                            send_restart(&msg_tx, &egui_ctx, reason);
                        }
                    } else {
                        cpu_high_since = None;
                    }
                }

                RestartRule::RamThreshold { percent, duration_secs } => {
                    let ram_pct = snapshot.ram_percent();
                    if ram_pct > *percent {
                        let since = ram_high_since.get_or_insert(Instant::now());
                        if since.elapsed().as_secs() >= *duration_secs {
                            ram_high_since = None;
                            let reason = format!(
                                "RAM {:.1}% > {:.1}% for {}s",
                                ram_pct, percent, duration_secs
                            );
                            send_restart(&msg_tx, &egui_ctx, reason);
                        }
                    } else {
                        ram_high_since = None;
                    }
                }

                RestartRule::ScheduledRestart { interval_secs } => {
                    if last_scheduled.elapsed().as_secs() >= *interval_secs {
                        last_scheduled = Instant::now();
                        send_restart(
                            &msg_tx,
                            &egui_ctx,
                            format!("Scheduled restart every {}s", interval_secs),
                        );
                    }
                }

                // OnCrash يُعالَج أعلاه عند غياب PID
                RestartRule::OnCrash { .. } => {}
            }
        }
    }
}

fn should_restart_on_crash(config: &WatchdogConfig, state: &Arc<Mutex<AppState>>) -> bool {
    let crashed = {
        let st = state.lock();
        matches!(st.process_status, crate::app::ProcessStatus::Crashed)
    };
    if !crashed { return false; }
    config.rules.iter().any(|r| matches!(r, RestartRule::OnCrash { enabled: true }))
}

fn send_restart(
    tx:  &mpsc::UnboundedSender<AppMessage>,
    ctx: &egui::Context,
    reason: String,
) {
    tracing::warn!("Watchdog restart: {}", reason);
    let _ = tx.send(AppMessage::WatchdogRestart(reason));
    ctx.request_repaint();
}
