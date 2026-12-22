//! Component identity grouping, categorization, filtering, and 300-node cap matching Worklens graph semantics.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use worklens_core::{ComponentGroup, Edge, Evidence, Graph, Project, Provenance};

/// Hard node limit rendered on the interactive DAG canvas (matches Worklens V1 architecture guard).
pub const MAX_GRAPH_NODES: usize = 300;

/// Component visual/semantic role matching CSS `.component-*` categories.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ComponentCategory {
    Service,
    Lib,
    Ci,
    Tool,
    Package,
    Dependency,
    Module,
}

impl ComponentCategory {
    pub const ALL: [Self; 7] = [
        Self::Service,
        Self::Lib,
        Self::Ci,
        Self::Tool,
        Self::Package,
        Self::Dependency,
        Self::Module,
    ];

    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Service => "service",
            Self::Lib => "lib",
            Self::Ci => "ci",
            Self::Tool => "tool",
            Self::Package => "package",
            Self::Dependency => "dependency",
            Self::Module => "module",
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Service => "Services",
            Self::Lib => "Libraries",
            Self::Ci => "CI",
            Self::Tool => "Tools",
            Self::Package => "Packages",
            Self::Dependency => "Dependencies / vendors",
            Self::Module => "Other",
        }
    }
}

/// Consolidated architecture component aggregating multi-tool declarations (`nx`, `cargo`, `pnpm`, `npm`).
#[derive(Clone, Debug)]
pub struct ComponentProject {
    pub id: String,
    pub name: String,
    pub root: String,
    pub kind: String,
    pub ecosystem: String,
    pub manifest: String,
    pub external: bool,
    pub targets: Vec<String>,
    pub features: Vec<String>,
    pub members: Vec<Project>,
    pub category: ComponentCategory,
}

impl ComponentProject {
    #[must_use]
    pub fn ecosystems(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for member in &self.members {
            set.insert(member.ecosystem.clone());
        }
        set.into_iter().collect()
    }
}

/// Consolidated component graph ready for filtering and DAG layout.
#[derive(Clone, Debug, Default)]
pub struct ComponentGraph {
    pub nodes: Vec<ComponentProject>,
    pub edges: Vec<Edge>,
    pub sources: Vec<Provenance>,
}

/// Scope filter for the Architecture view.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GraphScope {
    #[default]
    All,
    LocalOnly,
    ExternalOnly,
}

/// Interactive Architecture filter configuration.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GraphFilter {
    pub scope: GraphScope,
    pub ecosystem: Option<String>,
    pub query: String,
    pub include_vendors: bool,
    pub hidden_categories: BTreeSet<ComponentCategory>,
}

/// Filtered subset capped at [`MAX_GRAPH_NODES`].
#[derive(Clone, Debug, Default)]
pub struct FilteredGraph {
    pub nodes: Vec<ComponentProject>,
    pub edges: Vec<Edge>,
    pub total_matching: usize,
    pub truncated: bool,
}

fn ecosystem_priority(ecosystem: &str) -> usize {
    match ecosystem {
        "nx" => 0,
        "cargo" => 1,
        "pnpm" => 2,
        "npm" => 3,
        _ => 4,
    }
}

/// Infers semantic role from member roots and kinds (matching `component-category.ts`).
#[must_use]
pub fn classify_component(external: bool, members: &[Project]) -> ComponentCategory {
    if external {
        return ComponentCategory::Dependency;
    }
    let has_seg = |needles: &[&str]| -> bool {
        members.iter().any(|m| {
            m.root
                .to_ascii_lowercase()
                .split('/')
                .any(|seg| needles.contains(&seg))
        })
    };
    if has_seg(&[".github", ".gitlab", ".circleci", "ci", "workflows"]) {
        return ComponentCategory::Ci;
    }
    if has_seg(&["tools", "tooling", "scripts", "generators"]) {
        return ComponentCategory::Tool;
    }
    if has_seg(&["libs", "lib", "libraries", "packages", "crates"]) {
        return ComponentCategory::Lib;
    }
    if has_seg(&["apps", "services"])
        || members
            .iter()
            .any(|m| matches!(m.kind.as_str(), "app" | "application" | "service"))
    {
        return ComponentCategory::Service;
    }
    if members
        .iter()
        .any(|m| matches!(m.kind.as_str(), "lib" | "library" | "crate"))
    {
        return ComponentCategory::Lib;
    }
    if members.iter().any(|m| m.kind == "package") {
        return ComponentCategory::Package;
    }
    ComponentCategory::Module
}

impl ComponentGraph {
    /// Consolidates raw multi-tool graph nodes into directory-grouped component identities.
    #[must_use]
    pub fn from_graph(graph: &Graph) -> Self {
        let originals: HashMap<&str, &Project> =
            graph.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
        let mut aliases: HashMap<String, String> = HashMap::new();
        let mut nodes: Vec<ComponentProject> = Vec::new();
        let mut groups: Vec<ComponentGroup> = graph.components.clone();
        let grouped: HashSet<String> = groups
            .iter()
            .flat_map(|g| g.member_ids.iter().cloned())
            .collect();

        let mut by_dir: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for node in &graph.nodes {
            if node.external || grouped.contains(&node.id) || node.root.starts_with('/') {
                continue;
            }
            let parts: Vec<&str> = node
                .root
                .split('/')
                .filter(|part| !part.is_empty() && *part != ".")
                .collect();
            if parts.contains(&"..") {
                continue;
            }
            by_dir
                .entry(parts.join("/"))
                .or_default()
                .push(node.id.clone());
        }
        for (root, member_ids) in by_dir {
            if member_ids.len() > 1 {
                groups.push(ComponentGroup {
                    id: format!("component:directory:{root}"),
                    member_ids,
                });
            }
        }

        for group in groups {
            let mut members: Vec<Project> = group
                .member_ids
                .iter()
                .filter_map(|id| originals.get(id.as_str()).map(|p| (*p).clone()))
                .collect();
            if members.is_empty() {
                continue;
            }
            members.sort_by(|a, b| {
                ecosystem_priority(&a.ecosystem)
                    .cmp(&ecosystem_priority(&b.ecosystem))
                    .then_with(|| a.id.cmp(&b.id))
            });
            for member in &members {
                aliases.insert(member.id.clone(), group.id.clone());
            }
            let primary = &members[0];
            let mut features = BTreeSet::new();
            for m in &members {
                for f in &m.features {
                    features.insert(f.clone());
                }
            }
            let category = classify_component(primary.external, &members);
            nodes.push(ComponentProject {
                id: group.id,
                name: primary.name.clone(),
                root: primary.root.clone(),
                kind: primary.kind.clone(),
                ecosystem: primary.ecosystem.clone(),
                manifest: primary.manifest.clone(),
                external: primary.external,
                targets: primary.targets.clone(),
                features: features.into_iter().collect(),
                members,
                category,
            });
        }

        for node in &graph.nodes {
            if !aliases.contains_key(&node.id) {
                aliases.insert(node.id.clone(), node.id.clone());
                let members = vec![node.clone()];
                let category = classify_component(node.external, &members);
                nodes.push(ComponentProject {
                    id: node.id.clone(),
                    name: node.name.clone(),
                    root: node.root.clone(),
                    kind: node.kind.clone(),
                    ecosystem: node.ecosystem.clone(),
                    manifest: node.manifest.clone(),
                    external: node.external,
                    targets: node.targets.clone(),
                    features: node.features.clone(),
                    members,
                    category,
                });
            }
        }
        nodes.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));

        let mut conn_map: BTreeMap<(String, String), (Edge, BTreeSet<String>)> = BTreeMap::new();
        for edge in &graph.edges {
            let Some(src) = aliases.get(&edge.source) else {
                continue;
            };
            let Some(dst) = aliases.get(&edge.target) else {
                continue;
            };
            if src == dst {
                continue;
            }
            let key = (src.clone(), dst.clone());
            let origin = format!("{:?} · {:?} · {}", edge.kind, edge.evidence, edge.origin)
                .to_ascii_lowercase();
            conn_map
                .entry(key)
                .and_modify(|(existing, origins)| {
                    origins.insert(origin.clone());
                    if matches!(edge.evidence, Evidence::Observed)
                        || (matches!(edge.evidence, Evidence::Declared)
                            && matches!(existing.evidence, Evidence::Candidate))
                    {
                        existing.evidence = edge.evidence.clone();
                    }
                })
                .or_insert_with(|| {
                    let mut origins = BTreeSet::new();
                    origins.insert(origin);
                    let mut cloned = edge.clone();
                    cloned.source = src.clone();
                    cloned.target = dst.clone();
                    (cloned, origins)
                });
        }
        let edges = conn_map
            .into_values()
            .map(|(mut edge, origins)| {
                edge.origin = origins.into_iter().collect::<Vec<_>>().join("\n");
                edge
            })
            .collect();

        Self {
            nodes,
            edges,
            sources: graph.sources.clone(),
        }
    }

    /// Filters components and caps output at [`MAX_GRAPH_NODES`].
    #[must_use]
    pub fn apply_filter(&self, filter: &GraphFilter) -> FilteredGraph {
        let query = filter.query.trim().to_ascii_lowercase();
        let matching: Vec<ComponentProject> = self
            .nodes
            .iter()
            .filter(|node| {
                if !filter.include_vendors && node.external {
                    return false;
                }
                match filter.scope {
                    GraphScope::All => {}
                    GraphScope::LocalOnly if node.external => return false,
                    GraphScope::ExternalOnly if !node.external => return false,
                    _ => {}
                }
                if filter.hidden_categories.contains(&node.category) {
                    return false;
                }
                if let Some(eco) = &filter.ecosystem
                    && !node.ecosystems().iter().any(|e| e == eco)
                {
                    return false;
                }
                if !query.is_empty() {
                    let haystack = format!(
                        "{} {} {} {}",
                        node.name,
                        node.root,
                        node.ecosystem,
                        node.category.label()
                    )
                    .to_ascii_lowercase();
                    if !haystack.contains(&query) {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        let total_matching = matching.len();
        let truncated = total_matching > MAX_GRAPH_NODES;
        let nodes: Vec<ComponentProject> = matching.into_iter().take(MAX_GRAPH_NODES).collect();
        let retained_ids: HashSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
        let edges = self
            .edges
            .iter()
            .filter(|e| {
                retained_ids.contains(e.source.as_str()) && retained_ids.contains(e.target.as_str())
            })
            .cloned()
            .collect();

        FilteredGraph {
            nodes,
            edges,
            total_matching,
            truncated,
        }
    }
}

#[cfg(test)]
mod tests {
    use worklens_core::{ComponentGroup, Edge, Evidence, Graph, Project, RelationKind};

    use super::{ComponentCategory, ComponentGraph, GraphFilter, MAX_GRAPH_NODES};

    fn mk_project(id: &str, root: &str, eco: &str, external: bool) -> Project {
        Project {
            id: id.to_owned(),
            name: id.to_owned(),
            root: root.to_owned(),
            kind: "lib".to_owned(),
            ecosystem: eco.to_owned(),
            manifest: format!("{root}/Cargo.toml"),
            external,
            targets: vec![],
            features: vec![],
        }
    }

    #[test]
    fn groups_same_directory_deduplicates_edges_and_caps_at_300() {
        let mut nodes = vec![
            mk_project("nx:api", "apps/api", "nx", false),
            mk_project("cargo:api", "./apps/api", "cargo", false),
            mk_project("cargo:core", "crates/core", "cargo", false),
            mk_project("vendor:serde", "vendor/serde", "cargo", true),
        ];
        for i in 0..310 {
            nodes.push(mk_project(
                &format!("extra:{i}"),
                &format!("libs/p{i}"),
                "cargo",
                false,
            ));
        }
        let raw = Graph {
            nodes,
            edges: vec![
                Edge {
                    source: "nx:api".to_owned(),
                    target: "cargo:core".to_owned(),
                    kind: RelationKind::ProjectDependency,
                    evidence: Evidence::Declared,
                    origin: "nx".to_owned(),
                },
                Edge {
                    source: "cargo:api".to_owned(),
                    target: "cargo:core".to_owned(),
                    kind: RelationKind::ProjectDependency,
                    evidence: Evidence::Observed,
                    origin: "cargo".to_owned(),
                },
            ],
            sources: vec![],
            components: vec![ComponentGroup {
                id: "comp:api".to_owned(),
                member_ids: vec!["nx:api".to_owned(), "cargo:api".to_owned()],
            }],
        };

        let cg = ComponentGraph::from_graph(&raw);
        let api = cg
            .nodes
            .iter()
            .find(|n| n.id == "comp:api")
            .expect("api group");
        assert_eq!(api.category, ComponentCategory::Service);
        assert_eq!(cg.edges.len(), 1);
        assert!(matches!(cg.edges[0].evidence, Evidence::Observed));

        let filtered = cg.apply_filter(&GraphFilter::default());
        assert_eq!(filtered.nodes.len(), MAX_GRAPH_NODES);
        assert!(filtered.truncated);
    }
}
