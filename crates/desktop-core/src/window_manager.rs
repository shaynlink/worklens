//! OS Window Manager state, lifecycle (`Visible`/`Hidden`/`Frozen`), LiliaDB freezing, and reducer.

use std::collections::BTreeMap;

use ferro_sdk::{WindowDescriptor, WindowId, WindowStyle};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use worklens_core::Operation;

use crate::effects::DesktopEffect;
use crate::reducer_settings::queue_op;
use crate::state::{DesktopState, OpenWindowRecord};

pub const FROZEN_WINDOWS_PREF_KEY: &str = "frozen_windows.index";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowLifecycleState {
    #[default]
    Visible,
    Hidden,
    Frozen,
    Destroyed,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowDockMode {
    #[default]
    Docked,
    Floating,
    NativeDetached,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowCloseMode {
    Terminate,
    KeepActive,
    FreezeToDisk,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManagedWindowKind {
    AuroraTerminal,
    GitTerminalDrawer,
    WorkspaceInspector,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManagedWindowEntry {
    pub id: String,
    pub title: String,
    pub kind: ManagedWindowKind,
    pub dock_mode: WindowDockMode,
    pub dock_slot: String,
    pub state: WindowLifecycleState,
    pub always_on_top: bool,
    pub width: f64,
    pub height: f64,
    pub snapshot: Option<Value>,
}

#[derive(Clone, Debug, Default)]
pub struct WindowManagerState {
    pub entries: BTreeMap<String, ManagedWindowEntry>,
    pub active_id: Option<String>,
    pub next_seq: u64,
}

impl WindowManagerState {
    #[must_use]
    pub fn next_window_id(&mut self, prefix: &str) -> String {
        self.next_seq = self.next_seq.saturating_add(1);
        format!("{prefix}-{}", self.next_seq)
    }

    #[must_use]
    pub fn frozen_payload(&self) -> Value {
        let frozen: Vec<&ManagedWindowEntry> = self
            .entries
            .values()
            .filter(|e| matches!(e.state, WindowLifecycleState::Frozen))
            .collect();
        json!(frozen)
    }
}

#[derive(Clone, Debug)]
pub enum WindowManagerEvent {
    Spawn {
        title: String,
        kind: ManagedWindowKind,
        dock_mode: WindowDockMode,
        width: f64,
        height: f64,
    },
    Close {
        id: String,
        mode: WindowCloseMode,
        snapshot: Option<Value>,
    },
    Restore(String),
    Duplicate(String),
    ToggleAlwaysOnTop(String),
    SetDockMode {
        id: String,
        mode: WindowDockMode,
    },
    SaveSnapshot {
        id: String,
        snapshot: Value,
    },
}

pub(crate) fn reduce_window_manager(
    state: &mut DesktopState,
    event: WindowManagerEvent,
) -> Vec<DesktopEffect> {
    match event {
        WindowManagerEvent::Spawn {
            title,
            kind,
            dock_mode,
            width,
            height,
        } => {
            let id = state.window_manager.next_window_id("aurora-win");
            let entry = ManagedWindowEntry {
                id: id.clone(),
                title: title.clone(),
                kind,
                dock_mode,
                dock_slot: "bottom-dock".to_owned(),
                state: WindowLifecycleState::Visible,
                always_on_top: matches!(dock_mode, WindowDockMode::Floating),
                width: width.max(480.0),
                height: height.max(260.0),
                snapshot: None,
            };
            state.window_manager.active_id = Some(id.clone());
            state.window_manager.entries.insert(id.clone(), entry);
            apply_dock_visibility(
                state,
                &id,
                dock_mode,
                title,
                width,
                height,
                matches!(dock_mode, WindowDockMode::Floating),
            )
        }
        WindowManagerEvent::Close { id, mode, snapshot } => {
            let Some(entry) = state.window_manager.entries.get_mut(&id) else {
                return vec![];
            };
            if let Some(snap) = snapshot {
                entry.snapshot = Some(snap);
            }
            let was_detached = matches!(entry.dock_mode, WindowDockMode::NativeDetached);
            match mode {
                WindowCloseMode::KeepActive => {
                    entry.state = WindowLifecycleState::Hidden;
                    if was_detached {
                        return close_native_window_effects(state, &id);
                    }
                    vec![]
                }
                WindowCloseMode::FreezeToDisk => {
                    entry.state = WindowLifecycleState::Frozen;
                    let mut effects = if was_detached {
                        close_native_window_effects(state, &id)
                    } else {
                        vec![]
                    };
                    effects.push(persist_frozen_windows(state));
                    effects
                }
                WindowCloseMode::Terminate => {
                    state.window_manager.entries.remove(&id);
                    let mut effects = if was_detached {
                        close_native_window_effects(state, &id)
                    } else {
                        vec![]
                    };
                    effects.push(persist_frozen_windows(state));
                    effects
                }
            }
        }
        WindowManagerEvent::Restore(id) => {
            let Some(entry) = state.window_manager.entries.get_mut(&id) else {
                return vec![];
            };
            let was_frozen = matches!(entry.state, WindowLifecycleState::Frozen);
            entry.state = WindowLifecycleState::Visible;
            let dock_mode = entry.dock_mode;
            let title = entry.title.clone();
            let width = entry.width;
            let height = entry.height;
            let aot = entry.always_on_top;
            state.window_manager.active_id = Some(id.clone());
            let mut effects =
                apply_dock_visibility(state, &id, dock_mode, title, width, height, aot);
            if was_frozen {
                effects.push(persist_frozen_windows(state));
            }
            effects
        }
        WindowManagerEvent::Duplicate(id) => {
            let Some(src) = state.window_manager.entries.get(&id).cloned() else {
                return vec![];
            };
            let new_id = state.window_manager.next_window_id("aurora-win");
            let copy = ManagedWindowEntry {
                id: new_id.clone(),
                title: format!("{} Copy", src.title),
                state: WindowLifecycleState::Visible,
                ..src
            };
            let dock_mode = copy.dock_mode;
            let title = copy.title.clone();
            let width = copy.width;
            let height = copy.height;
            let aot = copy.always_on_top;
            state.window_manager.active_id = Some(new_id.clone());
            state.window_manager.entries.insert(new_id.clone(), copy);
            apply_dock_visibility(state, &new_id, dock_mode, title, width, height, aot)
        }
        WindowManagerEvent::ToggleAlwaysOnTop(id) => {
            let Some(entry) = state.window_manager.entries.get_mut(&id) else {
                return vec![];
            };
            entry.always_on_top = !entry.always_on_top;
            let aot = entry.always_on_top;
            let win_id = WindowId::new(id);
            if let Some(rec) = state.windows.get_mut(&win_id) {
                rec.always_on_top = aot;
            }
            vec![DesktopEffect::SetWindowAlwaysOnTop {
                id: win_id,
                always_on_top: aot,
            }]
        }
        WindowManagerEvent::SetDockMode { id, mode } => {
            let Some(entry) = state.window_manager.entries.get_mut(&id) else {
                return vec![];
            };
            let prev = entry.dock_mode;
            entry.dock_mode = mode;
            entry.state = WindowLifecycleState::Visible;
            let title = entry.title.clone();
            let width = entry.width;
            let height = entry.height;
            let aot = entry.always_on_top;
            if matches!(prev, WindowDockMode::NativeDetached)
                && !matches!(mode, WindowDockMode::NativeDetached)
            {
                state.terminal_drawer_open =
                    matches!(mode, WindowDockMode::Docked | WindowDockMode::Floating);
                return close_native_window_effects(state, &id);
            }
            apply_dock_visibility(state, &id, mode, title, width, height, aot)
        }
        WindowManagerEvent::SaveSnapshot { id, snapshot } => {
            if let Some(entry) = state.window_manager.entries.get_mut(&id) {
                entry.snapshot = Some(snapshot);
                if matches!(entry.state, WindowLifecycleState::Frozen) {
                    return vec![persist_frozen_windows(state)];
                }
            }
            vec![]
        }
    }
}

pub(crate) fn apply_frozen_windows_pref(state: &mut DesktopState, value: &Value) {
    let Ok(items) = serde_json::from_value::<Vec<ManagedWindowEntry>>(value.clone()) else {
        return;
    };
    for mut item in items {
        item.state = WindowLifecycleState::Frozen;
        state
            .window_manager
            .entries
            .entry(item.id.clone())
            .or_insert(item);
    }
}

fn persist_frozen_windows(state: &mut DesktopState) -> DesktopEffect {
    let payload = state.window_manager.frozen_payload();
    queue_op(
        state,
        Operation::PreferencesSet,
        None,
        json!({ "key": FROZEN_WINDOWS_PREF_KEY, "value": payload }),
    )
}

fn close_native_window_effects(state: &mut DesktopState, id: &str) -> Vec<DesktopEffect> {
    let win_id = WindowId::new(id);
    state.windows.remove(&win_id);
    vec![DesktopEffect::CloseWindow(win_id)]
}

fn apply_dock_visibility(
    state: &mut DesktopState,
    id: &str,
    dock_mode: WindowDockMode,
    title: String,
    width: f64,
    height: f64,
    always_on_top: bool,
) -> Vec<DesktopEffect> {
    if matches!(dock_mode, WindowDockMode::NativeDetached) {
        let win_id = WindowId::new(id);
        let descriptor = WindowDescriptor::new(win_id.clone(), title.clone())
            .size(width.max(640.0), height.max(380.0))
            .min_size(420.0, 260.0)
            .always_on_top(always_on_top)
            .style(WindowStyle::Overlay {
                traffic_light_offset: Some((18.0, 20.0)),
            });
        state.windows.insert(
            win_id.clone(),
            OpenWindowRecord {
                id: win_id,
                title,
                always_on_top,
                focused: true,
            },
        );
        vec![DesktopEffect::OpenWindow(descriptor)]
    } else {
        state.terminal_drawer_open = true;
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::DesktopEvent;
    use crate::reducer::reduce;

    #[test]
    fn lifecycle_hide_freeze_restore_duplicate_and_detach() {
        let mut st = DesktopState::default();
        let _ = reduce(
            &mut st,
            DesktopEvent::WindowManager(WindowManagerEvent::Spawn {
                title: "Build Shell".to_owned(),
                kind: ManagedWindowKind::AuroraTerminal,
                dock_mode: WindowDockMode::Docked,
                width: 800.0,
                height: 400.0,
            }),
        );
        let id = st.window_manager.active_id.clone().expect("active id");
        assert!(st.terminal_drawer_open);

        let fx = reduce(
            &mut st,
            DesktopEvent::WindowManager(WindowManagerEvent::Close {
                id: id.clone(),
                mode: WindowCloseMode::FreezeToDisk,
                snapshot: Some(json!({ "cwd": "/tmp" })),
            }),
        );
        assert_eq!(
            st.window_manager.entries[&id].state,
            WindowLifecycleState::Frozen
        );
        assert!(fx.iter().any(|e| matches!(
            e,
            DesktopEffect::QueryBackend {
                operation: Operation::PreferencesSet,
                ..
            }
        )));

        let fx_detach = reduce(
            &mut st,
            DesktopEvent::WindowManager(WindowManagerEvent::SetDockMode {
                id: id.clone(),
                mode: WindowDockMode::NativeDetached,
            }),
        );
        assert!(
            fx_detach
                .iter()
                .any(|e| matches!(e, DesktopEffect::OpenWindow(_)))
        );

        let _ = reduce(
            &mut st,
            DesktopEvent::WindowManager(WindowManagerEvent::Duplicate(id)),
        );
        assert_eq!(st.window_manager.entries.len(), 2);
    }
}
