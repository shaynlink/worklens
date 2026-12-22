//! AuroraTerm native header bar and popup overlays (Search, QuickSelect, Palette, Replay, Shortcuts).

use std::cell::RefCell;
use std::rc::Rc;

use aurora_mux::{LayoutType, Tab};
use objc2_app_kit::NSAutoresizingMaskOptions;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};

use crate::aurora_metal::pty_driver::SharedPtyDriver;
use crate::aurora_metal::toolbelt::{ToolbeltSection, ToolbeltView};
use crate::containers::{CardView, ScrollContainer};
use crate::controls::{ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label};
use crate::theme::UiTheme;
use crate::widgets::SearchField;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AuroraOverlayKind {
    #[default]
    None,
    Palette,
    QuickSelect,
    Search,
    Replay,
    Help,
}

#[derive(Clone, Debug)]
pub enum OverlayCommand {
    SelectTab(usize),
    NewTab,
    CloseActive,
    SplitRight,
    SplitDown,
    ToggleZoom,
    SetLayout(LayoutType),
    ToggleOverlay(AuroraOverlayKind),
    ToggleToolbelt,
    SelectToolbelt(ToolbeltSection),
    ToggleCrt,
    ClearBuffer,
    ExportMarkdown,
    SetSearchQuery(String),
    ScrubReplay(usize),
    CopyQuickSelect(String),
    RunCommand(String),
}

pub(crate) type OverlayCmdSink = Rc<RefCell<Box<dyn FnMut(OverlayCommand)>>>;

pub(crate) struct AuroraChromeViews {
    pub(crate) header_card: CardView,
    tab_buttons: Vec<ActionButton>,
    action_buttons: Vec<ActionButton>,
    branch_badge: BadgePill,
    pub(crate) overlay_card: CardView,
    overlay_scroll: ScrollContainer,
    overlay_buttons: Vec<ActionButton>,
    search_field: Option<SearchField>,
    pub(crate) toolbelt: ToolbeltView,
    last_key: String,
    mtm: MainThreadMarker,
    on_cmd: OverlayCmdSink,
}

impl AuroraChromeViews {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        parent_size: NSSize,
        theme: &UiTheme,
        on_cmd: OverlayCmdSink,
    ) -> Self {
        let header_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::ZERO, NSSize::new(parent_size.width, 38.0)),
            theme,
        );
        header_card
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);

        let branch_badge = BadgePill::new(
            mtm,
            NSRect::new(
                NSPoint::new(parent_size.width - 148.0, 8.0),
                NSSize::new(136.0, 22.0),
            ),
            "aurora-metal",
            &theme.accent_bg,
            &theme.accent,
            &theme.accent,
        );
        branch_badge
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);

        let overlay_card = CardView::new(
            mtm,
            NSRect::new(NSPoint::new(12.0, 44.0), NSSize::new(420.0, 240.0)),
            theme,
        );
        overlay_card.view().setHidden(true);
        let overlay_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(NSPoint::new(8.0, 42.0), NSSize::new(404.0, 190.0)),
            240.0,
        );
        overlay_card.view().addSubview(overlay_scroll.scroll_view());
        let toolbelt = ToolbeltView::new(mtm, parent_size, theme, Rc::clone(&on_cmd));

        Self {
            header_card,
            tab_buttons: Vec::new(),
            action_buttons: Vec::new(),
            branch_badge,
            overlay_card,
            overlay_scroll,
            overlay_buttons: Vec::new(),
            search_field: None,
            toolbelt,
            last_key: String::new(),
            mtm,
            on_cmd,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &mut self,
        tabs: &[Tab],
        active_tab: usize,
        overlay: AuroraOverlayKind,
        toolbelt_open: bool,
        toolbelt_tab: ToolbeltSection,
        crt_mode: bool,
        search_query: &str,
        replay_idx: usize,
        branch: Option<&str>,
        driver: Option<&SharedPtyDriver>,
        theme: &UiTheme,
    ) {
        self.header_card.apply_theme(theme);
        self.overlay_card.apply_theme(theme);
        self.overlay_card
            .view()
            .setHidden(overlay == AuroraOverlayKind::None);
        self.toolbelt.card.view().setHidden(!toolbelt_open);

        let blocks_cnt = driver
            .and_then(|d| d.lock().ok())
            .and_then(|d| d.visit_grid(|_, b| b.len()))
            .unwrap_or(0);
        let replay_len = driver
            .and_then(|d| d.lock().ok())
            .map_or(0, |d| d.replay.snapshot_count());

        let key = format!(
            "dark={};tabs={};act={};ov={:?};tb={}:{:?};crt={crt_mode};q={search_query};rp={replay_idx}/{replay_len};bl={blocks_cnt};br={:?}",
            theme.palette.is_dark,
            tabs.len(),
            active_tab,
            overlay,
            toolbelt_open,
            toolbelt_tab,
            branch
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        self.rebuild_header(tabs, active_tab, crt_mode, branch, theme);
        self.rebuild_overlay(overlay, search_query, replay_idx, replay_len, driver, theme);
        if toolbelt_open {
            self.toolbelt.rebuild(toolbelt_tab, driver, theme);
        }
    }

    fn rebuild_header(
        &mut self,
        tabs: &[Tab],
        active_tab: usize,
        crt_mode: bool,
        branch: Option<&str>,
        theme: &UiTheme,
    ) {
        for sub in self.header_card.view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.tab_buttons.clear();
        self.action_buttons.clear();

        let mut x = 8.0;
        for (idx, tab) in tabs.iter().enumerate() {
            let cb = Rc::clone(&self.on_cmd);
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(x, 6.0), NSSize::new(82.0, 24.0)),
                &tab.title,
                if idx == active_tab {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Ghost
                },
                theme,
                move || {
                    if let Ok(mut f) = cb.try_borrow_mut() {
                        f(OverlayCommand::SelectTab(idx));
                    }
                },
            );
            self.header_card.view().addSubview(btn.view());
            self.tab_buttons.push(btn);
            x += 86.0;
        }

        let controls: [(&str, OverlayCommand, f64); 11] = [
            ("+Tab", OverlayCommand::NewTab, 52.0),
            ("Split ▸", OverlayCommand::SplitRight, 62.0),
            ("Split ▾", OverlayCommand::SplitDown, 62.0),
            ("Zoom", OverlayCommand::ToggleZoom, 54.0),
            ("Fat", OverlayCommand::SetLayout(LayoutType::Fat), 42.0),
            ("Tall", OverlayCommand::SetLayout(LayoutType::Tall), 44.0),
            ("Grid", OverlayCommand::SetLayout(LayoutType::Grid), 46.0),
            (
                "Quick",
                OverlayCommand::ToggleOverlay(AuroraOverlayKind::QuickSelect),
                56.0,
            ),
            (
                "Search",
                OverlayCommand::ToggleOverlay(AuroraOverlayKind::Search),
                60.0,
            ),
            (
                "Replay",
                OverlayCommand::ToggleOverlay(AuroraOverlayKind::Replay),
                60.0,
            ),
            ("Toolbelt", OverlayCommand::ToggleToolbelt, 70.0),
        ];
        for (title, cmd, bw) in controls {
            let cb = Rc::clone(&self.on_cmd);
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(x, 6.0), NSSize::new(bw, 24.0)),
                title,
                ButtonStyle::Secondary,
                theme,
                move || {
                    if let Ok(mut f) = cb.try_borrow_mut() {
                        f(cmd.clone());
                    }
                },
            );
            self.header_card.view().addSubview(btn.view());
            self.action_buttons.push(btn);
            x += bw + 4.0;
        }

        let crt_cb = Rc::clone(&self.on_cmd);
        let crt_btn = ActionButton::new(
            self.mtm,
            NSRect::new(NSPoint::new(x, 6.0), NSSize::new(56.0, 24.0)),
            if crt_mode { "CRT●" } else { "CRT" },
            ButtonStyle::Ghost,
            theme,
            move || {
                if let Ok(mut f) = crt_cb.try_borrow_mut() {
                    f(OverlayCommand::ToggleCrt);
                }
            },
        );
        self.header_card.view().addSubview(crt_btn.view());
        self.action_buttons.push(crt_btn);

        let badge_txt =
            branch.map_or_else(|| "Metal 120Hz".to_owned(), |b| format!(" {b} · 120Hz"));
        self.branch_badge
            .update(&badge_txt, &theme.accent_bg, &theme.accent, &theme.accent);
        self.header_card.view().addSubview(self.branch_badge.view());
    }

    fn rebuild_overlay(
        &mut self,
        overlay: AuroraOverlayKind,
        search_query: &str,
        replay_idx: usize,
        replay_len: usize,
        driver: Option<&SharedPtyDriver>,
        theme: &UiTheme,
    ) {
        if overlay == AuroraOverlayKind::None {
            return;
        }
        let scroll_ptr =
            std::ptr::from_ref(self.overlay_scroll.scroll_view()).cast::<objc2_app_kit::NSView>();
        for sub in self.overlay_card.view().subviews().to_vec() {
            if !std::ptr::eq(&*sub, scroll_ptr) {
                sub.removeFromSuperview();
            }
        }
        for sub in self.overlay_scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.overlay_buttons.clear();
        self.search_field = None;

        let title = match overlay {
            AuroraOverlayKind::Palette => "Command Palette (⌘P)",
            AuroraOverlayKind::QuickSelect => "QuickSelect (⌘⇧Space)",
            AuroraOverlayKind::Search => "Search Terminal Output (⌘F)",
            AuroraOverlayKind::Replay => "Instant Replay Scrubber (⌘⌥R)",
            AuroraOverlayKind::Help => "AuroraTerm Keyboard Shortcuts",
            AuroraOverlayKind::None => "",
        };
        let hdr = make_label(
            self.mtm,
            title,
            &UiTheme::heading_font(13.0),
            &theme.text_primary,
        );
        hdr.setFrame(NSRect::new(
            NSPoint::new(12.0, 10.0),
            NSSize::new(300.0, 18.0),
        ));
        self.overlay_card.view().addSubview(&hdr);

        let close_cb = Rc::clone(&self.on_cmd);
        let close_btn = ActionButton::new(
            self.mtm,
            NSRect::new(NSPoint::new(344.0, 6.0), NSSize::new(64.0, 24.0)),
            "Esc",
            ButtonStyle::Ghost,
            theme,
            move || {
                if let Ok(mut f) = close_cb.try_borrow_mut() {
                    f(OverlayCommand::ToggleOverlay(AuroraOverlayKind::None));
                }
            },
        );
        self.overlay_card.view().addSubview(close_btn.view());
        self.overlay_buttons.push(close_btn);

        let doc = self.overlay_scroll.document_view();
        let mut y = 6.0;
        match overlay {
            AuroraOverlayKind::Search => {
                let scb = Rc::clone(&self.on_cmd);
                let field = SearchField::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(4.0, y), NSSize::new(380.0, 26.0)),
                    "Search visible + scrollback lines…",
                    move |q| {
                        if let Ok(mut f) = scb.try_borrow_mut() {
                            f(OverlayCommand::SetSearchQuery(q));
                        }
                    },
                );
                field.set_text(search_query);
                doc.addSubview(field.view());
                self.search_field = Some(field);
                y += 34.0;
            }
            AuroraOverlayKind::QuickSelect => {
                let matches = driver
                    .and_then(|d| d.lock().ok())
                    .map(|d| d.quickselect_matches())
                    .unwrap_or_default();
                for m in matches.into_iter().take(24) {
                    let cb = Rc::clone(&self.on_cmd);
                    let text = m.text.clone();
                    let btn = ActionButton::new(
                        self.mtm,
                        NSRect::new(NSPoint::new(4.0, y), NSSize::new(384.0, 24.0)),
                        &format!("[{}] {}", m.hint, m.text),
                        ButtonStyle::Secondary,
                        theme,
                        move || {
                            if let Ok(mut f) = cb.try_borrow_mut() {
                                f(OverlayCommand::CopyQuickSelect(text.clone()));
                            }
                        },
                    );
                    doc.addSubview(btn.view());
                    self.overlay_buttons.push(btn);
                    y += 28.0;
                }
                if y == 6.0 {
                    let empty = make_mono_label(
                        self.mtm,
                        "No URL / SHA / path matches.",
                        11.5,
                        &theme.text_muted,
                    );
                    empty.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(380.0, 18.0)));
                    doc.addSubview(&empty);
                    y += 26.0;
                }
            }
            AuroraOverlayKind::Replay => {
                let info = make_mono_label(
                    self.mtm,
                    &format!("Frame {replay_idx}/{replay_len} captured in memory"),
                    11.5,
                    &theme.text_secondary,
                );
                info.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(380.0, 18.0)));
                doc.addSubview(&info);
                y += 26.0;
                for (label, target) in [
                    ("Earliest", 0),
                    ("Prev -1", replay_idx.saturating_sub(1)),
                    ("Next +1", (replay_idx + 1).min(replay_len)),
                    ("Live", replay_len),
                ] {
                    let cb = Rc::clone(&self.on_cmd);
                    let btn = ActionButton::new(
                        self.mtm,
                        NSRect::new(NSPoint::new(4.0, y), NSSize::new(140.0, 24.0)),
                        label,
                        ButtonStyle::Secondary,
                        theme,
                        move || {
                            if let Ok(mut f) = cb.try_borrow_mut() {
                                f(OverlayCommand::ScrubReplay(target));
                            }
                        },
                    );
                    doc.addSubview(btn.view());
                    self.overlay_buttons.push(btn);
                    y += 28.0;
                }
            }
            AuroraOverlayKind::Palette => {
                for (label, cmd) in [
                    ("Split Vertical Right (⌘D)", OverlayCommand::SplitRight),
                    ("Split Horizontal Down (⌘⇧D)", OverlayCommand::SplitDown),
                    ("Toggle Zoom Stack (⌘⇧↩)", OverlayCommand::ToggleZoom),
                    ("Clear Buffer (⌘K)", OverlayCommand::ClearBuffer),
                    ("Export Blocks to Markdown", OverlayCommand::ExportMarkdown),
                    ("Toggle Toolbelt (⌘.)", OverlayCommand::ToggleToolbelt),
                    ("Toggle CRT Phosphor Shader", OverlayCommand::ToggleCrt),
                ] {
                    let cb = Rc::clone(&self.on_cmd);
                    let btn = ActionButton::new(
                        self.mtm,
                        NSRect::new(NSPoint::new(4.0, y), NSSize::new(384.0, 24.0)),
                        label,
                        ButtonStyle::Secondary,
                        theme,
                        move || {
                            if let Ok(mut f) = cb.try_borrow_mut() {
                                f(cmd.clone());
                            }
                        },
                    );
                    doc.addSubview(btn.view());
                    self.overlay_buttons.push(btn);
                    y += 28.0;
                }
            }
            AuroraOverlayKind::Help => {
                for line in [
                    "⌘P Command Palette   · ⌘F Search Scrollback",
                    "⌘⇧Space QuickSelect  · ⌘⌥R Instant Replay",
                    "⌘D Split Right       · ⌘⇧D Split Down",
                    "⌘⇧↩ Toggle Zoom      · ⌘T New Tab / ⌘W Close",
                    "⌘. Toolbelt Drawer   · ⌘K Clear Terminal",
                ] {
                    let lbl = make_mono_label(self.mtm, line, 11.0, &theme.text_secondary);
                    lbl.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(386.0, 18.0)));
                    doc.addSubview(&lbl);
                    y += 22.0;
                }
            }
            AuroraOverlayKind::None => {}
        }
        self.overlay_scroll.set_document_height(y.max(180.0));
    }
}
