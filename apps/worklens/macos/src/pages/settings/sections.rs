//! Shared rendering context & section dispatch for Worklens Settings panels.

use ferro_macos_runtime::MacosEventSender;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use serde_json::Value;
use worklens_desktop_core::theme::ThemeMode;
use worklens_desktop_core::{DesktopEvent, DesktopState, SettingsSection};
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::theme::UiTheme;

use super::admin::{
    render_permissions, render_plugins_engines, render_profiles, render_transports,
};

pub(super) struct SectionCtx<'a> {
    pub mtm: MainThreadMarker,
    pub doc: &'a FlippedView,
    pub buttons: &'a mut Vec<ActionButton>,
    pub state: &'a DesktopState,
    pub theme: &'a UiTheme,
    pub sender: &'a MacosEventSender<DesktopEvent>,
    pub width: f64,
}

impl SectionCtx<'_> {
    pub fn heading(&self, y: f64, text: &str) -> f64 {
        let label = make_label(
            self.mtm,
            text,
            &UiTheme::heading_font(13.5),
            &self.theme.text_primary,
        );
        label.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(560.0, 20.0)));
        self.doc.addSubview(&label);
        y + 26.0
    }

    pub fn mono_row(&self, y: f64, width: f64, text: &str) -> f64 {
        let lines = text.lines().count().max(1) as f64;
        let h = (lines * 17.0 + 8.0).clamp(24.0, 320.0);
        let label = make_mono_label(self.mtm, text, 11.5, &self.theme.text_secondary);
        label.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(width, h)));
        self.doc.addSubview(&label);
        y + h + 8.0
    }
}

pub(super) fn render_section_content(
    mtm: MainThreadMarker,
    doc: &FlippedView,
    buttons: &mut Vec<ActionButton>,
    state: &DesktopState,
    theme: &UiTheme,
    sender: &MacosEventSender<DesktopEvent>,
) -> f64 {
    let width = doc.frame().size.width.max(380.0);
    let mut ctx = SectionCtx {
        mtm,
        doc,
        buttons,
        state,
        theme,
        sender,
        width,
    };
    let y = 8.0;

    match state.settings_section {
        SettingsSection::General => render_general(&mut ctx, y),
        SettingsSection::Appearance => render_appearance(&mut ctx, y),
        SettingsSection::ProfilesAndSecurity => render_profiles(&mut ctx, y),
        SettingsSection::TransportsAndEndpoints => render_transports(&mut ctx, y),
        SettingsSection::PermissionsAndAudit => render_permissions(&mut ctx, y),
        SettingsSection::PluginsAndEngines => render_plugins_engines(&mut ctx, y),
        SettingsSection::Projects => render_projects(&mut ctx, y),
        SettingsSection::Git => {
            let h = ctx.heading(y, "Git Safety & Observation Rules");
            ctx.mono_row(
                h,
                ctx.width,
                "• No automatic `git fetch` or background repository mutations during observation.\n• Commit signing, SSH verification, rebase & worktree tools live in the Git studio.",
            )
        }
        SettingsSection::KeyboardShortcuts => {
            let h = ctx.heading(y, "macOS Native Shortcuts");
            ctx.mono_row(
                h,
                ctx.width,
                "⌘O        Project Switcher\n⇧⌘O       Open Repository Folder Panel\n⌘K        Search Workspace\n⌘B        Toggle Sidebar\n⌘R        Refresh Workspace\n⌘1 .. ⌘7  Switch Workspace Views\n⌘`        Open Detached Terminal\n⌘,        Open Settings",
            )
        }
        SettingsSection::About => render_about(&mut ctx, y),
    }
    .max(480.0)
}

fn render_general(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Workspace & Host Defaults");
    y = ctx.mono_row(
        y,
        ctx.width,
        &format!(
            "IPC Socket: worklens-runtime (Protocol v{})\nActive Workspace: {}\nWindow Count: {}",
            worklens_client_sdk::PROTOCOL_VERSION,
            ctx.state.repository.as_deref().unwrap_or("None"),
            ctx.state.windows.len()
        ),
    );
    let s = ctx.sender.clone();
    let btn = ActionButton::new(
        ctx.mtm,
        NSRect::new(NSPoint::new(0.0, y), NSSize::new(190.0, 30.0)),
        "Save General Sync Check",
        ButtonStyle::Secondary,
        ctx.theme,
        move || {
            s.dispatch(DesktopEvent::UpdatePreference {
                key: "general".to_owned(),
                value: serde_json::json!({ "nativeHost": "ferro" }),
            });
        },
    );
    ctx.doc.addSubview(btn.view());
    ctx.buttons.push(btn);
    y + 42.0
}

fn render_appearance(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Theme Mode (Persisted in LiliaDB)");
    let mut x = 0.0;
    for (label, mode) in [
        ("System", ThemeMode::System),
        ("Light", ThemeMode::Light),
        ("Dark", ThemeMode::Dark),
    ] {
        let s = ctx.sender.clone();
        let style = if ctx.state.theme_mode == mode {
            ButtonStyle::Primary
        } else {
            ButtonStyle::Secondary
        };
        let btn = ActionButton::new(
            ctx.mtm,
            NSRect::new(NSPoint::new(x, y), NSSize::new(110.0, 30.0)),
            label,
            style,
            ctx.theme,
            move || s.dispatch(DesktopEvent::SetThemeMode(mode)),
        );
        ctx.doc.addSubview(btn.view());
        ctx.buttons.push(btn);
        x += 122.0;
    }
    y += 46.0;
    let rm_sender = ctx.sender.clone();
    let next_rm = !ctx.state.reduce_motion;
    let rm_btn = ActionButton::new(
        ctx.mtm,
        NSRect::new(NSPoint::new(0.0, y), NSSize::new(240.0, 30.0)),
        if ctx.state.reduce_motion {
            "Reduce Motion: ON (Click to disable)"
        } else {
            "Reduce Motion: OFF (Click to enable)"
        },
        ButtonStyle::Secondary,
        ctx.theme,
        move || rm_sender.dispatch(DesktopEvent::SetReduceMotion(next_rm)),
    );
    ctx.doc.addSubview(rm_btn.view());
    ctx.buttons.push(rm_btn);
    y + 44.0
}

fn render_projects(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Registered Repositories & Trust Policy");
    if ctx.state.recent_workspaces.is_empty() {
        return ctx.mono_row(y, ctx.width, "No registered repositories.");
    }
    for repo in &ctx.state.recent_workspaces {
        y = ctx.mono_row(
            y,
            ctx.width,
            &format!(
                "{}  [{}]  {}",
                repo.name,
                if repo.trusted { "TRUSTED" } else { "READ-ONLY" },
                repo.path
            ),
        );
        let s = ctx.sender.clone();
        let p = repo.path.clone();
        let target_trust = !repo.trusted;
        let btn = ActionButton::new(
            ctx.mtm,
            NSRect::new(NSPoint::new(0.0, y), NSSize::new(136.0, 26.0)),
            if repo.trusted {
                "Revoke Trust"
            } else {
                "Trust Repo"
            },
            if repo.trusted {
                ButtonStyle::Destructive
            } else {
                ButtonStyle::Primary
            },
            ctx.theme,
            move || {
                s.dispatch(DesktopEvent::SetRepoTrust {
                    path: p.clone(),
                    trusted: target_trust,
                })
            },
        );
        ctx.doc.addSubview(btn.view());
        ctx.buttons.push(btn);
        y += 34.0;
    }
    y
}

fn render_about(ctx: &mut SectionCtx<'_>, mut y: f64) -> f64 {
    y = ctx.heading(y, "Worklens Native (Ferro) & System Doctor");
    let doc_str = ctx.state.doctor_payload.as_ref().map_or_else(
        || "Click Run Doctor to inspect system toolchain.".to_owned(),
        format_json_pretty,
    );
    y = ctx.mono_row(y, ctx.width, &doc_str);
    let s = ctx.sender.clone();
    let btn = ActionButton::new(
        ctx.mtm,
        NSRect::new(NSPoint::new(0.0, y), NSSize::new(132.0, 28.0)),
        "Run Doctor",
        ButtonStyle::Primary,
        ctx.theme,
        move || s.dispatch(DesktopEvent::RunDoctor),
    );
    ctx.doc.addSubview(btn.view());
    ctx.buttons.push(btn);
    y + 40.0
}

pub(super) fn format_json_pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}
