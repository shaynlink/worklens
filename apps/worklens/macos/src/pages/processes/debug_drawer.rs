//! Debug Tools Drawer: Node V8 Inspector, Rust Backtraces & isolated `WKWebView` (`LocalPreviewWebView`).

use ferro_macos_runtime::MacosEventSender;
use ferro_macos_runtime::preview_webview::{LocalPreviewWebView, is_allowed_local_preview_url};
use objc2::rc::Retained;
use objc2_app_kit::{NSAutoresizingMaskOptions, NSTextField};
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_desktop_core::{DesktopEvent, DesktopState, OpsEvent, PreviewViewport};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::inputs::TextInput;
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SegmentControl;

pub(crate) struct DebugToolsDrawerView {
    card: CardView,
    title_lbl: Retained<NSTextField>,
    inspector_lbl: Retained<NSTextField>,
    _copy_ws_btn: ActionButton,
    rust_scroll: ScrollContainer,
    url_input: TextInput,
    _reload_btn: ActionButton,
    _ext_btn: ActionButton,
    viewport_seg: SegmentControl,
    preview_host: CardView,
    preview_webview: LocalPreviewWebView,
    url_status_lbl: Retained<NSTextField>,
    last_url: String,
    last_ws: Option<String>,
    last_logs_key: String,
    mtm: MainThreadMarker,
}

impl DebugToolsDrawerView {
    #[must_use]
    pub(crate) fn new(
        mtm: MainThreadMarker,
        stage_size: NSSize,
        theme: &UiTheme,
        sender: MacosEventSender<DesktopEvent>,
    ) -> Self {
        let w = 520.0;
        let h = (stage_size.height - 64.0).max(480.0);
        let card = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new((stage_size.width - w - 12.0).max(16.0), 8.0),
                NSSize::new(w, h),
            ),
            theme,
        );
        card.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        card.view().setHidden(true);

        let title_lbl = make_label(
            mtm,
            "Debug Tools",
            &UiTheme::heading_font(14.0),
            &theme.text_primary,
        );
        title_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 10.0),
            NSSize::new(380.0, 20.0),
        ));
        card.view().addSubview(&title_lbl);

        let cl_s = sender.clone();
        let close_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 76.0, 6.0), NSSize::new(62.0, 24.0)),
            "Close",
            ButtonStyle::Ghost,
            theme,
            move || cl_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessCloseDebug)),
        );
        card.view().addSubview(close_btn.view());
        let _ = close_btn;

        let inspector_lbl = make_mono_label(
            mtm,
            "Node Inspector: waiting for ws://127.0.0.1:<port>/...",
            11.0,
            &theme.text_muted,
        );
        inspector_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 38.0),
            NSSize::new(w - 130.0, 18.0),
        ));
        card.view().addSubview(&inspector_lbl);

        let cp_s = sender.clone();
        let copy_ws_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 110.0, 34.0), NSSize::new(96.0, 24.0)),
            "Copy DevTools",
            ButtonStyle::Secondary,
            theme,
            move || cp_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessRefresh)),
        );
        card.view().addSubview(copy_ws_btn.view());

        let rust_scroll = ScrollContainer::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 66.0), NSSize::new(w - 28.0, 96.0)),
            120.0,
        );
        card.view().addSubview(rust_scroll.scroll_view());

        let pv_hdr = make_label(
            mtm,
            "Web Preview (Localhost-Only WKWebView)",
            &UiTheme::heading_font(12.5),
            &theme.text_primary,
        );
        pv_hdr.setFrame(NSRect::new(
            NSPoint::new(14.0, 170.0),
            NSSize::new(260.0, 18.0),
        ));
        card.view().addSubview(&pv_hdr);

        let vp_s = sender.clone();
        let viewport_seg = SegmentControl::new(
            mtm,
            NSRect::new(NSPoint::new(w - 224.0, 166.0), NSSize::new(210.0, 24.0)),
            &["Desktop", "Tablet", "Mobile"],
            0,
            move |idx| {
                let vp = match idx {
                    1 => PreviewViewport::Tablet,
                    2 => PreviewViewport::Mobile,
                    _ => PreviewViewport::Desktop,
                };
                vp_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessSetViewport(vp)));
            },
        );
        card.view().addSubview(viewport_seg.view());

        let us = sender.clone();
        let url_input = TextInput::new(
            mtm,
            NSRect::new(NSPoint::new(14.0, 198.0), NSSize::new(w - 200.0, 26.0)),
            "http://localhost:5173",
            move |url| us.dispatch(DesktopEvent::Ops(OpsEvent::ProcessSetPreviewUrl(url))),
        );
        card.view().addSubview(url_input.view());

        let url_status_lbl =
            make_mono_label(mtm, "Origin confined to loopback.", 10.5, &theme.success);
        url_status_lbl.setFrame(NSRect::new(
            NSPoint::new(14.0, 226.0),
            NSSize::new(w - 28.0, 16.0),
        ));
        card.view().addSubview(&url_status_lbl);

        let preview_host = CardView::new(
            mtm,
            NSRect::new(
                NSPoint::new(14.0, 246.0),
                NSSize::new(w - 28.0, (h - 258.0).max(200.0)),
            ),
            theme,
        );
        preview_host
            .view()
            .setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        let preview_webview = LocalPreviewWebView::new(
            mtm,
            NSRect::new(NSPoint::ZERO, NSSize::new(w - 28.0, (h - 258.0).max(200.0))),
        );
        preview_host.view().addSubview(preview_webview.as_view());
        card.view().addSubview(preview_host.view());

        let rl_s = sender.clone();
        let rl_tf = url_input.text_field().clone();
        let reload_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 178.0, 198.0), NSSize::new(76.0, 26.0)),
            "Load",
            ButtonStyle::Secondary,
            theme,
            move || {
                rl_s.dispatch(DesktopEvent::Ops(OpsEvent::ProcessSetPreviewUrl(
                    rl_tf.stringValue().to_string(),
                )))
            },
        );
        card.view().addSubview(reload_btn.view());

        let ex_s = sender;
        let ex_tf = url_input.text_field().clone();
        let ext_btn = ActionButton::new(
            mtm,
            NSRect::new(NSPoint::new(w - 94.0, 198.0), NSSize::new(80.0, 26.0)),
            "Browser",
            ButtonStyle::Ghost,
            theme,
            move || {
                ex_s.dispatch(DesktopEvent::OpenExternalUrl(
                    ex_tf.stringValue().to_string(),
                ))
            },
        );
        card.view().addSubview(ext_btn.view());

        Self {
            card,
            title_lbl,
            inspector_lbl,
            _copy_ws_btn: copy_ws_btn,
            rust_scroll,
            url_input,
            _reload_btn: reload_btn,
            _ext_btn: ext_btn,
            viewport_seg,
            preview_host,
            preview_webview,
            url_status_lbl,
            last_url: String::new(),
            last_ws: None,
            last_logs_key: String::new(),
            mtm,
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.card.view()
    }

    pub(crate) fn render(&mut self, state: &DesktopState, theme: &UiTheme) {
        self.card.apply_theme(theme);
        self.preview_host.apply_theme(theme);
        self.title_lbl.setTextColor(Some(&theme.text_primary));
        self.card.view().setHidden(!state.ops.debug_drawer_open);
        if !state.ops.debug_drawer_open {
            return;
        }

        if let Some(pid) = &state.ops.selected_process_id
            && let Some(proc) = state.ops.processes.iter().find(|p| &p.id == pid)
        {
            self.title_lbl.setStringValue(&NSString::from_str(&format!(
                "Debug Tools — {} (PID {}, {:?})",
                proc.name, proc.pid, proc.debug_mode
            )));
        }

        let ws_url = state
            .ops
            .process_logs
            .iter()
            .find_map(|entry| extract_ws_url(&entry.text))
            .map(|ws| format!("devtools://devtools/bundled/js_app.html?ws={ws}"));
        if ws_url != self.last_ws {
            self.last_ws = ws_url.clone();
            let txt = ws_url
                .as_deref()
                .unwrap_or("Node Inspector: waiting for ws://127.0.0.1:<port>/...");
            self.inspector_lbl.setStringValue(&NSString::from_str(txt));
        }

        let logs_key = format!(
            "dark={};n={}",
            theme.palette.is_dark,
            state.ops.process_logs.len()
        );
        if logs_key != self.last_logs_key {
            self.last_logs_key = logs_key;
            let doc = self.rust_scroll.document_view();
            for sub in doc.subviews().to_vec() {
                sub.removeFromSuperview();
            }
            let mut ry = 4.0;
            let rust_errs: Vec<_> = state
                .ops
                .process_logs
                .iter()
                .filter(|l| {
                    l.text.contains("panic")
                        || l.text.contains("error[")
                        || format!("{:?}", l.level) == "Error"
                })
                .rev()
                .take(10)
                .collect();
            if rust_errs.is_empty() {
                let ok = make_mono_label(
                    self.mtm,
                    "✓ No Rust panics or compiler errors.",
                    11.0,
                    &theme.success,
                );
                ok.setFrame(NSRect::new(NSPoint::new(4.0, ry), NSSize::new(460.0, 18.0)));
                doc.addSubview(&ok);
                ry += 22.0;
            } else {
                for l in rust_errs {
                    let lbl = make_mono_label(self.mtm, &l.text, 10.5, &theme.destructive);
                    lbl.setFrame(NSRect::new(NSPoint::new(4.0, ry), NSSize::new(460.0, 18.0)));
                    doc.addSubview(&lbl);
                    ry += 20.0;
                }
            }
            self.rust_scroll.set_document_height(ry.max(96.0));
        }

        let host_w = self.preview_host.view().frame().size.width.max(360.0);
        let host_h = self.preview_host.view().frame().size.height.max(180.0);
        let vp_w = state
            .ops
            .debug_viewport
            .width_px()
            .map_or(host_w, |w| w.min(host_w));
        let vp_x = ((host_w - vp_w) * 0.5).max(0.0);
        self.preview_webview.as_view().setFrame(NSRect::new(
            NSPoint::new(vp_x, 0.0),
            NSSize::new(vp_w, host_h),
        ));
        self.viewport_seg
            .set_selected(match state.ops.debug_viewport {
                PreviewViewport::Desktop => 0,
                PreviewViewport::Tablet => 1,
                PreviewViewport::Mobile => 2,
            });

        let target_url = if state.ops.debug_preview_url.is_empty() {
            "http://localhost:5173"
        } else {
            state.ops.debug_preview_url.as_str()
        };
        if target_url != self.last_url {
            self.last_url = target_url.to_owned();
            self.url_input.set_value(target_url);
            if is_allowed_local_preview_url(target_url) {
                match self.preview_webview.load_local_url(target_url) {
                    Ok(()) => {
                        self.url_status_lbl.setTextColor(Some(&theme.success));
                        self.url_status_lbl
                            .setStringValue(&NSString::from_str(&format!(
                                "Previewing loopback: {target_url}"
                            )));
                    }
                    Err(e) => {
                        self.url_status_lbl.setTextColor(Some(&theme.destructive));
                        self.url_status_lbl
                            .setStringValue(&NSString::from_str(&e.to_string()));
                    }
                }
            } else {
                self.url_status_lbl.setTextColor(Some(&theme.destructive));
                self.url_status_lbl.setStringValue(&NSString::from_str(
                    "Blocked: LocalPreviewWebView permits localhost / 127.0.0.1 / [::1] only.",
                ));
            }
        }
    }
}

fn extract_ws_url(text: &str) -> Option<&str> {
    let start = text
        .find("ws://127.0.0.1:")
        .or_else(|| text.find("ws://localhost:"))?;
    let tail = &text[start..];
    let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
    Some(&tail[..end])
}
