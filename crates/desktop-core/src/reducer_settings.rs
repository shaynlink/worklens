//! Settings-specific state transitions and backend payload decoding.

use serde_json::{Value, json};
use worklens_core::Operation;

use crate::effects::DesktopEffect;
use crate::events::DesktopEvent;
use crate::state::{DesktopState, SettingsSection};
use crate::theme::ThemeMode;

pub(crate) fn queue_op(
    state: &mut DesktopState,
    operation: Operation,
    repository: Option<String>,
    params: Value,
) -> DesktopEffect {
    let request_id = state.allocate_request_id();
    state.in_flight_ops.insert(format!("{operation:?}"));
    DesktopEffect::QueryBackend {
        request_id,
        operation,
        repository,
        params,
    }
}

pub(crate) fn refresh_section_effects(
    state: &mut DesktopState,
    section: SettingsSection,
) -> Vec<DesktopEffect> {
    match section {
        SettingsSection::General | SettingsSection::Appearance => {
            vec![queue_op(
                state,
                Operation::PreferencesGet,
                None,
                json!({ "key": "appearance" }),
            )]
        }
        SettingsSection::ProfilesAndSecurity => vec![queue_op(
            state,
            Operation::ConfigProfileList,
            None,
            json!({}),
        )],
        SettingsSection::TransportsAndEndpoints => {
            vec![queue_op(
                state,
                Operation::TransportsStatus,
                None,
                json!({}),
            )]
        }
        SettingsSection::PermissionsAndAudit => vec![
            queue_op(state, Operation::PermissionGrantsList, None, json!({})),
            queue_op(
                state,
                Operation::PermissionAuditList,
                None,
                json!({ "limit": 25 }),
            ),
        ],
        SettingsSection::PluginsAndEngines => vec![
            queue_op(state, Operation::PluginList, None, json!({})),
            queue_op(state, Operation::EnginesList, None, json!({})),
        ],
        SettingsSection::Projects => vec![queue_op(state, Operation::Recent, None, json!({}))],
        SettingsSection::Git => {
            let Some(repo) = state.repository.clone() else {
                return vec![];
            };
            vec![queue_op(state, Operation::Status, Some(repo), json!({}))]
        }
        SettingsSection::About => vec![queue_op(
            state,
            Operation::Doctor,
            state.repository.clone(),
            json!({}),
        )],
        SettingsSection::KeyboardShortcuts => vec![],
    }
}

pub(crate) fn reduce_settings_event(
    state: &mut DesktopState,
    event: DesktopEvent,
) -> Option<Vec<DesktopEffect>> {
    match event {
        DesktopEvent::SelectSettingsSection(section) => {
            state.settings_section = section;
            Some(refresh_section_effects(state, section))
        }
        DesktopEvent::RefreshSettingsData(section) => Some(refresh_section_effects(state, section)),
        DesktopEvent::SetThemeMode(mode) => {
            state.theme_mode = mode;
            Some(vec![
                DesktopEffect::SetAppearance(mode),
                queue_op(
                    state,
                    Operation::PreferencesSet,
                    None,
                    json!({
                        "key": "appearance",
                        "value": {
                            "theme": mode.as_str(),
                            "reduceMotion": state.reduce_motion,
                        }
                    }),
                ),
            ])
        }
        DesktopEvent::SetReduceMotion(enabled) => {
            state.reduce_motion = enabled;
            Some(vec![queue_op(
                state,
                Operation::PreferencesSet,
                None,
                json!({
                    "key": "appearance",
                    "value": {
                        "theme": state.theme_mode.as_str(),
                        "reduceMotion": enabled,
                    }
                }),
            )])
        }
        DesktopEvent::UpdatePreference { key, value } => {
            state.preferences.insert(key.clone(), value.clone());
            Some(vec![queue_op(
                state,
                Operation::PreferencesSet,
                None,
                json!({ "key": key, "value": value }),
            )])
        }
        DesktopEvent::ActivateConfigProfile(id) => Some(vec![
            queue_op(
                state,
                Operation::ConfigProfileActivate,
                None,
                json!({ "id": id }),
            ),
            queue_op(state, Operation::ConfigProfileList, None, json!({})),
            queue_op(state, Operation::TransportsStatus, None, json!({})),
        ]),
        DesktopEvent::ControlTransport { transport, action } => Some(vec![queue_op(
            state,
            Operation::TransportControl,
            None,
            json!({ "transport": transport, "action": action }),
        )]),
        DesktopEvent::TogglePlugin { id, enable } => {
            let op = if enable {
                Operation::PluginEnable
            } else {
                Operation::PluginDisable
            };
            Some(vec![
                queue_op(state, op, None, json!({ "id": id })),
                queue_op(state, Operation::PluginList, None, json!({})),
                queue_op(state, Operation::EnginesList, None, json!({})),
            ])
        }
        DesktopEvent::RevokePermissionGrant {
            plugin_id,
            permission_id,
        } => {
            let grant = state
                .permission_grants
                .iter()
                .find(|entry| {
                    entry.get("pluginId").and_then(Value::as_str) == Some(&plugin_id)
                        && entry.get("permissionId").and_then(Value::as_str) == Some(&permission_id)
                })
                .cloned();
            let Some(mut payload) = grant else {
                return Some(vec![]);
            };
            if let Some(obj) = payload.as_object_mut() {
                obj.insert("status".to_owned(), Value::String("revoked".to_owned()));
            }
            Some(vec![
                queue_op(state, Operation::PermissionGrantSet, None, payload),
                queue_op(state, Operation::PermissionGrantsList, None, json!({})),
            ])
        }
        DesktopEvent::SetRepoTrust { path, trusted } => Some(vec![
            queue_op(
                state,
                Operation::Trust,
                Some(path),
                json!({ "trusted": trusted }),
            ),
            queue_op(state, Operation::Recent, None, json!({})),
        ]),
        _ => None,
    }
}

pub(crate) fn apply_settings_backend(
    state: &mut DesktopState,
    operation: &Operation,
    data: &Value,
) -> Option<Vec<DesktopEffect>> {
    match operation {
        Operation::PreferencesGet => {
            if data.is_array() {
                crate::window_manager::apply_frozen_windows_pref(state, data);
                return Some(vec![]);
            }
            if let Some(obj) = data.as_object() {
                for (k, v) in obj {
                    state.preferences.insert(k.clone(), v.clone());
                }
                if let Some(rm) = obj.get("reduceMotion").and_then(Value::as_bool) {
                    state.reduce_motion = rm;
                }
                if let Some(theme_val) = obj.get("theme").and_then(Value::as_str) {
                    let mode = ThemeMode::from_preference(theme_val);
                    state.theme_mode = mode;
                    return Some(vec![DesktopEffect::SetAppearance(mode)]);
                }
            } else if let Some(theme_val) = data.as_str() {
                let mode = ThemeMode::from_preference(theme_val);
                state.theme_mode = mode;
                return Some(vec![DesktopEffect::SetAppearance(mode)]);
            }
            Some(vec![])
        }
        Operation::ConfigProfileList => {
            state.config_profiles = data.as_array().cloned().unwrap_or_default();
            Some(vec![])
        }
        Operation::TransportsStatus | Operation::TransportControl => {
            state.transports_status = Some(data.clone());
            Some(vec![])
        }
        Operation::PermissionGrantsList => {
            state.permission_grants = data.as_array().cloned().unwrap_or_default();
            Some(vec![])
        }
        Operation::PermissionAuditList => {
            state.permission_audit = data.as_array().cloned().unwrap_or_default();
            Some(vec![])
        }
        Operation::PluginList => {
            state.plugins = data.as_array().cloned().unwrap_or_default();
            Some(vec![])
        }
        Operation::EnginesList => {
            state.engines = data.as_array().cloned().unwrap_or_default();
            Some(vec![])
        }
        Operation::Doctor => {
            state.doctor_payload = Some(data.clone());
            Some(vec![])
        }
        _ => None,
    }
}
