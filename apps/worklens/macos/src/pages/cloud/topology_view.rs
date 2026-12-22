//! Interactive Cloud Topology adapter converting `CloudArchitectureGraph` to native `GraphCanvas`.

use objc2_app_kit::NSAutoresizingMaskOptions;
use objc2_foundation::{MainThreadMarker, NSRect};
use worklens_core::{CloudArchitectureGraph, CloudResourceCategory};
use worklens_desktop_core::dag_layout::{
    DagInputEdge, DagInputNode, DagLayout, compute_dag_layout,
};
use worklens_desktop_core::graph_model::ComponentCategory;
use worklens_desktop_core::theme::ThemePalette;
use worklens_ui_kit::containers::FlippedView;
use worklens_ui_kit::graph_canvas::GraphCanvas;
use worklens_ui_kit::theme::UiTheme;

pub(crate) struct CloudTopologyView {
    canvas: GraphCanvas,
    last_sig: String,
}

impl CloudTopologyView {
    #[must_use]
    pub(crate) fn new(mtm: MainThreadMarker, frame: NSRect, theme: &UiTheme) -> Self {
        let canvas = GraphCanvas::new(mtm, frame, theme.palette, |_id| {});
        canvas.view().setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        Self {
            canvas,
            last_sig: String::new(),
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> &FlippedView {
        self.canvas.view()
    }

    pub(crate) fn render(&mut self, graph: Option<&CloudArchitectureGraph>, palette: ThemePalette) {
        let sig = format!(
            "dark={};nodes={};edges={}",
            palette.is_dark,
            graph.map_or(0, |g| g.nodes.len()),
            graph.map_or(0, |g| g.edges.len()),
        );
        if sig == self.last_sig {
            return;
        }
        self.last_sig = sig;

        let layout = graph.map_or_else(DagLayout::default, build_cloud_dag_layout);
        self.canvas.update(&layout, palette, None, true);
    }
}

fn build_cloud_dag_layout(graph: &CloudArchitectureGraph) -> DagLayout {
    let nodes: Vec<DagInputNode> = graph
        .nodes
        .iter()
        .take(300)
        .map(|n| DagInputNode {
            id: n.id.clone(),
            title: n.name.clone(),
            subtitle: format!(
                "{:?} · {} {}",
                n.provider,
                n.node_type,
                if n.is_live { "(live)" } else { "" }
            ),
            category: match n.category {
                CloudResourceCategory::Compute | CloudResourceCategory::ContainersK8s => {
                    ComponentCategory::Service
                }
                CloudResourceCategory::Storage | CloudResourceCategory::Database => {
                    ComponentCategory::Package
                }
                CloudResourceCategory::Network | CloudResourceCategory::Security => {
                    ComponentCategory::Ci
                }
                CloudResourceCategory::Other => ComponentCategory::Module,
            },
        })
        .collect();

    let edges: Vec<DagInputEdge> = graph
        .edges
        .iter()
        .enumerate()
        .map(|(idx, e)| DagInputEdge {
            id: format!("ce-{idx}"),
            source: e.source.clone(),
            target: e.target.clone(),
            origin: e.relation.clone(),
            is_external: e.relation == "deploys",
        })
        .collect();

    compute_dag_layout(&nodes, &edges)
}
