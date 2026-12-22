//! GitHub Governance & Device Flow OAuth view: boundaries, checks, impact comments, workflow dispatch.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSTextField;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use serde_json::Value;
use worklens_desktop_core::{DesktopEvent, DesktopState, GitEvent};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;

pub(crate) struct GitHubGovernanceTabView {
    card: CardView,
    title: Retained<NSTextField>,
    client_id_input: TextInput,
    _auth_start_btn: ActionButton,
    _logout_btn: ActionButton,
    _boundaries_btn: ActionButton,
    _checks_btn: ActionButton,
    scroll: ScrollContainer,
    action_buttons: Vec<ActionButton>,
    sender: MacosEventSender<DesktopEvent>,
    mtm: MainThreadMarker,
    last_key: String,
}

impl GitHubGovernanceTabView {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        frame: NSRect,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let card = CardView::new(mtm, frame, theme);
        let title = make_label(
            mtm,
            "GitHub Auth & Repository Governance",
            &UiTheme::heading_font(15.0),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(16.0, 12.0),
            NSSize::new(360.0, 22.0),
        ));
        card.view().addSubview(&title);

        let a_s = sender.clone();
        let client_id_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(16.0, 42.0), NSSize::new(220.0, 26.0)),
            "GitHub OAuth App Client ID",
            move |cid| {
                if !cid.trim().is_empty() {
                    a_s.dispatch(DesktopEvent::Git(GitEvent::GithubAuthStart(cid)));
                }
            },
        );
        card.view().addSubview(client_id_input.view());

        let st_s = sender.clone();
        let cid_ref = client_id_input.text_field().clone();
        let auth_start_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(244.0, 41.0), NSSize::new(148.0, 28.0)),
            "Start Device OAuth",
            ButtonStyle::Primary,
            theme,
            move || {
                let cid = cid_ref.stringValue().to_string();
                if !cid.trim().is_empty() {
                    st_s.dispatch(DesktopEvent::Git(GitEvent::GithubAuthStart(cid)));
                }
            },
        );
        card.view().addSubview(auth_start_btn.view());

        let lo_s = sender.clone();
        let logout_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(400.0, 41.0), NSSize::new(96.0, 28.0)),
            "Logout",
            ButtonStyle::Ghost,
            theme,
            move || lo_s.dispatch(DesktopEvent::Git(GitEvent::GithubLogout)),
        );
        card.view().addSubview(logout_btn.view());

        let vb_s = sender.clone();
        let boundaries_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(504.0, 41.0), NSSize::new(146.0, 28.0)),
            "Validate Boundaries",
            ButtonStyle::Secondary,
            theme,
            move || vb_s.dispatch(DesktopEvent::Git(GitEvent::ValidateBoundaries)),
        );
        card.view().addSubview(boundaries_btn.view());

        let pc_s = sender.clone();
        let checks_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(658.0, 41.0), NSSize::new(124.0, 28.0)),
            "Publish Check",
            ButtonStyle::Secondary,
            theme,
            move || {
                pc_s.dispatch(DesktopEvent::Git(GitEvent::GithubPublishChecks {
                    slug: None,
                    name: "worklens/architecture".to_owned(),
                }));
            },
        );
        card.view().addSubview(checks_btn.view());

        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(16.0, 82.0),
                NSSize::new(
                    frame.size.width - 32.0,
                    (frame.size.height - 94.0).max(200.0),
                ),
            ),
            440.0,
        );
        card.view().addSubview(scroll.scroll_view());

        Self {
            card,
            title,
            client_id_input,
            _auth_start_btn: auth_start_btn,
            _logout_btn: logout_btn,
            _boundaries_btn: boundaries_btn,
            _checks_btn: checks_btn,
            scroll,
            action_buttons: Vec::new(),
            sender,
            mtm,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.card.view()
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.card.apply_theme(theme);
        self.title.setTextColor(Some(&theme.text_primary));
        if let Some(auth) = &state.git.github_auth
            && let Some(cid) = auth.get("clientId").and_then(Value::as_str)
            && self.client_id_input.value().is_empty()
        {
            self.client_id_input.set_value(cid);
        }

        let key = format!(
            "dark={};auth={:?};dev={:?};prs={};bnd={}",
            theme.palette.is_dark,
            state.git.github_auth,
            state.git.github_device,
            state.git.prs.len(),
            state.git.boundaries.is_some()
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.action_buttons.clear();

        let doc = self.scroll.document_view();
        let w = doc.frame().size.width.max(340.0);
        let mut y = 6.0;

        let connected = state
            .git
            .github_auth
            .as_ref()
            .and_then(|v| v.get("connected"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let status_lbl = make_mono_label(
            self.mtm,
            &format!(
                "GitHub OAuth Keychain: {}",
                if connected {
                    "Connected"
                } else {
                    "Not connected"
                }
            ),
            12.0,
            if connected {
                &theme.success
            } else {
                &theme.text_muted
            },
        );
        status_lbl.setFrame(NSRect::new(
            NSPoint::new(0.0, y),
            NSSize::new(w - 16.0, 18.0),
        ));
        doc.addSubview(&status_lbl);
        y += 26.0;

        if let Some(dev) = &state.git.github_device
            && let Some(uri) = dev.get("verificationUri").and_then(Value::as_str)
            && let Some(code) = dev.get("userCode").and_then(Value::as_str)
        {
            let info = make_mono_label(
                self.mtm,
                &format!("Enter code `{code}` at {uri}"),
                12.0,
                &theme.accent,
            );
            info.setFrame(NSRect::new(
                NSPoint::new(0.0, y),
                NSSize::new(w - 16.0, 20.0),
            ));
            doc.addSubview(&info);
            y += 24.0;

            let us = self.sender.clone();
            let u = uri.to_owned();
            let open_btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(0.0, y), NSSize::new(150.0, 26.0)),
                "Open GitHub Login",
                ButtonStyle::Primary,
                theme,
                move || us.dispatch(DesktopEvent::OpenExternalUrl(u.clone())),
            );
            doc.addSubview(open_btn.view());
            self.action_buttons.push(open_btn);

            if let Some(did) = dev.get("id").and_then(Value::as_str) {
                let ps = self.sender.clone();
                let did_str = did.to_owned();
                let poll_btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(160.0, y), NSSize::new(124.0, 26.0)),
                    "Poll Auth Status",
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        ps.dispatch(DesktopEvent::Git(GitEvent::GithubAuthPoll(did_str.clone())))
                    },
                );
                doc.addSubview(poll_btn.view());
                self.action_buttons.push(poll_btn);
            }
            y += 36.0;
        }

        if let Some(bnd) = &state.git.boundaries {
            let pretty = serde_json::to_string_pretty(bnd).unwrap_or_else(|_| bnd.to_string());
            let lines = pretty.lines().count().clamp(2, 16) as f64;
            let h = lines * 15.0 + 8.0;
            let blbl = make_mono_label(self.mtm, &pretty, 11.0, &theme.text_secondary);
            blbl.setFrame(NSRect::new(NSPoint::new(0.0, y), NSSize::new(w - 16.0, h)));
            doc.addSubview(&blbl);
            y += h + 10.0;
        }

        for pr in state.git.prs.iter().take(12) {
            let num = pr.get("number").and_then(Value::as_u64).unwrap_or(0);
            let title = pr.get("title").and_then(Value::as_str).unwrap_or("-");
            let lbl = make_mono_label(
                self.mtm,
                &format!("PR #{num}  {title}"),
                11.5,
                &theme.text_primary,
            );
            lbl.setFrame(NSRect::new(
                NSPoint::new(0.0, y),
                NSSize::new(w - 170.0, 18.0),
            ));
            doc.addSubview(&lbl);

            let cs = self.sender.clone();
            let cbtn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(w - 160.0, y - 2.0), NSSize::new(146.0, 24.0)),
                "Post Impact Comment",
                ButtonStyle::Secondary,
                theme,
                move || {
                    cs.dispatch(DesktopEvent::Git(GitEvent::GithubPostImpactComment {
                        slug: None,
                        number: num,
                    }));
                },
            );
            doc.addSubview(cbtn.view());
            self.action_buttons.push(cbtn);
            y += 28.0;
        }
        self.scroll.set_document_height(y.max(300.0));
    }
}
