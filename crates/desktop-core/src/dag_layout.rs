//! Deterministic Sugiyama-style layered DAG layout (`RIGHT` direction) and hit testing.

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::graph_model::{ComponentCategory, ComponentProject};
use worklens_core::Edge;

pub const NODE_WIDTH: f64 = 228.0;
pub const NODE_HEIGHT: f64 = 64.0;
const LAYER_GAP: f64 = 84.0;
const ROW_GAP: f64 = 20.0;
const CANVAS_PAD: f64 = 32.0;

#[derive(Clone, Debug)]
pub struct DagInputNode {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: ComponentCategory,
}

impl DagInputNode {
    #[must_use]
    pub fn from_component(project: &ComponentProject) -> Self {
        Self {
            id: project.id.clone(),
            title: project.name.clone(),
            subtitle: format!(
                "{} · {}",
                if project.root.is_empty() {
                    "."
                } else {
                    &project.root
                },
                project.ecosystems().join("+")
            ),
            category: project.category,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DagInputEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub origin: String,
    pub is_external: bool,
}

impl DagInputEdge {
    #[must_use]
    pub fn from_edge(edge: &Edge, is_external: bool) -> Self {
        Self {
            id: format!("{}->{}", edge.source, edge.target),
            source: edge.source.clone(),
            target: edge.target.clone(),
            origin: edge.origin.clone(),
            is_external,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PositionedNode {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub category: ComponentCategory,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub layer: usize,
}

#[derive(Clone, Debug)]
pub struct PositionedEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub origin: String,
    pub is_external: bool,
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Default)]
pub struct DagLayout {
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<PositionedNode>,
    pub edges: Vec<PositionedEdge>,
}

impl DagLayout {
    #[must_use]
    pub fn hit_test_node(&self, x: f64, y: f64) -> Option<&str> {
        self.nodes
            .iter()
            .rev()
            .find(|n| x >= n.x && x <= n.x + n.width && y >= n.y && y <= n.y + n.height)
            .map(|n| n.id.as_str())
    }

    #[must_use]
    pub fn hit_test_edge(&self, x: f64, y: f64) -> Option<&str> {
        const THRESHOLD_SQ: f64 = 64.0;
        for edge in &self.edges {
            for win in edge.points.windows(2) {
                if dist_to_segment_sq(x, y, win[0], win[1]) <= THRESHOLD_SQ {
                    return Some(edge.id.as_str());
                }
            }
        }
        None
    }
}

/// Computes a cycle-safe hierarchical layered layout flowing left-to-right.
#[must_use]
pub fn compute_dag_layout(nodes: &[DagInputNode], edges: &[DagInputEdge]) -> DagLayout {
    if nodes.is_empty() {
        return DagLayout {
            width: 400.0,
            height: 260.0,
            nodes: Vec::new(),
            edges: Vec::new(),
        };
    }

    let id_to_idx: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(idx, n)| (n.id.as_str(), idx))
        .collect();

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for edge in edges {
        if let (Some(&u), Some(&v)) = (
            id_to_idx.get(edge.source.as_str()),
            id_to_idx.get(edge.target.as_str()),
        ) && u != v
        {
            adj[u].push(v);
        }
    }

    // 1. Cycle-breaking pass (reverse/drop back-edges for longest-path layering)
    let mut state = vec![0_u8; nodes.len()];
    let mut dag_adj: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for start in 0..nodes.len() {
        if state[start] == 0 {
            dfs_acyclic(start, &adj, &mut state, &mut dag_adj);
        }
    }

    // 2. Longest-path layer assignment on DAG
    let mut indegree = vec![0_usize; nodes.len()];
    for targets in &dag_adj {
        for &v in targets {
            indegree[v] += 1;
        }
    }
    let mut queue = VecDeque::new();
    for (i, &deg) in indegree.iter().enumerate() {
        if deg == 0 {
            queue.push_back(i);
        }
    }
    let mut layers = vec![0_usize; nodes.len()];
    while let Some(u) = queue.pop_front() {
        for &v in &dag_adj[u] {
            layers[v] = layers[v].max(layers[u] + 1);
            indegree[v] -= 1;
            if indegree[v] == 0 {
                queue.push_back(v);
            }
        }
    }

    let mut by_layer: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (idx, &layer) in layers.iter().enumerate() {
        by_layer.entry(layer).or_default().push(idx);
    }

    // 3. Barycenter sweep to minimize crossings across adjacent layers
    let mut rank_of = vec![0_usize; nodes.len()];
    for bucket in by_layer.values() {
        for (pos, &idx) in bucket.iter().enumerate() {
            rank_of[idx] = pos;
        }
    }
    let mut rev_adj: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for (u, targets) in dag_adj.iter().enumerate() {
        for &v in targets {
            rev_adj[v].push(u);
        }
    }
    let max_layer = by_layer.keys().copied().max().unwrap_or(0);
    for layer in 1..=max_layer {
        if let Some(bucket) = by_layer.get_mut(&layer) {
            bucket.sort_by(|&a, &b| {
                let ba = barycenter(&rev_adj[a], &rank_of);
                let bb = barycenter(&rev_adj[b], &rank_of);
                ba.partial_cmp(&bb)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| nodes[a].title.cmp(&nodes[b].title))
            });
            for (pos, &idx) in bucket.iter().enumerate() {
                rank_of[idx] = pos;
            }
        }
    }

    // 4. Coordinate assignment
    let mut positioned = vec![
        PositionedNode {
            id: String::new(),
            title: String::new(),
            subtitle: String::new(),
            category: ComponentCategory::Module,
            x: 0.0,
            y: 0.0,
            width: NODE_WIDTH,
            height: NODE_HEIGHT,
            layer: 0,
        };
        nodes.len()
    ];

    let mut max_x = CANVAS_PAD * 2.0 + NODE_WIDTH;
    let mut max_y = CANVAS_PAD * 2.0 + NODE_HEIGHT;
    for (layer, bucket) in &by_layer {
        let x = CANVAS_PAD + (*layer as f64) * (NODE_WIDTH + LAYER_GAP);
        for (row, &idx) in bucket.iter().enumerate() {
            let y = CANVAS_PAD + (row as f64) * (NODE_HEIGHT + ROW_GAP);
            let spec = &nodes[idx];
            positioned[idx] = PositionedNode {
                id: spec.id.clone(),
                title: spec.title.clone(),
                subtitle: spec.subtitle.clone(),
                category: spec.category,
                x,
                y,
                width: NODE_WIDTH,
                height: NODE_HEIGHT,
                layer: *layer,
            };
            max_x = max_x.max(x + NODE_WIDTH + CANVAS_PAD);
            max_y = max_y.max(y + NODE_HEIGHT + CANVAS_PAD);
        }
    }

    let mut out_edges = Vec::with_capacity(edges.len());
    for edge in edges {
        let (Some(&u), Some(&v)) = (
            id_to_idx.get(edge.source.as_str()),
            id_to_idx.get(edge.target.as_str()),
        ) else {
            continue;
        };
        let src = &positioned[u];
        let dst = &positioned[v];
        let sy = src.y + src.height * 0.5;
        let dy = dst.y + dst.height * 0.5;
        let points = if dst.x > src.x + src.width {
            let sx = src.x + src.width;
            let dx = dst.x;
            let mid_x = (sx + dx) * 0.5;
            vec![(sx, sy), (mid_x, sy), (mid_x, dy), (dx, dy)]
        } else {
            // Feedback / cycle edge routed gently underneath
            let sx = src.x + src.width * 0.5;
            let dx = dst.x + dst.width * 0.5;
            let detour_y = src.y.max(dst.y) + NODE_HEIGHT + 18.0;
            vec![
                (sx, src.y + src.height),
                (sx, detour_y),
                (dx, detour_y),
                (dx, dst.y + dst.height),
            ]
        };
        out_edges.push(PositionedEdge {
            id: edge.id.clone(),
            source: edge.source.clone(),
            target: edge.target.clone(),
            origin: edge.origin.clone(),
            is_external: edge.is_external,
            points,
        });
    }

    DagLayout {
        width: max_x,
        height: max_y,
        nodes: positioned,
        edges: out_edges,
    }
}

fn dfs_acyclic(u: usize, adj: &[Vec<usize>], state: &mut [u8], dag_adj: &mut [Vec<usize>]) {
    state[u] = 1;
    for &v in &adj[u] {
        if state[v] == 0 {
            dag_adj[u].push(v);
            dfs_acyclic(v, adj, state, dag_adj);
        } else if state[v] == 2 {
            dag_adj[u].push(v);
        }
        // If state[v] == 1, it is a cycle back-edge -> skip to break cycle deterministically.
    }
    state[u] = 2;
}

fn barycenter(parents: &[usize], rank_of: &[usize]) -> f64 {
    if parents.is_empty() {
        return 0.0;
    }
    let sum: usize = parents.iter().map(|&p| rank_of[p]).sum();
    sum as f64 / parents.len() as f64
}

fn dist_to_segment_sq(px: f64, py: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= f64::EPSILON {
        let ex = px - a.0;
        let ey = py - a.1;
        return ex * ex + ey * ey;
    }
    let t = (((px - a.0) * dx + (py - a.1) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.0 + t * dx;
    let proj_y = a.1 + t * dy;
    let ex = px - proj_x;
    let ey = py - proj_y;
    ex * ex + ey * ey
}

#[cfg(test)]
mod tests {
    use crate::graph_model::ComponentCategory;

    use super::{DagInputEdge, DagInputNode, compute_dag_layout};

    fn node(id: &str) -> DagInputNode {
        DagInputNode {
            id: id.to_owned(),
            title: id.to_owned(),
            subtitle: "crates/".to_owned(),
            category: ComponentCategory::Lib,
        }
    }

    #[test]
    fn orders_layers_handles_cycles_and_hit_tests() {
        let nodes = vec![node("a"), node("b"), node("c")];
        let edges = vec![
            DagInputEdge {
                id: "a->b".to_owned(),
                source: "a".to_owned(),
                target: "b".to_owned(),
                origin: "declared".to_owned(),
                is_external: false,
            },
            DagInputEdge {
                id: "b->c".to_owned(),
                source: "b".to_owned(),
                target: "c".to_owned(),
                origin: "declared".to_owned(),
                is_external: false,
            },
            DagInputEdge {
                id: "c->a".to_owned(),
                source: "c".to_owned(),
                target: "a".to_owned(),
                origin: "cycle".to_owned(),
                is_external: false,
            },
        ];

        let layout = compute_dag_layout(&nodes, &edges);
        assert_eq!(layout.nodes.len(), 3);
        let a = &layout.nodes[0];
        let b = &layout.nodes[1];
        let c = &layout.nodes[2];
        assert!(a.x < b.x && b.x < c.x);
        assert_eq!(layout.hit_test_node(b.x + 10.0, b.y + 10.0), Some("b"));
        assert_eq!(layout.hit_test_node(2.0, 2.0), None);
        assert!(!layout.edges[0].points.is_empty());
    }
}
