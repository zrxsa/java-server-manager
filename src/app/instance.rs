use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;
use tokio::runtime::Handle;
use tokio::sync::mpsc as tokio_mpsc;
use uuid::Uuid;

use crate::app::config::ServerConfig;
use crate::app::{AppMessage, AppState, ProcessStatus};
use crate::console::{LogEntry, LogSource};
use crate::runner;
use crate::ui::panels::{ConsolePanel, FlagsPanel};
use crate::watchdog;
use crate::webhook;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Tab {
    Console,
    Flags,
    Watchdog,
    Config,
}

pub struct ServerInstance {
    pub id:              Uuid,
    pub config:          ServerConfig,
    pub state:           Arc<Mutex<AppState>>,
    pub msg_rx:          std::sync::mpsc::Receiver<AppMessage>,
    pub msg_tx:          std::sync::mpsc::SyncSender<AppMessage>,
    pub stdin_tx:        Option<tokio_mpsc::UnboundedSender<String>>,
    pub watchdog_handle: Option<tokio::task::JoinHandle<()>>,
    pub webhook_handle:  Option<tokio::task::JoinHandle<()>>,
    pub runner_handle:   Option<tokio::task::JoinHandle<()>>,
    pub console_panel:   ConsolePanel,
    pub flags_panel:     FlagsPanel,
    pub active_tab:      Tab,
    pub error_messages:  Vec<String>,
}

impl ServerInstance {
    pub fn new(config: ServerConfig) -> Self {
        let id = config.id;
        let state = Arc::new(Mutex::new(AppState::new()));
        let (msg_tx, msg_rx) = std::sync::mpsc::sync_channel(2048);

        Self {
            id,
            config,
            state,
            msg_rx,
            msg_tx,
            stdin_tx:        None,
            watchdog_handle: None,
            webhook_handle:  None,
            runner_handle:   None,
            console_panel:   ConsolePanel::default(),
            flags_panel:     FlagsPanel::default(),
            active_tab:      Tab::Console,
            error_messages:  Vec::new(),
        }
    }

    pub fn start_server(&mut self, rt_handle: &Handle, ctx: &egui::Context) {
        if self.config.jar_path.is_empty() {
            self.error_messages.push("JAR path is empty!".to_string());
            return;
        }

        let (stdin_tx, stdin_rx) = tokio_mpsc::unbounded_channel::<String>();
        self.stdin_tx = Some(stdin_tx);

        let state     = Arc::clone(&self.state);
        let config    = self.config.clone();
        let egui_ctx  = ctx.clone();

        let msg_tx_sync = self.msg_tx.clone();
        let (async_tx, mut async_rx) = tokio_mpsc::unbounded_channel::<AppMessage>();

        let bridge_ctx = egui_ctx.clone();
        let bridge_tx  = msg_tx_sync.clone();
        rt_handle.spawn(async move {
            while let Some(msg) = async_rx.recv().await {
                let _ = bridge_tx.send(msg);
                bridge_ctx.request_repaint();
            }
        });

        let state_runner = Arc::clone(&state);
        let ctx_runner   = egui_ctx.clone();
        let tx_runner    = async_tx.clone();

        let handle = rt_handle.spawn(async move {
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

        if self.config.watchdog.enabled {
            let state_wd  = Arc::clone(&state);
            let wd_config = self.config.watchdog.clone();
            let tx_wd     = async_tx.clone();
            let ctx_wd    = egui_ctx.clone();

            let wd_handle = rt_handle.spawn(async move {
                watchdog::run_watchdog(state_wd, wd_config, tx_wd, ctx_wd, Instant::now()).await;
            });
            self.watchdog_handle = Some(wd_handle);
        }

        if self.config.webhook.enabled && !self.config.webhook.url.is_empty() {
            let state_wh  = Arc::clone(&state);
            let wh_config = self.config.webhook.clone();
            let tx_wh     = async_tx.clone();
            let ctx_wh    = egui_ctx.clone();

            let wh_handle = rt_handle.spawn(async move {
                webhook::run_webhook_sender(state_wh, wh_config, tx_wh, ctx_wh).await;
            });
            self.webhook_handle = Some(wh_handle);
        }
    }

    pub fn stop_server(&mut self, rt_handle: &Handle, ctx: &egui::Context) {
        let pid = self.state.lock().pid;
        if let Some(pid) = pid {
            let state      = Arc::clone(&self.state);
            let ctx_cloned = ctx.clone();
            rt_handle.spawn(async move {
                runner::stop_process(pid, state, 30, ctx_cloned).await;
            });
        }

        if let Some(h) = self.watchdog_handle.take() { h.abort(); }
        if let Some(h) = self.webhook_handle.take()  { h.abort(); }

        self.stdin_tx = None;
    }

    pub fn process_messages(&mut self) {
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
                st.console_buffer.push(entry.clone());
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
                tracing::warn!("Watchdog restart triggered: {}", reason);
            }

            AppMessage::InternalError(e) => {
                self.error_messages.push(e);
            }
        }
    }

    pub fn on_exit(&mut self) {
        let pid = self.state.lock().pid;
        if let Some(pid) = pid {
            let _ = crate::runner::windows_ctl::graceful_stop(pid, 5);
        }

        if let Some(h) = self.watchdog_handle.take() { h.abort(); }
        if let Some(h) = self.webhook_handle.take()  { h.abort(); }
        if let Some(h) = self.runner_handle.take()   { h.abort(); }
    }
}
