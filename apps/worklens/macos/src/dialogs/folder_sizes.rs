//! Native `FolderSizes` dialog using `NSOutlineView` tree + Top Files + Top Folders.

use ferro_macos_runtime::MacosEventSender;
use objc2::rc::Retained;
use objc2_app_kit::NSTextField;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize, NSString};
use worklens_core::FolderSizeEntry;
use worklens_desktop_core::{DesktopEvent, DesktopState, DialogKind, FolderSizesTab};
use worklens_ui_kit::containers::{CardView, FlippedView, ScrollContainer};
use worklens_ui_kit::controls::{ActionButton, ButtonStyle, make_label, make_mono_label};
use worklens_ui_kit::outline::{OutlineTreeView, TreeNode};
use worklens_ui_kit::theme::UiTheme;
use worklens_ui_kit::widgets::SegmentControl;

/// Modal Disk & Folder Breakdown sheet backed by `Operation::FolderSizes`.
pub(crate) struct FolderSizesDialog {
    card: CardView,
    title: Retained<NSTextField>,
    summary_lbl: Retained<NSTextField>,
    tab_segment: SegmentControl,
    hidden_btn: ActionButton,
    _refresh_btn: ActionButton,
    _close_btn: ActionButton,
    outline: OutlineTreeView,
    list_scroll: ScrollContainer,
    last_key: String,
}

impl FolderSizesDialog {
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
            "Folder Sizes",
            &UiTheme::heading_font(16.0),
            &theme.text_primary,
        );
        title.setFrame(NSRect::new(
            NSPoint::new(20.0, 14.0),
            NSSize::new(220.0, 24.0),
        ));
        card.view().addSubview(&title);

        let summary_lbl = make_mono_label(mtm, "Scanning repository…", 11.5, &theme.text_muted);
        summary_lbl.setFrame(NSRect::new(
            NSPoint::new(20.0, 42.0),
            NSSize::new(frame.size.width - 40.0, 18.0),
        ));
        card.view().addSubview(&summary_lbl);

        let hidden_sender = sender.clone();
        let hidden_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(frame.size.width - 330.0, 11.0),
                NSSize::new(146.0, 28.0),
            ),
            "Dotfiles: Shown",
            ButtonStyle::Secondary,
            theme,
            move || hidden_sender.dispatch(DesktopEvent::ToggleFolderSizesHidden),
        );
        card.view().addSubview(hidden_btn.view());

        let refresh_sender = sender.clone();
        let refresh_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(frame.size.width - 174.0, 11.0),
                NSSize::new(80.0, 28.0),
            ),
            "Scan",
            ButtonStyle::Secondary,
            theme,
            move || refresh_sender.dispatch(DesktopEvent::LoadFolderSizes),
        );
        card.view().addSubview(refresh_btn.view());

        let close_sender = sender.clone();
        let close_btn = ActionButton::new(
            mtm,
            NSRect::new(
                NSPoint::new(frame.size.width - 86.0, 11.0),
                NSSize::new(70.0, 28.0),
            ),
            "Close",
            ButtonStyle::Ghost,
            theme,
            move || close_sender.dispatch(DesktopEvent::SetDialog(DialogKind::None)),
        );
        card.view().addSubview(close_btn.view());

        let tab_sender = sender;
        let tab_segment = SegmentControl::new(
            mtm,
            NSRect::new(NSPoint::new(20.0, 68.0), NSSize::new(320.0, 28.0)),
            &["Tree", "Top Files", "Top Folders"],
            0,
            move |idx| {
                let tab = match idx {
                    1 => FolderSizesTab::TopFiles,
                    2 => FolderSizesTab::TopFolders,
                    _ => FolderSizesTab::Tree,
                };
                tab_sender.dispatch(DesktopEvent::SetFolderSizesTab(tab));
            },
        );
        card.view().addSubview(tab_segment.view());

        let body_frame = NSRect::new(
            NSPoint::new(20.0, 108.0),
            NSSize::new(frame.size.width - 40.0, frame.size.height - 124.0),
        );
        let outline = OutlineTreeView::new(mtm, body_frame, "Path", "Size / Items");
        card.view().addSubview(outline.scroll_view());

        let list_scroll = ScrollContainer::new(mtm, body_frame, 360.0);
        list_scroll.scroll_view().setHidden(true);
        card.view().addSubview(list_scroll.scroll_view());

        Self {
            card,
            title,
            summary_lbl,
            tab_segment,
            hidden_btn,
            _refresh_btn: refresh_btn,
            _close_btn: close_btn,
            outline,
            list_scroll,
            last_key: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.card.view()
    }

    pub(crate) fn render(&mut self, mtm: MainThreadMarker, state: &DesktopState, theme: &UiTheme) {
        self.card.apply_theme(theme);
        self.title.setTextColor(Some(&theme.text_primary));
        self.summary_lbl.setTextColor(Some(&theme.text_muted));
        self.hidden_btn
            .set_title(if state.folder_sizes_include_hidden {
                "Dotfiles: Shown"
            } else {
                "Dotfiles: Hidden"
            });
        self.tab_segment.set_selected(match state.folder_sizes_tab {
            FolderSizesTab::Tree => 0,
            FolderSizesTab::TopFiles => 1,
            FolderSizesTab::TopFolders => 2,
        });

        let show_tree = matches!(state.folder_sizes_tab, FolderSizesTab::Tree);
        self.outline.scroll_view().setHidden(!show_tree);
        self.list_scroll.scroll_view().setHidden(show_tree);

        let key = format!(
            "dark={};tab={:?};hid={};ms={};files={}",
            theme.palette.is_dark,
            state.folder_sizes_tab,
            state.folder_sizes_include_hidden,
            state
                .folder_sizes_report
                .as_ref()
                .map_or(0, |r| r.duration_ms),
            state
                .folder_sizes_report
                .as_ref()
                .map_or(0, |r| r.total_files),
        );
        if key == self.last_key {
            return;
        }
        self.last_key = key;

        let Some(report) = &state.folder_sizes_report else {
            self.summary_lbl
                .setStringValue(&NSString::from_str("Scanning directory sizes…"));
            self.outline.set_nodes(&[]);
            return;
        };

        self.summary_lbl
            .setStringValue(&NSString::from_str(&format!(
                "Total: {}  ·  {} files  ·  {} dirs  ·  {} ms",
                format_bytes(report.total_bytes),
                report.total_files,
                report.total_dirs,
                report.duration_ms
            )));

        if show_tree {
            self.outline.set_nodes(&[convert_tree_node(&report.tree)]);
        } else {
            for view in self.list_scroll.document_view().subviews().to_vec() {
                view.removeFromSuperview();
            }
            let items = if matches!(state.folder_sizes_tab, FolderSizesTab::TopFiles) {
                &report.top_largest_files
            } else {
                &report.top_largest_dirs
            };
            let width = self.list_scroll.document_view().frame().size.width;
            let mut y = 4.0;
            for item in items.iter().take(50) {
                let path_lbl = make_mono_label(mtm, &item.path, 11.5, &theme.text_primary);
                path_lbl.setFrame(NSRect::new(
                    NSPoint::new(4.0, y),
                    NSSize::new((width - 140.0).max(200.0), 18.0),
                ));
                self.list_scroll.document_view().addSubview(&path_lbl);

                let size_lbl = make_mono_label(
                    mtm,
                    &format_bytes(item.size_bytes),
                    11.5,
                    &theme.text_secondary,
                );
                size_lbl.setFrame(NSRect::new(
                    NSPoint::new(width - 124.0, y),
                    NSSize::new(116.0, 18.0),
                ));
                self.list_scroll.document_view().addSubview(&size_lbl);
                y += 24.0;
            }
            self.list_scroll.set_document_height(y.max(320.0));
        }
    }
}

fn convert_tree_node(entry: &FolderSizeEntry) -> TreeNode {
    let detail = if entry.is_dir {
        format!(
            "{} ({}f / {}d)",
            format_bytes(entry.size_bytes),
            entry.file_count,
            entry.dir_count
        )
    } else {
        format_bytes(entry.size_bytes)
    };
    let children = entry.children.as_ref().map_or_else(Vec::new, |items| {
        items.iter().map(convert_tree_node).collect()
    });
    TreeNode {
        label: entry.name.clone(),
        detail,
        children,
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
