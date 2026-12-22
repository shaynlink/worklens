//! Native macOS AppKit UI kit and semantic styling primitives for Worklens.

pub mod aurora_metal;
pub mod code_editor;
pub mod containers;
pub mod controls;
pub mod git_graph_canvas;
pub mod graph_canvas;
pub mod graph_draw;
pub mod inputs;
pub mod outline;
pub mod target_action;
pub mod theme;
pub mod widgets;

pub use aurora_metal::AuroraTerminalWidget;
pub use code_editor::CodeEditorView;
pub use containers::{CardView, FlippedView, ScrollContainer, SplitContainer, TableBuilder};
pub use controls::{ActionButton, BadgePill, ButtonStyle, make_label, make_mono_label};
pub use git_graph_canvas::GitGraphCanvas;
pub use graph_canvas::GraphCanvas;
pub use inputs::{DropdownButton, SeparatorLine, TextInput};
pub use outline::{OutlineTreeView, TreeNode};
pub use theme::{UiTheme, ns_color, spacing};
pub use widgets::{ErrorBanner, SearchField, SegmentControl};
