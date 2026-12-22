//! Deterministic branch lane and parent-route assignment for Git Commit Graph rendering.

use std::collections::HashMap;

use crate::theme::RgbaColor;
use worklens_core::{Branch, Commit, Tag};

pub const LANE_PALETTE: [RgbaColor; 10] = [
    RgbaColor::rgb(0x3b, 0x82, 0xf6),
    RgbaColor::rgb(0x10, 0xb9, 0x81),
    RgbaColor::rgb(0x8b, 0x5c, 0xf6),
    RgbaColor::rgb(0xf5, 0x9e, 0x0b),
    RgbaColor::rgb(0xec, 0x48, 0x99),
    RgbaColor::rgb(0x06, 0xb6, 0xd4),
    RgbaColor::rgb(0xf9, 0x73, 0x16),
    RgbaColor::rgb(0xa8, 0x55, 0xf7),
    RgbaColor::rgb(0x14, 0xb8, 0xa6),
    RgbaColor::rgb(0x63, 0x66, 0xf1),
];

#[derive(Clone, Debug)]
pub struct GitGraphRoute {
    pub from_lane: usize,
    pub to_lane: usize,
    pub from_row: usize,
    pub to_row: usize,
    pub color_index: usize,
}

#[derive(Clone, Debug)]
pub struct GitGraphNode {
    pub commit: Commit,
    pub row_index: usize,
    pub lane: usize,
    pub color_index: usize,
    pub is_merge: bool,
    pub is_head: bool,
    pub branches: Vec<Branch>,
    pub tags: Vec<Tag>,
    pub routes: Vec<GitGraphRoute>,
}

#[derive(Clone, Debug, Default)]
pub struct GitGraphLayout {
    pub nodes: Vec<GitGraphNode>,
    pub max_lanes: usize,
}

/// Computes lane coordinates and parent bezier routes matching `git-graph-layout.ts`.
#[must_use]
pub fn compute_git_graph_layout(
    commits: &[Commit],
    head_sha: Option<&str>,
    branches: &[Branch],
    tags: &[Tag],
) -> GitGraphLayout {
    if commits.is_empty() {
        return GitGraphLayout::default();
    }

    let indices: HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.sha.as_str(), i))
        .collect();

    let mut branch_map: HashMap<&str, Vec<Branch>> = HashMap::new();
    for b in branches {
        branch_map
            .entry(b.head.as_str())
            .or_default()
            .push(b.clone());
    }
    let mut tag_map: HashMap<&str, Vec<Tag>> = HashMap::new();
    for t in tags {
        tag_map
            .entry(t.commit.as_str())
            .or_default()
            .push(t.clone());
    }

    let mut active_lanes: Vec<Option<String>> = Vec::new();
    let mut nodes = Vec::with_capacity(commits.len());
    let mut max_lanes = 1_usize;

    for (row_index, commit) in commits.iter().enumerate() {
        let mut lane = active_lanes
            .iter()
            .position(|slot| slot.as_deref() == Some(commit.sha.as_str()));
        if lane.is_none() {
            if let Some(empty) = active_lanes.iter().position(Option::is_none) {
                lane = Some(empty);
            } else {
                active_lanes.push(None);
                lane = Some(active_lanes.len() - 1);
            }
        }
        let lane = lane.expect("assigned lane");
        active_lanes[lane] = None;
        let color_index = lane % LANE_PALETTE.len();
        let mut routes = Vec::new();

        for (parent_idx, parent_sha) in commit.parents.iter().enumerate() {
            let Some(&parent_row) = indices.get(parent_sha.as_str()) else {
                continue;
            };
            let existing = active_lanes
                .iter()
                .position(|slot| slot.as_deref() == Some(parent_sha.as_str()));
            let parent_lane = if let Some(found) = existing {
                found
            } else if parent_idx == 0 && active_lanes[lane].is_none() {
                active_lanes[lane] = Some(parent_sha.clone());
                lane
            } else if let Some(empty) = active_lanes.iter().position(Option::is_none) {
                active_lanes[empty] = Some(parent_sha.clone());
                empty
            } else {
                active_lanes.push(Some(parent_sha.clone()));
                active_lanes.len() - 1
            };

            routes.push(GitGraphRoute {
                from_lane: lane,
                to_lane: parent_lane,
                from_row: row_index,
                to_row: parent_row,
                color_index: parent_lane % LANE_PALETTE.len(),
            });
        }

        max_lanes = max_lanes.max(active_lanes.len()).max(lane + 1);
        nodes.push(GitGraphNode {
            commit: commit.clone(),
            row_index,
            lane,
            color_index,
            is_merge: commit.parents.len() > 1,
            is_head: head_sha == Some(commit.sha.as_str()),
            branches: branch_map.remove(commit.sha.as_str()).unwrap_or_default(),
            tags: tag_map.remove(commit.sha.as_str()).unwrap_or_default(),
            routes,
        });
    }

    GitGraphLayout { nodes, max_lanes }
}

#[cfg(test)]
mod tests {
    use worklens_core::{Branch, Commit};

    use super::compute_git_graph_layout;

    fn mk_commit(sha: &str, parents: Vec<&str>) -> Commit {
        Commit {
            sha: sha.to_owned(),
            parents: parents.into_iter().map(ToOwned::to_owned).collect(),
            author: "Dev".to_owned(),
            author_email: "dev@worklens.dev".to_owned(),
            date: "2026-11-25".to_owned(),
            subject: sha.to_owned(),
            body: String::new(),
            signature_status: None,
            signer: None,
        }
    }

    #[test]
    fn assigns_lanes_for_branch_and_merge_commits() {
        let commits = vec![
            mk_commit("c3", vec!["c2", "c1b"]),
            mk_commit("c2", vec!["c1"]),
            mk_commit("c1b", vec!["c1"]),
            mk_commit("c1", vec![]),
        ];
        let branches = vec![Branch {
            name: "main".to_owned(),
            head: "c3".to_owned(),
            upstream: None,
            tracking: String::new(),
        }];
        let layout = compute_git_graph_layout(&commits, Some("c3"), &branches, &[]);
        assert_eq!(layout.nodes.len(), 4);
        assert!(layout.nodes[0].is_head);
        assert!(layout.nodes[0].is_merge);
        assert!(layout.max_lanes >= 2);
    }
}
