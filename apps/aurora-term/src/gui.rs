//! Standalone Ferro macOS Metal 120Hz GUI host for `AuroraTerm.app` connected to `worklens-runtime`.

use std::sync::Arc;

use ferro_macos_runtime::{MacosCapabilities, MacosEventSender, MacosHost, run};
use ferro_sdk::{
    AppEventProxy, Application, ApplicationDescriptor, Lifecycle, MenuItem, MenuSection,
    MenuShortcut, StandardEditAction, WindowDescriptor, WindowId, WindowStyle,
};
use objc2_app_kit::{NSAppearanceNameDarkAqua, NSApplication, NSAutoresizingMaskOptions, NSWindow};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use serde_json::{Value, json};
use worklens_client_sdk::{Operation, WorklensClient};
use worklens_desktop_core::theme::ThemePalette;
use worklens_ui_kit::aurora_metal::AuroraTerminalWidget;
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label};
use worklens_ui_kit::inputs::DropdownButton;
use worklens_ui_kit::theme::UiTheme;

#[derive(Clone, Debug)]
pub struct AuroraGuiState {
    pub system_is_dark: bool,
    pub cwd: Option<String>,
    pub branch: Option<String>,
    pub repos: Vec<(String, String)>,
    pub selected_repo_idx: usize,
    pub commands_count: usize,
}

impl Default for AuroraGuiState {
    fn default() -> Self {
        Self {
            system_is_dark: true,
            cwd: None,
            branch: None,
            repos: Vec::new(),
            selected_repo_idx: 0,
            commands_count: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub enum AuroraGuiEvent {
    Lifecycle(Lifecycle),
    SystemDark(bool),
    RefreshContext,
    RecentLoaded(Vec<(String, String)>),
    StatusLoaded(Option<String>),
    CommandsLoaded(usize),
    SelectRepo(usize),
    TerminalWakeup,
}

#[derive(Clone, Debug)]
pub enum AuroraGuiEffect {
    LoadRecent,
    LoadRepoStatus(String),
}

pub struct AuroraStandaloneApp;

impl Application for AuroraStandaloneApp {
    type State = AuroraGuiState;
    type Event = AuroraGuiEvent;
    type Effect = AuroraGuiEffect;

    fn descriptor() -> ApplicationDescriptor {
        ApplicationDescriptor::new("AuroraTerm", "dev.worklens.auroraterm")
    }

    fn initial_state() -> Self::State {
        AuroraGuiState::default()
    }

    fn reduce(state: &mut Self::State, event: Self::Event) -> Vec<Self::Effect> {
        match event {
            AuroraGuiEvent::Lifecycle(Lifecycle::Launched) | AuroraGuiEvent::RefreshContext => {
                vec![AuroraGuiEffect::LoadRecent]
            }
            AuroraGuiEvent::SystemDark(dark) => {
                state.system_is_dark = dark;
                vec![]
            }
            AuroraGuiEvent::RecentLoaded(repos) => {
                state.repos = repos;
                if let Some((_, first)) = state.repos.first() {
                    if state.cwd.is_none() {
                        state.cwd = Some(first.clone());
                    }
                    return vec![AuroraGuiEffect::LoadRepoStatus(first.clone())];
                }
                vec![]
            }
            AuroraGuiEvent::SelectRepo(idx) => {
                if let Some((_, path)) = state.repos.get(idx).cloned() {
                    state.selected_repo_idx = idx;
                    state.cwd = Some(path.clone());
                    return vec![AuroraGuiEffect::LoadRepoStatus(path)];
                }
                vec![]
            }
            AuroraGuiEvent::StatusLoaded(branch) => {
                state.branch = branch;
                vec![]
            }
            AuroraGuiEvent::CommandsLoaded(cnt) => {
                state.commands_count = cnt;
                vec![]
            }
            AuroraGuiEvent::TerminalWakeup | AuroraGuiEvent::Lifecycle(_) => vec![],
        }
    }
}

struct AuroraStandaloneHost {
    client: Option<WorklensClient>,
    proxy: Option<AppEventProxy<AuroraGuiEvent>>,
    mtm: Option<MainThreadMarker>,
    shell_override: Option<String>,
    initial_cwd: Option<String>,
    widget: Option<AuroraTerminalWidget>,
    repo_dropdown: Option<DropdownButton>,
    repo_key: String,
    _refresh_btn: Option<ActionButton>,
    _root: Option<objc2::rc::Retained<FlippedView>>,
}

impl AuroraStandaloneHost {
    fn detect_dark(mtm: MainThreadMarker) -> bool {
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: `NSAppearanceNameDarkAqua` is an AppKit constant.
        let name = app.effectiveAppearance().name().to_string();
        let dark_const = unsafe { NSAppearanceNameDarkAqua }.to_string();
        name.contains(&dark_const) || name.contains("Dark")
    }
}

impl MacosHost<AuroraStandaloneApp> for AuroraStandaloneHost {
    fn main_window_descriptor(&self) -> WindowDescriptor {
        WindowDescriptor::new(WindowId::main(), "AuroraTerm")
            .size(1180.0, 740.0)
            .min_size(640.0, 380.0)
            .style(WindowStyle::Overlay {
                traffic_light_offset: Some((20.0, 22.0)),
            })
    }

    fn build(
        &mut self,
        window: &NSWindow,
        mtm: MainThreadMarker,
        sender: MacosEventSender<AuroraGuiEvent>,
    ) {
        let _ = (window, mtm, sender);
    }

    fn build_window(
        &mut self,
        id: &WindowId,
        window: &NSWindow,
        mtm: MainThreadMarker,
        sender: MacosEventSender<AuroraGuiEvent>,
        proxy: AppEventProxy<AuroraGuiEvent>,
    ) {
        if !id.is_main() {
            return;
        }
        self.mtm = Some(mtm);
        self.proxy = Some(proxy.clone());
        let dark = Self::detect_dark(mtm);
        sender.dispatch(AuroraGuiEvent::SystemDark(dark));

        let theme = UiTheme::from_palette(ThemePalette::for_appearance(dark));
        let bounds = window.contentView().map_or_else(
            || NSRect::new(NSPoint::ZERO, NSSize::new(1180.0, 740.0)),
            |v| v.bounds(),
        );
        let root = FlippedView::new(mtm, bounds);
        root.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        root.setWantsLayer(true);
        if let Some(layer) = root.layer() {
            layer.setBackgroundColor(Some(&theme.canvas_bg.CGColor()));
        }

        let title = make_label(
            mtm,
            "AuroraTerm · Worklens",
            &UiTheme::heading_font(12.5),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(84.0, 11.0),
            NSSize::new(170.0, 18.0),
        ));
        root.addSubview(&title);

        let ds = sender.clone();
        let dropdown = DropdownButton::new(
            mtm,
            NSRect::new(NSPoint::new(260.0, 7.0), NSSize::new(260.0, 26.0)),
            &["Connecting worklens-runtime…".to_owned()],
            0,
            move |idx| ds.dispatch(AuroraGuiEvent::SelectRepo(idx)),
        );
        root.addSubview(dropdown.view());

        let rs = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(530.0, 7.0), NSSize::new(110.0, 26.0)),
            "Sync Worklens",
            ButtonStyle::Secondary,
            &theme,
            move || rs.dispatch(AuroraGuiEvent::RefreshContext),
        );
        root.addSubview(refresh_btn.view());

        let _ = &self.shell_override;
        let wakeup: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            let _ = proxy.send(AuroraGuiEvent::TerminalWakeup);
        });
        let widget = AuroraTerminalWidget::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 40.0),
                NSSize::new(bounds.size.width - 16.0, bounds.size.height - 48.0),
            ),
            &theme,
            self.initial_cwd.clone(),
            None,
            wakeup,
        );
        root.addSubview(widget.view());
        window.setContentView(Some(&root));
        widget.focus();

        self.widget = Some(widget);
        self.repo_dropdown = Some(dropdown);
        self._refresh_btn = Some(refresh_btn);
        self._root = Some(root);
    }

    fn render(&mut self, state: &AuroraGuiState) {
        let theme = UiTheme::from_palette(ThemePalette::for_appearance(state.system_is_dark));
        if let Some(root) = &self._root
            && let Some(layer) = root.layer()
        {
            layer.setBackgroundColor(Some(&theme.canvas_bg.CGColor()));
        }
        let key = format!(
            "{:?};sel={};cmd={}",
            state.repos, state.selected_repo_idx, state.commands_count
        );
        if key != self.repo_key
            && let Some(dd) = &self.repo_dropdown
        {
            self.repo_key = key;
            let labels: Vec<String> = if state.repos.is_empty() {
                vec!["Standalone Session".to_owned()]
            } else {
                state.repos.iter().map(|(name, _)| name.clone()).collect()
            };
            dd.set_items(&labels, state.selected_repo_idx);
        }
        if let Some(w) = &mut self.widget {
            w.redraw_and_render(&theme, state.branch.as_deref(), state.cwd.as_deref());
        }
    }

    fn menu_sections(&self, _state: &AuroraGuiState) -> Vec<MenuSection<AuroraGuiEvent>> {
        vec![
            MenuSection::new(
                "Shell",
                vec![
                    MenuItem::command(
                        "shell.refresh",
                        "Sync Worklens Context",
                        AuroraGuiEvent::RefreshContext,
                    )
                    .shortcut(MenuShortcut::cmd('r')),
                ],
            ),
            MenuSection::new(
                "Edit",
                vec![
                    MenuItem::standard_edit(
                        "Copy",
                        StandardEditAction::Copy,
                        Some(MenuShortcut::cmd('c')),
                    ),
                    MenuItem::standard_edit(
                        "Paste",
                        StandardEditAction::Paste,
                        Some(MenuShortcut::cmd('v')),
                    ),
                ],
            ),
        ]
    }

    fn lifecycle_event(&mut self, lifecycle: Lifecycle) -> Option<AuroraGuiEvent> {
        if matches!(lifecycle, Lifecycle::AppearanceChanged)
            && let Some(mtm) = self.mtm
        {
            return Some(AuroraGuiEvent::SystemDark(Self::detect_dark(mtm)));
        }
        Some(AuroraGuiEvent::Lifecycle(lifecycle))
    }

    fn handle_effect(&mut self, effect: AuroraGuiEffect, _cap: MacosCapabilities<AuroraGuiEvent>) {
        let (Some(client), Some(proxy)) = (self.client.clone(), self.proxy.clone()) else {
            return;
        };
        match effect {
            AuroraGuiEffect::LoadRecent => {
                client.clone().spawn(async move {
                    if let Ok(val) = client.request(Operation::Recent, None, json!({})).await {
                        let repos = val
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|item| {
                                let path = item.get("path").and_then(Value::as_str)?.to_owned();
                                let name = item
                                    .get("name")
                                    .and_then(Value::as_str)
                                    .unwrap_or(&path)
                                    .to_owned();
                                Some((name, path))
                            })
                            .collect();
                        let _ = proxy.send(AuroraGuiEvent::RecentLoaded(repos));
                    }
                });
            }
            AuroraGuiEffect::LoadRepoStatus(repo) => {
                let c2 = client.clone();
                let p2 = proxy.clone();
                let r2 = repo.clone();
                client.spawn(async move {
                    if let Ok(val) = c2.request(Operation::Status, Some(&r2), json!({})).await {
                        let branch = val
                            .get("branch")
                            .and_then(Value::as_str)
                            .map(ToOwned::to_owned);
                        let _ = p2.send(AuroraGuiEvent::StatusLoaded(branch));
                    }
                    if let Ok(cmds) = c2
                        .request(Operation::DiscoveredCommandsList, Some(&r2), json!({}))
                        .await
                    {
                        let cnt = cmds.as_array().map_or(0, Vec::len);
                        let _ = p2.send(AuroraGuiEvent::CommandsLoaded(cnt));
                    }
                });
            }
        }
    }
}

pub fn launch(shell: Option<String>, cwd: Option<String>) {
    let client = match WorklensClient::new() {
        Ok(c) => {
            if let Err(err) = c.ensure_service() {
                eprintln!("aurora-term worklens backend offline: {err}");
            }
            Some(c)
        }
        Err(_) => None,
    };
    run::<AuroraStandaloneApp, _>(AuroraStandaloneHost {
        client,
        proxy: None,
        mtm: None,
        shell_override: shell,
        initial_cwd: cwd,
        widget: None,
        repo_dropdown: None,
        repo_key: String::new(),
        _refresh_btn: None,
        _root: None,
    });
}
