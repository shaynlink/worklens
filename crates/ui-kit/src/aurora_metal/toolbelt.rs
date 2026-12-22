//! AuroraTerm side Toolbelt drawer: History (OSC 133), Bookmarks, Directories, Jobs, Keychain Secrets & Canvas.

use std::rc::Rc;

use aurora_canvas::{CanvasPane, CanvasWidgetKind, DataTable, HexViewer};
use objc2_app_kit::NSAutoresizingMaskOptions;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};

use crate::aurora_metal::overlays::{OverlayCmdSink, OverlayCommand};
use crate::aurora_metal::pty_driver::{PtyDriver, SharedPtyDriver};
use crate::containers::{CardView, ScrollContainer};
use crate::controls::{ActionButton, ButtonStyle, make_mono_label};
use crate::theme::UiTheme;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ToolbeltSection {
    #[default]
    History,
    Bookmarks,
    Directories,
    Jobs,
    Secrets,
    Canvas,
}

pub(crate) struct ToolbeltView {
    pub(crate) card: CardView,
    scroll: ScrollContainer,
    buttons: Vec<ActionButton>,
    mtm: MainThreadMarker,
    on_cmd: OverlayCmdSink,
}

impl ToolbeltView {
    pub(crate) fn new(
        mtm: MainThreadMarker,
        parent_size: NSSize,
        theme: &UiTheme,
        on_cmd: OverlayCmdSink,
    ) -> Self {
        let card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new((parent_size.width - 280.0).max(160.0), 40.0),
                NSSize::new(280.0, (parent_size.height - 44.0).max(200.0)),
            ),
            theme,
        );
        card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        card.view().setHidden(true);
        let scroll = ScrollContainer::new(
            mtm,
            NSRect::new(
                NSPoint::new(8.0, 38.0),
                NSSize::new(264.0, (parent_size.height - 90.0).max(160.0)),
            ),
            320.0,
        );
        card.view().addSubview(scroll.scroll_view());
        Self {
            card,
            scroll,
            buttons: Vec::new(),
            mtm,
            on_cmd,
        }
    }

    pub(crate) fn rebuild(
        &mut self,
        tab: ToolbeltSection,
        driver: Option<&SharedPtyDriver>,
        theme: &UiTheme,
    ) {
        self.card.apply_theme(theme);
        let scroll_ptr =
            std::ptr::from_ref(self.scroll.scroll_view()).cast::<objc2_app_kit::NSView>();
        for sub in self.card.view().subviews().to_vec() {
            if !std::ptr::eq(&*sub, scroll_ptr) {
                sub.removeFromSuperview();
            }
        }
        for sub in self.scroll.document_view().subviews().to_vec() {
            sub.removeFromSuperview();
        }
        self.buttons.clear();

        let sections = [
            ("Hist", ToolbeltSection::History),
            ("Book", ToolbeltSection::Bookmarks),
            ("Dirs", ToolbeltSection::Directories),
            ("Jobs", ToolbeltSection::Jobs),
            ("Sec", ToolbeltSection::Secrets),
            ("Canv", ToolbeltSection::Canvas),
        ];
        let mut bx = 6.0;
        for (title, sec) in sections {
            let cb = Rc::clone(&self.on_cmd);
            let btn = ActionButton::new(
                self.mtm,
                NSRect::new(NSPoint::new(bx, 6.0), NSSize::new(42.0, 24.0)),
                title,
                if sec == tab {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Ghost
                },
                theme,
                move || {
                    if let Ok(mut f) = cb.try_borrow_mut() {
                        f(OverlayCommand::SelectToolbelt(sec));
                    }
                },
            );
            self.card.view().addSubview(btn.view());
            self.buttons.push(btn);
            bx += 45.0;
        }

        let doc = self.scroll.document_view();
        let mut y = 6.0;
        let mut add_line = |txt: &str, cmd: Option<String>| {
            if let Some(c) = cmd {
                let cb = Rc::clone(&self.on_cmd);
                let btn = ActionButton::new(
                    self.mtm,
                    NSRect::new(NSPoint::new(2.0, y), NSSize::new(252.0, 24.0)),
                    txt,
                    ButtonStyle::Secondary,
                    theme,
                    move || {
                        if let Ok(mut f) = cb.try_borrow_mut() {
                            f(OverlayCommand::RunCommand(format!("{c}\n")));
                        }
                    },
                );
                doc.addSubview(btn.view());
                self.buttons.push(btn);
                y += 28.0;
            } else {
                let lbl = make_mono_label(self.mtm, txt, 10.5, &theme.text_secondary);
                lbl.setFrame(NSRect::new(NSPoint::new(4.0, y), NSSize::new(252.0, 18.0)));
                doc.addSubview(&lbl);
                y += 20.0;
            }
        };

        match tab {
            ToolbeltSection::History => {
                let blocks = driver
                    .and_then(|d| d.lock().ok())
                    .and_then(|d| {
                        d.visit_grid(|_, b| {
                            b.iter().map(|blk| blk.command.clone()).collect::<Vec<_>>()
                        })
                    })
                    .unwrap_or_default();
                if blocks.is_empty() {
                    add_line("OSC 133 command blocks appear here.", None);
                } else {
                    for cmd in blocks.into_iter().rev().take(20) {
                        add_line(&format!("$ {cmd}"), Some(cmd));
                    }
                }
            }
            ToolbeltSection::Bookmarks => {
                for cmd in [
                    "cargo check --workspace",
                    "cargo test --workspace",
                    "git status -s",
                ] {
                    add_line(cmd, Some(cmd.to_owned()));
                }
            }
            ToolbeltSection::Directories => {
                for dir in [
                    "cd apps/worklens",
                    "cd crates/aurora-render",
                    "cd crates/runtime",
                ] {
                    add_line(dir, Some(dir.to_owned()));
                }
            }
            ToolbeltSection::Jobs => {
                let alert = driver
                    .and_then(|d| d.lock().ok())
                    .and_then(|d| d.last_trigger_alert.clone())
                    .unwrap_or_else(|| "No active trigger alerts.".to_owned());
                add_line(&alert, None);
            }
            ToolbeltSection::Secrets => {
                let has_gh = PtyDriver::keychain_secret("worklens", "github_token").is_some();
                let has_scw =
                    PtyDriver::keychain_secret("worklens", "scaleway_secret_key").is_some();
                add_line(
                    &format!(
                        "GITHUB_TOKEN (Keychain): {}",
                        if has_gh { "stored" } else { "absent" }
                    ),
                    None,
                );
                add_line(
                    &format!(
                        "SCALEWAY_SECRET (Keychain): {}",
                        if has_scw { "stored" } else { "absent" }
                    ),
                    None,
                );
            }
            ToolbeltSection::Canvas => {
                let csv = DataTable::parse_csv(
                    "crate,role\naurora-core,PTY+Grid\naurora-render,Metal+Shader",
                    ',',
                );
                let hex = HexViewer::format_bytes(b"AuroraTerm Metal", 16);
                let md = CanvasPane::new_markdown(
                    "Canvas".to_owned(),
                    "# AuroraCanvas\n- Live CSV/Hex/MD",
                );
                let md_count = match md.widget {
                    CanvasWidgetKind::Markdown(s) => s.outline.len(),
                    _ => 0,
                };
                add_line(
                    &format!(
                        "CSV rows: {} | Hex: {} | MD h: {md_count}",
                        csv.rows.len(),
                        hex.len()
                    ),
                    None,
                );
            }
        }
        self.scroll.set_document_height(y.max(240.0));
    }
}
