//! Event-driven POSIX PTY driver backed by `aurora_bridge::BridgeDaemon` (no polling loop).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use aurora_blocks::CommandBlock;
use aurora_bridge::{BridgeDaemon, BridgeRequest, BridgeResponse};
use aurora_core::{KittyKeyboardProtocol, TerminalGrid};
use aurora_tools::{
    InstantReplayBuffer, KeychainManager, QuickSelectMatch, QuickSelectScanner, SmartClipboard,
    TriggerAction, TriggerEngine, WatermarkBadge,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerminalDriverSnapshot {
    pub cwd: Option<String>,
    pub replay_lines: Vec<Vec<String>>,
    pub branch: Option<String>,
}

/// Manages active `BridgeDaemon` session, kernel `poll(2)` wakeup thread, replay buffer, and tools.
pub struct PtyDriver {
    daemon: Arc<BridgeDaemon>,
    session_id: String,
    alive: Arc<AtomicBool>,
    pub protocol: KittyKeyboardProtocol,
    pub replay: InstantReplayBuffer,
    pub triggers: TriggerEngine,
    pub branch_badge: Option<WatermarkBadge>,
    pub last_trigger_alert: Option<String>,
    pub history_lines: Vec<String>,
}

impl PtyDriver {
    pub fn spawn(
        shell: Option<String>,
        cwd: Option<String>,
        branch: Option<String>,
        rows: u16,
        cols: u16,
        on_wakeup: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        let daemon = Arc::new(BridgeDaemon::new());
        let resp = daemon.handle_request(BridgeRequest::Spawn {
            shell,
            cwd,
            rows,
            cols,
        });
        let session_id = match resp {
            BridgeResponse::Spawned { session_id } => session_id,
            BridgeResponse::Error(e) => return Err(e),
            _ => return Err("unexpected daemon spawn response".to_owned()),
        };

        let alive = Arc::new(AtomicBool::new(true));
        if let Some(fd) = daemon.session_raw_fd(&session_id) {
            let d = Arc::clone(&daemon);
            let sid = session_id.clone();
            let flag = Arc::clone(&alive);
            thread::Builder::new()
                .name("aurora-pty-reader".to_owned())
                .spawn(move || {
                    let mut buf = [0_u8; 8192];
                    let mut pfd = libc::pollfd {
                        fd,
                        events: libc::POLLIN,
                        revents: 0,
                    };
                    while flag.load(Ordering::Acquire) {
                        // Kernel wait until PTY writes bytes or closes (0% idle CPU, zero 25ms timer).
                        let pr = unsafe { libc::poll(&mut pfd, 1, 250) };
                        if pr < 0 {
                            break;
                        }
                        if pr == 0 {
                            if !d.session_alive(&sid) {
                                break;
                            }
                            continue;
                        }
                        let mut got_bytes = false;
                        loop {
                            match d.read_session_output(&sid, &mut buf) {
                                Ok(0) => break,
                                Ok(_) => got_bytes = true,
                                Err(_) => {
                                    flag.store(false, Ordering::Release);
                                    break;
                                }
                            }
                        }
                        if got_bytes {
                            on_wakeup();
                        }
                        if (pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0
                            && !d.session_alive(&sid)
                        {
                            break;
                        }
                    }
                    on_wakeup();
                })
                .map_err(|e| e.to_string())?;
        }

        let mut triggers = TriggerEngine::new();
        let _ = triggers.add_rule(aurora_tools::TriggerRule {
            id: "error-alert".to_owned(),
            pattern: r"(?i)(error:|panic:|fatal:)".to_owned(),
            action: TriggerAction::Notification {
                title: "AuroraTerm Alert".to_owned(),
                message: "Error signature observed".to_owned(),
            },
            enabled: true,
        });

        Ok(Self {
            daemon,
            session_id,
            alive,
            protocol: KittyKeyboardProtocol::new(),
            replay: InstantReplayBuffer::new(120),
            triggers,
            branch_badge: branch.as_deref().map(WatermarkBadge::git_branch),
            last_trigger_alert: None,
            history_lines: Vec::new(),
        })
    }

    pub fn write_bytes(&self, data: &[u8]) {
        let _ = self.daemon.handle_request(BridgeRequest::Write {
            session_id: self.session_id.clone(),
            data: data.to_vec(),
        });
    }

    pub fn resize(&self, rows: u16, cols: u16) {
        let _ = self.daemon.handle_request(BridgeRequest::Resize {
            session_id: self.session_id.clone(),
            rows: rows.max(4),
            cols: cols.max(16),
        });
    }

    pub fn clear(&self) {
        self.daemon.clear_session_screen(&self.session_id);
    }

    pub fn visit_grid<R>(&self, f: impl FnOnce(&TerminalGrid, &[CommandBlock]) -> R) -> Option<R> {
        self.daemon
            .visit_session(&self.session_id, |s| f(&s.grid, s.collector.blocks()))
    }

    pub fn capture_replay_and_triggers(&mut self) {
        if let Some((rows, cols, lines)) =
            self.visit_grid(|g, _| (g.rows(), g.cols(), g.visible_text_lines()))
        {
            let joined = lines.join("\n");
            let alerts = self.triggers.process_text(&joined);
            if !alerts.is_empty() {
                self.last_trigger_alert = Some(format!("{} trigger(s) matched", alerts.len()));
            }
            self.replay.capture(rows, cols, lines);
        }
    }

    #[must_use]
    pub fn quickselect_matches(&self) -> Vec<QuickSelectMatch> {
        self.visit_grid(|g, _| {
            let owned = g.visible_text_lines();
            let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
            QuickSelectScanner::scan_lines(&refs)
        })
        .unwrap_or_default()
    }

    #[must_use]
    pub fn export_blocks_markdown(&self) -> String {
        self.visit_grid(|g, blocks| {
            if blocks.is_empty() {
                format!("```text\n{}\n```", g.visible_text_lines().join("\n"))
            } else {
                blocks
                    .iter()
                    .map(|b| format!("### `$ {}`\n```text\n{}\n```", b.command, b.output))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            }
        })
        .unwrap_or_default()
    }

    #[must_use]
    pub fn sanitize_copy(text: &str) -> (String, bool) {
        if let Some(secret) = SmartClipboard::detect_secret(text) {
            (format!("[REDACTED {:?}]", secret), true)
        } else {
            (text.to_owned(), false)
        }
    }

    #[must_use]
    pub fn keychain_secret(service: &str, account: &str) -> Option<String> {
        KeychainManager::get_password(service, account)
            .ok()
            .flatten()
    }
}

impl Drop for PtyDriver {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        let _ = self.daemon.handle_request(BridgeRequest::Kill {
            session_id: self.session_id.clone(),
        });
    }
}

/// Thread-safe holder shared between Metal view redraws and overlays.
pub type SharedPtyDriver = Arc<Mutex<PtyDriver>>;
