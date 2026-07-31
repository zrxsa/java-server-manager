use std::sync::Arc;

use anyhow::Context;
use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;

use crate::app::{AppMessage, AppState, ProcessStatus};
use crate::app::config::ServerConfig;
use crate::console::{LogEntry, LogSource};
use crate::runner::windows_ctl;

/// يُشغّل عملية Java ويُنشئ جميع المهام الخلفية اللازمة
///
/// # Returns
/// `tokio::task::JoinHandle` للمهمة الرئيسية التي تراقب انتهاء العملية.
pub async fn start_process(
    config:     &ServerConfig,
    state:      Arc<Mutex<AppState>>,
    msg_tx:     mpsc::UnboundedSender<AppMessage>,
    stdin_rx:   mpsc::UnboundedReceiver<String>,
    egui_ctx:   egui::Context,
) -> anyhow::Result<()> {
    // ─── 1. بناء الأمر ────────────────────────────────────────────────────────
    let args = config.flags.build_args(&config.jar_path);
    tracing::info!("Starting: {} {:?}", config.java_exe, args);

    let mut cmd = Command::new(&config.java_exe);
    cmd.args(&args)
       .current_dir(&config.working_dir)
       .stdout(std::process::Stdio::piped())
       .stderr(std::process::Stdio::piped())
       .stdin(std::process::Stdio::piped());

    // على Windows: لا تشارك الـ console مع العملية الأب
    #[cfg(target_os = "windows")]
    {
        // CREATE_NEW_PROCESS_GROUP تعزل الـ Ctrl+C عن التطبيق
        cmd.creation_flags(0x00000200u32);
    }

    // ─── 2. إطلاق العملية ────────────────────────────────────────────────────
    let mut child = cmd.spawn().context("Failed to spawn java process")?;
    let pid = child.id().unwrap_or(0);

    // ─── 3. تحديث الحالة ─────────────────────────────────────────────────────
    {
        let mut st = state.lock();
        st.process_status = ProcessStatus::Running;
        st.pid            = Some(pid);
        st.start_time     = Some(std::time::Instant::now());
    }
    let _ = msg_tx.send(AppMessage::ProcessStarted(pid));
    egui_ctx.request_repaint();

    // ─── 4. قراءة stdout بشكل async ─────────────────────────────────────────
    let stdout  = child.stdout.take().expect("stdout must be piped");
    let tx_out  = msg_tx.clone();
    let ctx_out = egui_ctx.clone();
    let stdout_task = tokio::spawn(async move {
        let mut reader = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            let entry = LogEntry::new(line, LogSource::Stdout);
            let _ = tx_out.send(AppMessage::LogLine(entry));
            ctx_out.request_repaint();
        }
    });

    // ─── 5. قراءة stderr ────────────────────────────────────────────────────
    let stderr  = child.stderr.take().expect("stderr must be piped");
    let tx_err  = msg_tx.clone();
    let ctx_err = egui_ctx.clone();
    let stderr_task = tokio::spawn(async move {
        let mut reader = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            let entry = LogEntry::new(line, LogSource::Stderr);
            let _ = tx_err.send(AppMessage::LogLine(entry));
            ctx_err.request_repaint();
        }
    });

    // ─── 6. إرسال stdin (أوامر للسيرفر مثل "stop") ──────────────────────────
    let mut child_stdin = child.stdin.take().expect("stdin must be piped");
    let mut stdin_rx = stdin_rx;
    let stdin_task = tokio::spawn(async move {
        use tokio::io::AsyncWriteExt;
        while let Some(cmd) = stdin_rx.recv().await {
            let line = format!("{}\n", cmd);
            if child_stdin.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
    });

    // ─── 7. انتظار انتهاء العملية ────────────────────────────────────────────
    let exit_status = child.wait().await;

    // أوقف مهام القراءة
    stdout_task.abort();
    stderr_task.abort();
    stdin_task.abort();

    let (exit_code, crashed) = match exit_status {
        Ok(status) => (status.code(), status.code().map_or(true, |c| c != 0)),
        Err(_)     => (None, true),
    };

    {
        let mut st = state.lock();
        st.process_status = if crashed { ProcessStatus::Crashed } else { ProcessStatus::Stopped };
        st.pid            = None;
    }

    let _ = msg_tx.send(AppMessage::ProcessStopped { exit_code, crashed });
    egui_ctx.request_repaint();

    tracing::info!("Process {} exited with code {:?}", pid, exit_code);
    Ok(())
}

/// يوقف العملية الجارية بأمان
pub async fn stop_process(
    pid:           u32,
    state:         Arc<Mutex<AppState>>,
    timeout_secs:  u64,
    egui_ctx:      egui::Context,
) {
    {
        let mut st = state.lock();
        st.process_status = ProcessStatus::Stopping;
    }
    egui_ctx.request_repaint();

    // نُنفّذ الإيقاف في thread منفصل لأنه يحتوي على blocking calls
    tokio::task::spawn_blocking(move || {
        if let Err(e) = windows_ctl::graceful_stop(pid, timeout_secs) {
            tracing::error!("Error during graceful stop: {}", e);
        }
    })
    .await
    .ok();
}
