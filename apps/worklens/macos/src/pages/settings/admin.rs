//! Administrative Settings sections: Profiles, Transports, Permissions & Audit, Plugins & Engines.

use objc2_foundation::{NSPoint, NSRect, NSSize};
use serde_json::Value;
use worklens_desktop_core::{DesktopEvent, SettingsSection};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle};

use super::sections::{SectionCtx, format_json_pretty};

pub(super) fn render_profiles(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Network & Transport Profiles");
    if ctx.state.config_profiles.is_empty() {
        return ctx.mono_row(y, ctx.width, "No profiles loaded yet.");
    }
    for prof in &ctx.state.config_profiles {
        let id = prof.get("id").and_then(Value::as_str).unwrap_or("default");
        let name = prof.get("name").and_then(Value::as_str).unwrap_or(id);
        let active = prof
            .get("isActive")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        y = ctx.mono_row(
            y,
            ctx.width - 130.0,
            &format!(
                "{name} ({id})  —  {}",
                if active { "ACTIVE" } else { "inactive" }
            ),
        );
        if !active {
            let s = ctx.sender.clone();
            let pid = id.to_owned();
            let btn = ActionButton::new(
                ctx.mtm,
                NSRect::new(NSPoint::new(0.0, y - 4.0), NSSize::new(110.0, 26.0)),
                "Activate",
                ButtonStyle::Primary,
                ctx.theme,
                move || s.dispatch(DesktopEvent::ActivateConfigProfile(pid.clone())),
            );
            ctx.doc.addSubview(btn.view());
            ctx.buttons.push(btn);
            y += 32.0;
        }
    }
    y
}

pub(super) fn render_transports(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Runtime Transports (sock / pipe / api / mcp)");
    let text = ctx.state.transports_status.as_ref().map_or_else(
        || "Loading transports_status…".to_owned(),
        format_json_pretty,
    );
    y = ctx.mono_row(y, ctx.width, &text);
    let s = ctx.sender.clone();
    let btn = ActionButton::new(
        ctx.mtm,
        NSRect::new(NSPoint::new(0.0, y), NSSize::new(160.0, 28.0)),
        "Refresh Transports",
        ButtonStyle::Secondary,
        ctx.theme,
        move || {
            s.dispatch(DesktopEvent::RefreshSettingsData(
                SettingsSection::TransportsAndEndpoints,
            ));
        },
    );
    ctx.doc.addSubview(btn.view());
    ctx.buttons.push(btn);
    y + 40.0
}

pub(super) fn render_permissions(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Zero-Trust Plugin Grants & Audit Trail");
    if ctx.state.permission_grants.is_empty() {
        y = ctx.mono_row(y, ctx.width, "No explicit plugin grants recorded.");
    }
    for grant in ctx.state.permission_grants.iter().take(12) {
        let plugin_id = grant
            .get("pluginId")
            .and_then(Value::as_str)
            .unwrap_or("plugin");
        let perm_id = grant
            .get("permissionId")
            .and_then(Value::as_str)
            .unwrap_or("perm");
        let status = grant.get("status").and_then(Value::as_str).unwrap_or("-");
        y = ctx.mono_row(
            y,
            ctx.width,
            &format!("{plugin_id} :: {perm_id}  [{status}]"),
        );
        if status != "revoked" {
            let s = ctx.sender.clone();
            let p_id = plugin_id.to_owned();
            let g_id = perm_id.to_owned();
            let btn = ActionButton::new(
                ctx.mtm,
                NSRect::new(NSPoint::new(0.0, y), NSSize::new(100.0, 26.0)),
                "Revoke",
                ButtonStyle::Destructive,
                ctx.theme,
                move || {
                    s.dispatch(DesktopEvent::RevokePermissionGrant {
                        plugin_id: p_id.clone(),
                        permission_id: g_id.clone(),
                    });
                },
            );
            ctx.doc.addSubview(btn.view());
            ctx.buttons.push(btn);
            y += 32.0;
        }
    }
    y = ctx.heading(y + 8.0, "Recent Audit Entries");
    let audit_summary = if ctx.state.permission_audit.is_empty() {
        "No audit events yet.".to_owned()
    } else {
        ctx.state
            .permission_audit
            .iter()
            .take(10)
            .map(|item| {
                format!(
                    "{}  {}  {}  ({})",
                    item.get("timestamp").and_then(Value::as_str).unwrap_or("-"),
                    item.get("pluginId").and_then(Value::as_str).unwrap_or("-"),
                    item.get("action").and_then(Value::as_str).unwrap_or("-"),
                    item.get("decision").and_then(Value::as_str).unwrap_or("-")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    ctx.mono_row(y, ctx.width, &audit_summary)
}

pub(super) fn render_plugins_engines(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Installed Plugins & Execution Engines");
    if ctx.state.plugins.is_empty() {
        y = ctx.mono_row(y, ctx.width, "No plugins installed.");
    }
    for plugin in &ctx.state.plugins {
        let id = plugin.get("id").and_then(Value::as_str).unwrap_or("plugin");
        let name = plugin.get("name").and_then(Value::as_str).unwrap_or(id);
        let enabled = plugin
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        y = ctx.mono_row(
            y,
            ctx.width,
            &format!(
                "{name} ({id})  —  {}",
                if enabled { "enabled" } else { "disabled" }
            ),
        );
        let s = ctx.sender.clone();
        let pid = id.to_owned();
        let btn = ActionButton::new(
            ctx.mtm,
            NSRect::new(NSPoint::new(0.0, y), NSSize::new(110.0, 26.0)),
            if enabled { "Disable" } else { "Enable" },
            ButtonStyle::Secondary,
            ctx.theme,
            move || {
                s.dispatch(DesktopEvent::TogglePlugin {
                    id: pid.clone(),
                    enable: !enabled,
                })
            },
        );
        ctx.doc.addSubview(btn.view());
        ctx.buttons.push(btn);
        y += 32.0;
    }
    let engine_lines = ctx
        .state
        .engines
        .iter()
        .map(|e| {
            format!(
                "• {} ({})",
                e.get("name").and_then(Value::as_str).unwrap_or("-"),
                e.get("id").and_then(Value::as_str).unwrap_or("-")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    y = ctx.heading(y + 6.0, "Registered Engines");
    ctx.mono_row(
        y,
        ctx.width,
        if engine_lines.is_empty() {
            "No engines reported."
        } else {
            &engine_lines
        },
    )
}
