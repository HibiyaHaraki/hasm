//! SEQ-03 graph layout command. Rendering remains owned by the React Three.js adapter.

use crate::hasm::definitions::{Experience, Fact};
use crate::hasm::service;
use crate::hasm::types::{LayoutFilterRequest, Line3dGeometry, ModelDatabase, Node3dGeometry, RenderPayload, TestWorkspaceFixture};
use log::info;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Runtime};

/// [REQ-03-RULE-022][REQ-03-RULE-001][REQ-03-RULE-002][REQ-03-RULE-006][REQ-03-RULE-007][REQ-03-RULE-012]
/// [REQ-03-FUNC-105][REQ-03-FUNC-303][REQ-03-FUNC-306] Computes the 3D timeline layout
/// (branch positions, chronological Z coordinates, curved connectors, LINK segments)
/// while emitting `visualizer-layout-progress` events; empty models reject with
/// `ERR_NO_ACTIVE_MODEL`.
#[tauri::command]
pub fn compute_visualizer_layout<R: Runtime>(
    app: AppHandle<R>,
    model: ModelDatabase,
    filter: LayoutFilterRequest,
) -> Result<RenderPayload, String> {
    if model.people.is_empty() && model.experiences.is_empty() && model.facts.is_empty() && model.links.is_empty() {
        return Err("ERR_NO_ACTIVE_MODEL".to_string());
    }

    emit_progress(&app, 0, 4, "Positioning EXPERIENCE branches")?;
    for fact in &model.facts { fact.verify_interval()?; }
    let payload = calculate_layout(&model, &filter);
    emit_progress(&app, 4, 4, "3D layout ready")?;
    info!("[SEQ-MD-03][LAYOUT] graph layout calculated");
    Ok(payload)
}

fn calculate_layout(model: &ModelDatabase, filter: &LayoutFilterRequest) -> RenderPayload {
    let z_step = z_step(&filter.time_scale_mode, filter.z_scale_factor);
    let mut nodes = Vec::new();
    let mut lines = Vec::new();
    // Built once and shared: every lookup below used to be a linear scan of the whole
    // experience list, which is quadratic on large HASM packages.
    let experience_by_id = index_experiences(model);
    let branch_positions = calculate_branch_positions(model, &experience_by_id);
    let mut experience_fact_zs: HashMap<_, Vec<f32>> = HashMap::new();
    let person_name_by_id: HashMap<_, _> = model.people.iter().map(|person| (person.person_id, person.person_name.clone())).collect();
    let owner_ids_by_experience = collect_experience_owners(model, &experience_by_id);
    let linked_entity_ids = collect_linked_entity_ids(model);
    let mut direct_fact_positions = HashMap::new();

    for experience in &model.experiences {
        let [x, y] = branch_positions.get(&experience.experience_id).copied().unwrap_or([0.0, 0.0]);
        let names = owner_ids_by_experience[&experience.experience_id]
            .iter().filter_map(|id| person_name_by_id.get(id).cloned()).collect::<Vec<_>>();
        let person_name = if names.is_empty() { None } else { Some(names.join(", ")) };
        nodes.push(Node3dGeometry {
            fact_endpoint: None,
            fact_time: None,
            id: experience.experience_id.to_string(),
            entity_type: "EXPERIENCE".to_string(),
            label: experience.experience_name.clone(),
            x,
            y,
            z: 0.0,
            person_name,
            is_direct_fact: None,
            parent_experience_ids: Some(experience.parent_experience_ids.iter().map(ToString::to_string).collect()),
            linked_entity_ids: Some(linked_entity_ids.get(&experience.experience_id).cloned().unwrap_or_default()),
        });
    }

    let mut facts = model.facts.iter().collect::<Vec<_>>();
    facts.sort_by(|left, right| left.occurred_at.cmp(&right.occurred_at).then_with(|| left.fact_id.cmp(&right.fact_id)));
    let earliest_time = facts.first().and_then(|fact| time_key(&fact.occurred_at)).unwrap_or(0);
    let mut events = Vec::new();
    let has_intervals = facts.iter().any(|fact| Fact::timestamp(&fact.end_time)
        .zip(Fact::timestamp(&fact.occurred_at)).is_some_and(|(end, start)| end > start));
    if has_intervals {
        for fact in &facts {
            let start = Fact::timestamp(&fact.occurred_at).unwrap_or(0);
            events.push((start, fact.fact_id, false));
            if let Some(end) = Fact::timestamp(&fact.end_time).filter(|end| *end > start) {
                events.push((end, fact.fact_id, true));
            }
        }
        events.sort();
    }
    let event_zs: HashMap<_, _> = events.iter().enumerate().map(|(index, (time, id, end))| {
        let days = (*time - events[0].0) as f64 / 86_400_000.0;
        let z = match filter.time_scale_mode.as_str() {
            "SequentialIndex" => (index + 1) as f32 * z_step,
            "Logarithmic" => (1.0 + days.ln_1p() / std::f64::consts::LN_10) as f32 * z_step,
            _ => (1.0 + days / 30.0) as f32 * z_step,
        };
        ((*id, *end), z)
    }).collect();
    for (index, fact) in facts.iter().enumerate() {
        let z = event_zs.get(&(fact.fact_id, false)).copied().unwrap_or_else(||
            fact_z(&filter.time_scale_mode, index, time_key(&fact.occurred_at).unwrap_or(earliest_time), earliest_time, z_step));
        let end_z = event_zs.get(&(fact.fact_id, true)).copied();
        let link_experience = fact.experience_ids.iter().find(|id| branch_positions.contains_key(*id));
        let mut reflected_experiences = HashSet::new();
        for experience_id in &fact.experience_ids {
            collect_experience_and_ancestors(*experience_id, &experience_by_id, &mut reflected_experiences);
        }
        for experience_id in reflected_experiences {
            if let Some([x, y]) = branch_positions.get(&experience_id).copied() {
                let is_direct_fact = fact.experience_ids.contains(&experience_id);
                if link_experience == Some(&experience_id) {
                    direct_fact_positions.entry(fact.fact_id).or_insert_with(|| {
                        let mut positions = vec![[x, y, z]];
                        if let Some(end) = end_z { positions.push([x, y, end]); }
                        positions
                    });
                }
                if let Some(end) = end_z {
                    lines.push(Line3dGeometry { id: fact.fact_id.to_string(), line_type: "FACT_INTERVAL".into(),
                        from: [x, y, z], to: [x, y, end], from_id: None, to_id: None, control_points: None });
                }
                let parent_experience_ids = experience_by_id
                    .get(&experience_id)
                    .map(|experience| experience.parent_experience_ids.iter().map(ToString::to_string).collect::<Vec<_>>());
                for (point_z, endpoint, time) in std::iter::once((z, end_z.map(|_| "start"), &fact.occurred_at))
                    .chain(end_z.map(|end| (end, Some("end"), &fact.end_time))) {
                    experience_fact_zs.entry(experience_id).or_default().push(point_z);
                    nodes.push(Node3dGeometry {
                        fact_endpoint: endpoint.map(String::from),
                        fact_time: Some(time.clone()),
                        id: fact.fact_id.to_string(),
                        entity_type: "FACT".to_string(),
                        label: fact.fact_name.clone(),
                        x,
                        y,
                        z: point_z,
                        person_name: None,
                        is_direct_fact: Some(is_direct_fact),
                        parent_experience_ids: parent_experience_ids.clone(),
                        linked_entity_ids: Some(linked_entity_ids.get(&fact.fact_id).cloned().unwrap_or_default()),
                    });
                }
            }
        }
    }

    for experience in &model.experiences {
        let [x, y] = branch_positions.get(&experience.experience_id).copied().unwrap_or([0.0, 0.0]);
        let Some(fact_zs) = experience_fact_zs.get(&experience.experience_id) else {
            continue;
        };
        let first_fact_z = fact_zs.iter().copied().reduce(f32::min).unwrap_or(z_step);
        let last_fact_z = fact_zs.iter().copied().reduce(f32::max).unwrap_or(first_fact_z);
        lines.push(Line3dGeometry { id: format!("branch-{}", experience.experience_id), line_type: "BRANCH".to_string(), from: [x, y, first_fact_z], to: [x, y, last_fact_z], from_id: None, to_id: None, control_points: None });
        for parent_id in &experience.parent_experience_ids {
            if let Some([parent_x, parent_y]) = branch_positions.get(parent_id) {
                let branch_control = midpoint_control([*parent_x, *parent_y, first_fact_z], [x, y, first_fact_z]);
                lines.push(Line3dGeometry { id: format!("branch-{parent_id}-{}", experience.experience_id), line_type: "BRANCH_OUT".to_string(), from: [*parent_x, *parent_y, first_fact_z], to: [x, y, first_fact_z], from_id: None, to_id: None, control_points: Some(vec![branch_control]) });
                let merge_control = midpoint_control([x, y, last_fact_z], [*parent_x, *parent_y, last_fact_z]);
                lines.push(Line3dGeometry { id: format!("merge-{}-{parent_id}", experience.experience_id), line_type: "BRANCH_MERGE".to_string(), from: [x, y, last_fact_z], to: [*parent_x, *parent_y, last_fact_z], from_id: None, to_id: None, control_points: Some(vec![merge_control]) });
            }
        }
    }

    let mut link_positions = direct_fact_positions;
    for (id, [x, y]) in &branch_positions {
        if experience_fact_zs.contains_key(id) {
            link_positions.insert(*id, vec![[*x, *y, 0.0]]);
        }
    }
    for link in &model.links {
        let mut seen = HashSet::new();
        let endpoints = link.related_ids.iter()
            .filter(|id| seen.insert(**id))
            .filter_map(|id| link_positions.get(id).map(|position| (id, position)))
            .collect::<Vec<_>>();
        for (index, (source_id, source)) in endpoints.iter().enumerate() {
            for (target_id, target) in &endpoints[index + 1..] {
                for source in *source {
                    for target in *target {
                        lines.push(Line3dGeometry {
                            id: link.link_id.to_string(),
                            line_type: "LINK".to_string(),
                            from: *source,
                            to: *target,
                            from_id: Some(source_id.to_string()),
                            to_id: Some(target_id.to_string()),
                            control_points: None,
                        });
                    }
                }
            }
        }
    }

    RenderPayload { nodes_3d: nodes, lines_3d: lines, warnings: Vec::new() }
}

fn collect_linked_entity_ids(model: &ModelDatabase) -> HashMap<uuid::Uuid, Vec<String>> {
    let mut linked_ids = HashMap::<uuid::Uuid, Vec<String>>::new();
    for link in &model.links {
        for entity_id in &link.related_ids {
            let related = linked_ids.entry(*entity_id).or_default();
            for related_id in link.related_ids.iter().filter(|related_id| *related_id != entity_id).map(ToString::to_string) {
                if !related.contains(&related_id) {
                    related.push(related_id);
                }
            }
        }
    }
    linked_ids
}

fn index_experiences(model: &ModelDatabase) -> HashMap<uuid::Uuid, &Experience> {
    model.experiences.iter().map(|experience| (experience.experience_id, experience)).collect()
}

fn collect_experience_owners(
    model: &ModelDatabase,
    experience_by_id: &HashMap<uuid::Uuid, &Experience>,
) -> HashMap<uuid::Uuid, Vec<uuid::Uuid>> {
    let mut remaining = HashMap::new();
    let mut children: HashMap<uuid::Uuid, Vec<uuid::Uuid>> = HashMap::new();
    let mut ready = VecDeque::new();
    for experience in &model.experiences {
        let mut count = 0;
        for parent in &experience.parent_experience_ids {
            if experience_by_id.contains_key(parent) {
                children.entry(*parent).or_default().push(experience.experience_id);
                count += 1;
            }
        }
        remaining.insert(experience.experience_id, count);
        if count == 0 { ready.push_back(experience.experience_id); }
    }
    let mut resolved: HashMap<uuid::Uuid, Vec<uuid::Uuid>> = HashMap::new();
    while let Some(id) = ready.pop_front() {
        let experience = experience_by_id[&id];
        let mut owners = Vec::new();
        let mut seen = HashSet::new();
        if !experience.person_id.is_nil() && seen.insert(experience.person_id) {
            owners.push(experience.person_id);
        }
        for parent in &experience.parent_experience_ids {
            if let Some(parent_owners) = resolved.get(parent) {
                for owner in parent_owners {
                    if seen.insert(*owner) { owners.push(*owner); }
                }
            }
        }
        resolved.insert(id, owners);
        for child in children.get(&id).into_iter().flatten() {
            let count = remaining.get_mut(child).expect("indexed EXPERIENCE child");
            *count -= 1;
            if *count == 0 { ready.push_back(*child); }
        }
    }
    // Cycles cannot be topologically resolved; visit each affected branch once per node.
    for experience in &model.experiences {
        if resolved.contains_key(&experience.experience_id) { continue; }
        let mut pending = vec![experience.experience_id];
        let mut visited = HashSet::new();
        let mut seen = HashSet::new();
        let mut owners = Vec::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id) { continue; }
            if let Some(ancestor) = experience_by_id.get(&id) {
                if !ancestor.person_id.is_nil() && seen.insert(ancestor.person_id) {
                    owners.push(ancestor.person_id);
                }
                pending.extend(ancestor.parent_experience_ids.iter().rev().copied());
            }
        }
        resolved.insert(experience.experience_id, owners);
    }
    resolved
}

fn calculate_branch_positions<'a>(
    model: &'a ModelDatabase,
    experience_by_id: &HashMap<uuid::Uuid, &'a Experience>,
) -> HashMap<uuid::Uuid, [f32; 2]> {
    const GENERATION_GAP: f32 = 6.0;
    const BASE_LANE_GAP: f64 = 4.0;
    const MIN_LANE_GAP: f64 = 2.0;
    const PARENT_BIAS: f64 = 4.0;
    const BARYCENTER_SWEEPS: usize = 6;
    let mut depths = HashMap::new();
    let mut experience_ids = model.experiences.iter()
        .map(|experience| experience.experience_id)
        .collect::<Vec<_>>();
    experience_ids.sort_unstable();
    for experience_id in &experience_ids {
        experience_depth(*experience_id, experience_by_id, &mut depths, &mut HashSet::new());
    }
    let (_, adjacency_by_id) = experience_relationship_graph(model);
    let experience_ids_set = experience_ids.iter().copied().collect::<HashSet<_>>();
    let parent_ids_by_id = model.experiences.iter().map(|experience| {
        let mut parents = experience.parent_experience_ids.iter()
            .filter(|parent_id| **parent_id != experience.experience_id && experience_ids_set.contains(parent_id))
            .copied()
            .collect::<Vec<_>>();
        parents.sort_unstable();
        parents.dedup();
        (experience.experience_id, parents)
    }).collect::<HashMap<_, _>>();
    let mut ordered_ids = experience_ids;
    ordered_ids.sort_by_key(|id| (depths.get(id).copied().unwrap_or(0), *id));
    let mut positions = HashMap::new();
    let mut layer_start = 0;
    while layer_start < ordered_ids.len() {
        let depth = depths.get(&ordered_ids[layer_start]).copied().unwrap_or(0);
        let mut layer_end = layer_start + 1;
        while layer_end < ordered_ids.len()
            && depths.get(&ordered_ids[layer_end]).copied().unwrap_or(0) == depth
        {
            layer_end += 1;
        }
        let mut layer_order = ordered_ids[layer_start..layer_end].to_vec();
        let parent_centers = layer_order.iter()
            .filter_map(|id| experience_parent_center(id, &parent_ids_by_id, &positions))
            .collect::<Vec<_>>();
        let layer_center = if parent_centers.is_empty() {
            0.0
        } else {
            parent_centers.iter().sum::<f64>() / parent_centers.len() as f64
        };
        layer_order.sort_by(|first_id, second_id| {
            experience_parent_center(first_id, &parent_ids_by_id, &positions).unwrap_or(layer_center)
                .partial_cmp(&experience_parent_center(second_id, &parent_ids_by_id, &positions).unwrap_or(layer_center))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first_id.cmp(second_id))
        });
        assign_uniform_experience_lanes(
            &layer_order, depth, layer_center, GENERATION_GAP, BASE_LANE_GAP, &mut positions,
        );

        for _ in 0..BARYCENTER_SWEEPS {
            let mut score_by_id = HashMap::new();
            for experience_id in &layer_order {
                let parent_ids = parent_ids_by_id.get(experience_id).cloned().unwrap_or_default();
                let parents = parent_ids.iter().copied().collect::<HashSet<_>>();
                let mut weighted_y = 0.0;
                let mut total_weight = 0.0;
                for parent_id in &parent_ids {
                    if let Some(position) = positions.get(parent_id) {
                        weighted_y += PARENT_BIAS * position[1] as f64;
                        total_weight += PARENT_BIAS;
                    }
                }
                let mut neighbors = adjacency_by_id.get(experience_id)
                    .map(|neighbors| neighbors.iter().map(|(id, weight)| (*id, *weight)).collect::<Vec<_>>())
                    .unwrap_or_default();
                neighbors.sort_unstable_by_key(|(id, _)| *id);
                for (neighbor_id, weight) in neighbors {
                    let Some(position) = positions.get(&neighbor_id) else { continue };
                    let parent_weight = if parents.contains(&neighbor_id) { PARENT_BIAS as usize } else { 0 };
                    let non_parent_weight = weight.saturating_sub(parent_weight) as f64;
                    weighted_y += non_parent_weight * position[1] as f64;
                    total_weight += non_parent_weight;
                }
                let score = if total_weight > 0.0 {
                    weighted_y / total_weight
                } else {
                    positions.get(experience_id).map(|position| position[1] as f64).unwrap_or(layer_center)
                };
                score_by_id.insert(*experience_id, score);
            }
            layer_order.sort_by(|first_id, second_id| {
                score_by_id.get(first_id).copied().unwrap_or(layer_center)
                    .partial_cmp(&score_by_id.get(second_id).copied().unwrap_or(layer_center))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| first_id.cmp(second_id))
            });
            assign_uniform_experience_lanes(
                &layer_order, depth, layer_center, GENERATION_GAP, BASE_LANE_GAP, &mut positions,
            );
        }

        let mut lane_offsets = vec![0.0];
        let mut lane_gaps = Vec::with_capacity(layer_order.len().saturating_sub(1));
        let mut total_extent = 0.0;
        for pair in layer_order.windows(2) {
            let weight = adjacency_by_id.get(&pair[0])
                .and_then(|neighbors| neighbors.get(&pair[1]))
                .copied()
                .unwrap_or(0);
            let gap = MIN_LANE_GAP
                + ((BASE_LANE_GAP - MIN_LANE_GAP) / (1.0 + (weight as f64).ln_1p()));
            lane_gaps.push(gap);
            total_extent += gap;
            lane_offsets.push(total_extent);
        }
        let mean_offset = lane_offsets.iter().sum::<f64>() / lane_offsets.len() as f64;
        let mut y = layer_center - mean_offset;
        for (index, experience_id) in layer_order.iter().enumerate() {
            positions.insert(*experience_id, [depth as f32 * GENERATION_GAP, y as f32]);
            y += lane_gaps.get(index).copied().unwrap_or(0.0);
        }
        layer_start = layer_end;
    }

    positions
}

fn experience_parent_center(
    experience_id: &uuid::Uuid,
    parent_ids_by_id: &HashMap<uuid::Uuid, Vec<uuid::Uuid>>,
    positions: &HashMap<uuid::Uuid, [f32; 2]>,
) -> Option<f64> {
    let parent_ys = parent_ids_by_id.get(experience_id)?
        .iter()
        .filter_map(|parent_id| positions.get(parent_id).map(|position| position[1] as f64))
        .collect::<Vec<_>>();
    if parent_ys.is_empty() {
        None
    } else {
        Some(parent_ys.iter().sum::<f64>() / parent_ys.len() as f64)
    }
}

fn assign_uniform_experience_lanes(
    order: &[uuid::Uuid],
    depth: usize,
    layer_center: f64,
    generation_gap: f32,
    lane_gap: f64,
    positions: &mut HashMap<uuid::Uuid, [f32; 2]>,
) {
    for (index, experience_id) in order.iter().enumerate() {
        let centered_index = index as f64 - (order.len().saturating_sub(1) as f64 / 2.0);
        let y = layer_center + centered_index * lane_gap;
        positions.insert(*experience_id, [depth as f32 * generation_gap, y as f32]);
    }
}

fn experience_depth(experience_id: uuid::Uuid, experience_by_id: &HashMap<uuid::Uuid, &Experience>, depths: &mut HashMap<uuid::Uuid, usize>, visiting: &mut HashSet<uuid::Uuid>) -> usize {
    if let Some(depth) = depths.get(&experience_id) {
        return *depth;
    }
    if !visiting.insert(experience_id) {
        return 0;
    }
    let mut parent_ids = experience_by_id.get(&experience_id)
        .map(|experience| experience.parent_experience_ids.iter()
            .filter(|parent_id| **parent_id != experience_id && experience_by_id.contains_key(parent_id))
            .copied()
            .collect::<Vec<_>>())
        .unwrap_or_default();
    parent_ids.sort_unstable();
    parent_ids.dedup();
    let depth = parent_ids.iter()
        .map(|parent_id| experience_depth(*parent_id, experience_by_id, depths, visiting) + 1)
        .max()
        .unwrap_or(0);
    visiting.remove(&experience_id);
    depths.insert(experience_id, depth);
    depth
}

fn experience_relationship_graph(model: &ModelDatabase) -> (
    HashMap<uuid::Uuid, usize>,
    HashMap<uuid::Uuid, HashMap<uuid::Uuid, usize>>,
) {
    const PARENT_CHILD_WEIGHT: usize = 4;
    const EXPERIENCE_LINK_WEIGHT: usize = 3;
    const FACT_RELATION_WEIGHT: usize = 1;
    let experience_ids = model.experiences.iter().map(|experience| experience.experience_id).collect::<HashSet<_>>();
    let fact_ids = model.facts.iter().map(|fact| fact.fact_id).collect::<HashSet<_>>();
    let mut relationship_counts = experience_ids.iter().map(|id| (*id, 0)).collect::<HashMap<_, _>>();
    let mut adjacency = experience_ids.iter().map(|id| (*id, HashMap::new())).collect::<HashMap<_, _>>();

    let mut parent_edges = HashSet::new();
    for experience in &model.experiences {
        for parent_id in &experience.parent_experience_ids {
            if *parent_id == experience.experience_id || !experience_ids.contains(parent_id) { continue; }
            let edge = if experience.experience_id < *parent_id {
                (experience.experience_id, *parent_id)
            } else {
                (*parent_id, experience.experience_id)
            };
            if parent_edges.insert(edge) {
                add_experience_relationship(
                    &mut relationship_counts, &mut adjacency,
                    experience.experience_id, *parent_id, PARENT_CHILD_WEIGHT,
                );
            }
        }
    }

    let mut experiences_by_fact = HashMap::new();
    for fact in &model.facts {
        if !fact_ids.contains(&fact.fact_id) { continue; }
        let owners = fact.experience_ids.iter()
            .filter(|id| experience_ids.contains(id))
            .copied()
            .collect::<HashSet<_>>();
        experiences_by_fact.insert(fact.fact_id, owners);
    }
    for owners in experiences_by_fact.values() {
        let mut owners = owners.iter().copied().collect::<Vec<_>>();
        owners.sort_unstable();
        for owner in &owners {
            *relationship_counts.entry(*owner).or_default() += 1;
        }
        for first in 0..owners.len() {
            for second in first + 1..owners.len() {
                add_experience_adjacency(&mut adjacency, owners[first], owners[second], FACT_RELATION_WEIGHT);
            }
        }
    }

    let mut link_edges = HashSet::new();
    for link in &model.links {
        let mut endpoints = link.related_ids.iter()
            .filter(|id| experience_ids.contains(id) || fact_ids.contains(id))
            .copied()
            .collect::<Vec<_>>();
        endpoints.sort_unstable();
        endpoints.dedup();
        for first in 0..endpoints.len() {
            for second in first + 1..endpoints.len() {
                let from_id = endpoints[first];
                let to_id = endpoints[second];
                let from_is_experience = experience_ids.contains(&from_id);
                let to_is_experience = experience_ids.contains(&to_id);
                if from_is_experience && to_is_experience {
                    if link_edges.insert((link.link_id, from_id, to_id)) {
                        add_experience_relationship(
                            &mut relationship_counts, &mut adjacency,
                            from_id, to_id, EXPERIENCE_LINK_WEIGHT,
                        );
                    }
                } else if !from_is_experience && !to_is_experience {
                    let mut owners = experiences_by_fact.get(&from_id).cloned().unwrap_or_default();
                    owners.extend(experiences_by_fact.get(&to_id).into_iter().flatten().copied());
                    if owners.is_empty() || !link_edges.insert((link.link_id, from_id, to_id)) { continue; }
                    let mut owners = owners.into_iter().collect::<Vec<_>>();
                    owners.sort_unstable();
                    for owner in &owners {
                        *relationship_counts.entry(*owner).or_default() += 1;
                    }
                    for first_owner in 0..owners.len() {
                        for second_owner in first_owner + 1..owners.len() {
                            add_experience_adjacency(
                                &mut adjacency, owners[first_owner], owners[second_owner], FACT_RELATION_WEIGHT,
                            );
                        }
                    }
                }
            }
        }
    }

    (relationship_counts, adjacency)
}

fn add_experience_relationship(
    relationship_counts: &mut HashMap<uuid::Uuid, usize>,
    adjacency: &mut HashMap<uuid::Uuid, HashMap<uuid::Uuid, usize>>,
    first_id: uuid::Uuid,
    second_id: uuid::Uuid,
    position_weight: usize,
) {
    if first_id == second_id { return; }
    *relationship_counts.entry(first_id).or_default() += 1;
    *relationship_counts.entry(second_id).or_default() += 1;
    add_experience_adjacency(adjacency, first_id, second_id, position_weight);
}

fn add_experience_adjacency(
    adjacency: &mut HashMap<uuid::Uuid, HashMap<uuid::Uuid, usize>>,
    first_id: uuid::Uuid,
    second_id: uuid::Uuid,
    position_weight: usize,
) {
    if first_id == second_id { return; }
    if let Some(neighbors) = adjacency.get_mut(&first_id) {
        *neighbors.entry(second_id).or_default() += position_weight;
    }
    if let Some(neighbors) = adjacency.get_mut(&second_id) {
        *neighbors.entry(first_id).or_default() += position_weight;
    }
}

fn collect_experience_and_ancestors(experience_id: uuid::Uuid, experience_by_id: &HashMap<uuid::Uuid, &Experience>, collected: &mut HashSet<uuid::Uuid>) {
    if !collected.insert(experience_id) {
        return;
    }
    if let Some(experience) = experience_by_id.get(&experience_id) {
        for parent_id in &experience.parent_experience_ids {
            collect_experience_and_ancestors(*parent_id, experience_by_id, collected);
        }
    }
}

fn midpoint_control(from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    [
        (from[0] + to[0]) / 2.0 - dy * 0.18,
        (from[1] + to[1]) / 2.0 + dx * 0.18,
        from[2],
    ]
}

fn time_key(value: &str) -> Option<i64> {
    let mut parts = value.split(|character: char| !character.is_ascii_digit());
    let year = parts.next()?.parse::<i64>().ok()?;
    let month = parts.next()?.parse::<i64>().ok()?;
    let day = parts.next()?.parse::<i64>().ok()?;
    Some(year * 372 + month * 31 + day)
}

fn fact_z(mode: &str, index: usize, time: i64, earliest_time: i64, z_step: f32) -> f32 {
    let delta = (time - earliest_time).max(0) as f32;
    match mode {
        "Logarithmic" => (delta + 1.0).log10().max(1.0) * z_step,
        "SequentialIndex" => (index as f32 + 1.0) * z_step,
        _ => (delta / 30.0).max(1.0) * z_step,
    }
}

fn z_step(mode: &str, scale: f32) -> f32 {
    let normalized_scale = scale.max(0.1);
    match mode {
        "Logarithmic" => 2.0 * normalized_scale,
        "SequentialIndex" => 3.0 * normalized_scale,
        _ => 4.0 * normalized_scale,
    }
}

fn emit_progress<R: Runtime>(app: &AppHandle<R>, current: usize, total: usize, message: &str) -> Result<(), String> {
    app.emit("visualizer-layout-progress", serde_json::json!({
        "current": current,
        "total": total,
        "percentage": current as f32 / total as f32 * 100.0,
        "message": message,
    })).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasm::definitions::{Experience, Fact, Link};
    use uuid::Uuid;

    #[test]
    fn calculates_commit_graph_geometry_for_each_scale_mode() {
        let experience_id = Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap();
        let fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap();
        let model = ModelDatabase {
            people: vec![],
            experiences: vec![Experience { link: Vec::new(), experience_id, person_id: Uuid::nil(), experience_name: "Research".to_string(), experience_description_path: "EXPERIENCE/x/main.md".to_string(), parent_experience_ids: vec![], link_ids: vec![], markdown: String::new(), markdown_path: String::new() }],
            facts: vec![Fact { end_time: String::new(), link: Vec::new(), fact_id, fact_name: "Publication".to_string(), occurred_at: "2026-01-15".to_string(), fact_description_path: "FACT/x/main.md".to_string(), experience_ids: vec![experience_id], person_ids: vec![], link_ids: vec![], markdown: String::new(), markdown_path: String::new() }],
            links: vec![],
        };
        let linear = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "Linear".to_string(), z_scale_factor: 1.0 });
        let logarithmic = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "Logarithmic".to_string(), z_scale_factor: 1.0 });
        let sequential = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        assert_eq!(linear.nodes_3d.len(), 2);
        assert_eq!(linear.nodes_3d[1].z, 4.0);
        assert_eq!(logarithmic.nodes_3d[1].z, 2.0);
        assert_eq!(sequential.nodes_3d[1].z, 3.0);
        for (baseline, mode) in [(&linear, "Linear"), (&logarithmic, "Logarithmic"), (&sequential, "SequentialIndex")] {
            for scale in [0.5, 2.0] {
                let scaled = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: mode.to_string(), z_scale_factor: scale });
                assert_eq!(scaled.nodes_3d[1].z, baseline.nodes_3d[1].z * scale);
                assert_eq!(scaled.lines_3d[0].from[2], baseline.lines_3d[0].from[2] * scale);
                assert_eq!(scaled.lines_3d[0].to[2], baseline.lines_3d[0].to[2] * scale);
            }
        }
    }

    #[test]
    fn sorts_facts_by_time_and_connects_parent_branches_to_children() {
        let parent_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let child_id = Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap();
        let early_id = Uuid::parse_str("33333333-3333-3333-3333-333333333331").unwrap();
        let late_id = Uuid::parse_str("33333333-3333-3333-3333-333333333332").unwrap();
        let model = ModelDatabase {
            people: vec![],
            experiences: vec![experience(parent_id, "Root", vec![]), experience(child_id, "Child", vec![parent_id])],
            facts: vec![fact(late_id, "Late", "2025-01-15", child_id), fact(early_id, "Early", "2023-01-15", parent_id)],
            links: vec![],
        };
        let payload = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        let early = payload.nodes_3d.iter().find(|node| node.id == early_id.to_string()).unwrap();
        let late = payload.nodes_3d.iter().find(|node| node.id == late_id.to_string()).unwrap();
        assert!(early.z < late.z);
        assert!(payload.lines_3d.iter().any(|line| line.line_type == "BRANCH_OUT" && line.control_points.is_some()));
        assert!(payload.lines_3d.iter().any(|line| line.line_type == "BRANCH_MERGE" && line.control_points.is_some()));
        assert_eq!(payload.nodes_3d.iter().filter(|node| node.id == late_id.to_string()).count(), 2);
        let parent_branch = payload.lines_3d.iter().find(|line| line.id == format!("branch-{parent_id}")).unwrap();
        let child_branch = payload.lines_3d.iter().find(|line| line.id == format!("branch-{child_id}")).unwrap();
        assert_eq!(parent_branch.from[2], early.z);
        assert_eq!(parent_branch.to[2], late.z);
        assert_eq!(child_branch.from[2], late.z);
        assert_eq!(child_branch.to[2], late.z);
    }

    #[test]
    fn places_linked_experiences_near_each_other_within_their_generation() {
        let root_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let first_child_id = Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap();
        let second_child_id = Uuid::parse_str("22222222-2222-2222-2222-222222222223").unwrap();
        let grandchild_id = Uuid::parse_str("22222222-2222-2222-2222-222222222224").unwrap();
        let unrelated_child_id = Uuid::parse_str("22222222-2222-2222-2222-222222222225").unwrap();
        let mut experience_link = link("Related experiences", vec![first_child_id, second_child_id]);
        experience_link.link_id = Uuid::from_u128(1);
        let model = ModelDatabase {
            people: vec![],
            experiences: vec![
                experience(root_id, "Root", vec![]),
                experience(first_child_id, "First child", vec![root_id]),
                experience(second_child_id, "Second child", vec![root_id]),
                experience(grandchild_id, "Grandchild", vec![first_child_id]),
                experience(unrelated_child_id, "Unrelated child", vec![root_id]),
            ],
            facts: vec![],
            links: vec![experience_link],
        };

        let single_link_positions = calculate_branch_positions(&model, &index_experiences(&model));
        let single_link_distance = (single_link_positions[&first_child_id][1]
            - single_link_positions[&second_child_id][1]).abs();
        let mut strongly_linked_model = model;
        let mut additional_link = link("Second relationship", vec![first_child_id, second_child_id]);
        additional_link.link_id = Uuid::from_u128(2);
        strongly_linked_model.links.push(additional_link);
        let positions = calculate_branch_positions(&strongly_linked_model, &index_experiences(&strongly_linked_model));
        assert_eq!(positions[&root_id][0], 0.0);
        assert_eq!(positions[&first_child_id][0], 6.0);
        assert_eq!(positions[&second_child_id][0], 6.0);
        assert_eq!(positions[&unrelated_child_id][0], 6.0);
        assert_eq!(positions[&grandchild_id][0], 12.0);
        assert_ne!(positions[&first_child_id][1], positions[&second_child_id][1]);
        assert!(
            (positions[&first_child_id][1] - positions[&second_child_id][1]).abs()
                < (positions[&first_child_id][1] - positions[&unrelated_child_id][1]).abs()
        );
        assert!(
            (positions[&first_child_id][1] - positions[&second_child_id][1]).abs()
                < single_link_distance
        );
        let child_center = [
            first_child_id, second_child_id, unrelated_child_id,
        ].iter().map(|id| positions[id][1]).sum::<f32>() / 3.0;
        assert!(child_center.abs() < 1e-5);
    }

    #[test]
    fn marks_direct_facts_and_emits_all_supported_link_pairs() {
        let parent_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let child_id = Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap();
        let first_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333331").unwrap();
        let second_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333332").unwrap();
        let mut model = ModelDatabase {
            people: vec![],
            experiences: vec![experience(parent_id, "Parent", vec![]), experience(child_id, "Child", vec![parent_id])],
            facts: vec![fact(first_fact_id, "First", "2024-01-01", child_id), fact(second_fact_id, "Second", "2024-02-01", parent_id)],
            links: vec![
                link("FACT link", vec![first_fact_id, second_fact_id]),
                link("EXPERIENCE link", vec![first_fact_id, parent_id]),
                link("Multi endpoint", vec![Uuid::nil(), first_fact_id, child_id, second_fact_id, parent_id, first_fact_id]),
                link("PERSON only", vec![Uuid::nil()]),
                link("PERSON and FACT", vec![Uuid::nil(), first_fact_id]),
            ],
        };
        for (index, link) in model.links.iter_mut().enumerate() {
            link.link_id = Uuid::from_u128(index as u128 + 1);
        }

        let payload = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        let first_fact_nodes = payload.nodes_3d.iter().filter(|node| node.id == first_fact_id.to_string()).collect::<Vec<_>>();
        assert!(first_fact_nodes.iter().any(|node| node.is_direct_fact == Some(true)));
        assert!(first_fact_nodes.iter().any(|node| node.is_direct_fact == Some(false)));
        assert_eq!(payload.lines_3d.iter().filter(|line| line.line_type == "LINK").count(), 8);
        let multi_id = model.links[2].link_id.to_string();
        let multi_lines = payload.lines_3d.iter().filter(|line| line.id == multi_id).collect::<Vec<_>>();
        assert_eq!(multi_lines.len(), 6);
        let pairs = multi_lines.iter().map(|line| (line.from_id.clone(), line.to_id.clone())).collect::<HashSet<_>>();
        assert_eq!(pairs.len(), 6);
        for line in multi_lines {
            for (id, position) in [(&line.from_id, line.from), (&line.to_id, line.to)] {
                let node = payload.nodes_3d.iter().find(|node| Some(&node.id) == id.as_ref()
                    && (node.entity_type == "EXPERIENCE" || node.is_direct_fact == Some(true))).unwrap();
                assert_eq!(position, [node.x, node.y, node.z]);
            }
        }
        let fact_link = payload.lines_3d.iter().find(|line| line.line_type == "LINK").unwrap();
        let first_fact_node_id = first_fact_id.to_string();
        let second_fact_node_id = second_fact_id.to_string();
        assert_eq!(fact_link.from_id.as_deref(), Some(first_fact_node_id.as_str()));
        assert_eq!(fact_link.to_id.as_deref(), Some(second_fact_node_id.as_str()));
        let serialized_link = serde_json::to_value(fact_link).unwrap();
        assert_eq!(serialized_link["fromId"].as_str(), Some(first_fact_node_id.as_str()));
        assert_eq!(serialized_link["toId"].as_str(), Some(second_fact_node_id.as_str()));
        assert!(first_fact_nodes[0].linked_entity_ids.as_ref().unwrap().contains(&second_fact_id.to_string()));
    }

    #[test]
    fn creates_a_populated_test_workspace_fixture() {
        let fixture = create_test_workspace_fixture().unwrap();
        assert_eq!(fixture.model.experiences.len(), 3);
        assert_eq!(fixture.model.facts.len(), 5);
        assert!(PathBuf::from(&fixture.path).join("hasm.db").is_file());
        assert!(PathBuf::from(&fixture.path).join("FACT/33333333-3333-3333-3333-333333333335/main.md").is_file());
        fs::remove_dir_all(fixture.path).unwrap();
    }

    #[test]
    fn attaches_owning_person_name_to_experience_nodes_and_skips_person_lines() {
        let person_id = Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
        let experience_id = Uuid::parse_str("22222222-2222-2222-2222-222222222225").unwrap();
        let model = ModelDatabase {
            people: vec![crate::hasm::definitions::Person { link: Vec::new(), person_id, person_name: "Ada".to_string(), person_description_path: String::new(), birthday: String::new(), die: String::new(), link_ids: vec![], markdown: String::new(), markdown_path: String::new() }],
            experiences: vec![crate::hasm::definitions::Experience { link: Vec::new(), experience_id, person_id, experience_name: "Life stream".to_string(), experience_description_path: String::new(), parent_experience_ids: vec![], link_ids: vec![], markdown: String::new(), markdown_path: String::new() }],
            facts: vec![],
            links: vec![],
        };
        let payload = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        let experience_node = payload.nodes_3d.iter().find(|node| node.id == experience_id.to_string()).unwrap();
        assert_eq!(experience_node.person_name.as_deref(), Some("Ada"));
        assert!(!payload.nodes_3d.iter().any(|node| node.entity_type == "PERSON"));
        assert!(!payload.lines_3d.iter().any(|line| line.line_type == "PERSON_LIFELINE" || line.line_type == "PERSON_EXPERIENCE_BRANCH"));
    }

    /// TC-03-RUST-008 [REQ-03-RULE-002][REQ-03-RULE-006][REQ-03-FUNC-204] Negative: an
    /// unknown TimeScaleMode and malformed `occurred_at` strings fall back deterministically
    /// (Linear step, earliest-time substitution) instead of panicking or reordering FACTs.
    #[test]
    fn falls_back_for_unknown_mode_and_malformed_timestamps() {
        let experience_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let empty_date_id = Uuid::parse_str("33333333-3333-3333-3333-333333333331").unwrap();
        let valid_date_id = Uuid::parse_str("33333333-3333-3333-3333-333333333332").unwrap();
        let junk_date_id = Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap();
        let model = ModelDatabase {
            people: vec![],
            experiences: vec![experience(experience_id, "Lane", vec![])],
            facts: vec![
                fact(empty_date_id, "Empty", "", experience_id),
                fact(valid_date_id, "Valid", "2026-01-10", experience_id),
                fact(junk_date_id, "Junk", "junk", experience_id),
            ],
            links: vec![],
        };
        let bogus = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "Bogus".to_string(), z_scale_factor: 1.0 });
        let z_of = |payload: &RenderPayload, id: Uuid| payload.nodes_3d.iter().find(|node| node.id == id.to_string()).unwrap().z;
        for node in &bogus.nodes_3d {
            assert!(node.z.is_finite());
        }
        // Unknown mode falls back to the Linear formula; unparseable timestamps fall back
        // to the earliest time, so both land on the minimum Linear step (1.0 * 4.0).
        assert_eq!(z_of(&bogus, empty_date_id), 4.0);
        assert_eq!(z_of(&bogus, junk_date_id), 4.0);
        assert!(z_of(&bogus, valid_date_id) > 4.0);
        // SequentialIndex keeps the deterministic string sort order despite the bad data.
        let sequential = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        assert_eq!(z_of(&sequential, empty_date_id), 3.0);
        assert_eq!(z_of(&sequential, valid_date_id), 6.0);
        assert_eq!(z_of(&sequential, junk_date_id), 9.0);
    }

    /// TC-03-RUST-009 [REQ-03-RULE-003][REQ-03-RULE-007][REQ-03-FUNC-303] Negative: cyclic
    /// parent relationships and dangling parent IDs terminate instead of hanging the worker,
    /// a FACT-less EXPERIENCE renders no trunk, and no connector references a missing parent.
    #[test]
    fn survives_cyclic_and_missing_parent_references() {
        let first_cyclic_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let second_cyclic_id = Uuid::parse_str("22222222-2222-2222-2222-222222222222").unwrap();
        let orphan_parent_id = Uuid::parse_str("22222222-2222-2222-2222-222222222223").unwrap();
        let factless_id = Uuid::parse_str("22222222-2222-2222-2222-222222222224").unwrap();
        let missing_id = Uuid::parse_str("99999999-9999-9999-9999-999999999999").unwrap();
        let first_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333331").unwrap();
        let second_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333332").unwrap();
        let model = ModelDatabase {
            people: vec![],
            experiences: vec![
                experience(first_cyclic_id, "First cyclic", vec![second_cyclic_id]),
                experience(second_cyclic_id, "Second cyclic", vec![first_cyclic_id]),
                experience(orphan_parent_id, "Orphan parent", vec![missing_id]),
                experience(factless_id, "No facts", vec![]),
            ],
            facts: vec![
                fact(first_fact_id, "First", "2026-01-01", first_cyclic_id),
                fact(second_fact_id, "Second", "2026-01-02", orphan_parent_id),
            ],
            links: vec![],
        };
        // Completing at all proves the cyclic ancestor walk terminates (non-blocking worker).
        let payload = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        assert!(payload.nodes_3d.iter()
            .filter(|node| node.entity_type == "EXPERIENCE")
            .all(|node| node.x.is_finite() && node.y.is_finite()));
        assert!(!payload.lines_3d.iter().any(|line| line.id == format!("branch-{factless_id}")));
        assert!(!payload.lines_3d.iter().any(|line| line.id.contains(&missing_id.to_string())));
        // The cycle reflects the FACT onto both cyclic EXPERIENCEs exactly once each.
        assert_eq!(payload.nodes_3d.iter().filter(|node| node.id == first_fact_id.to_string()).count(), 2);
        assert_eq!(payload.nodes_3d.iter().filter(|node| node.id == second_fact_id.to_string()).count(), 1);
    }

    /// TC-03-RUST-010 [REQ-03-RULE-012][REQ-03-FUNC-306] Negative: LINKs whose related IDs
    /// are only PERSONs, missing entities, or duplicates emit zero segments, while an
    /// eligible pair in the same model still renders; unlinked FACTs carry empty metadata.
    #[test]
    fn emits_no_link_segments_for_person_missing_or_duplicate_endpoints() {
        let experience_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let person_id = Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
        let missing_id = Uuid::parse_str("99999999-9999-9999-9999-999999999999").unwrap();
        let first_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333331").unwrap();
        let second_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333332").unwrap();
        let unlinked_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap();
        let mut model = ModelDatabase {
            people: vec![],
            experiences: vec![experience(experience_id, "Lane", vec![])],
            facts: vec![
                fact(first_fact_id, "First", "2026-01-01", experience_id),
                fact(second_fact_id, "Second", "2026-01-02", experience_id),
                fact(unlinked_fact_id, "Unlinked", "2026-01-03", experience_id),
            ],
            links: vec![
                link("PERSON only", vec![person_id]),
                link("Missing only", vec![missing_id, missing_id]),
                link("Duplicate single", vec![first_fact_id, first_fact_id]),
                link("PERSON and FACT", vec![person_id, first_fact_id]),
                link("Eligible pair", vec![first_fact_id, second_fact_id]),
            ],
        };
        for (index, link) in model.links.iter_mut().enumerate() {
            link.link_id = Uuid::from_u128(index as u128 + 1);
        }
        let payload = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        let link_lines = payload.lines_3d.iter().filter(|line| line.line_type == "LINK").collect::<Vec<_>>();
        assert_eq!(link_lines.len(), 1);
        assert_eq!(link_lines[0].id, model.links[4].link_id.to_string());
        let unlinked = payload.nodes_3d.iter().find(|node| node.id == unlinked_fact_id.to_string()).unwrap();
        assert_eq!(unlinked.linked_entity_ids.as_deref(), Some(&[][..]));
    }

    /// TC-03-RUST-011 [REQ-03-RULE-010] Negative: an EXPERIENCE owned by an unknown PERSON
    /// renders without a person name and still produces no PERSON node or lifeline geometry.
    #[test]
    fn omits_person_name_for_unknown_owner_without_person_geometry() {
        let experience_id = Uuid::parse_str("22222222-2222-2222-2222-222222222221").unwrap();
        let model = ModelDatabase {
            people: vec![],
            experiences: vec![experience(experience_id, "Lane", vec![])],
            facts: vec![],
            links: vec![],
        };
        let payload = calculate_layout(&model, &LayoutFilterRequest { time_scale_mode: "SequentialIndex".to_string(), z_scale_factor: 1.0 });
        let node = payload.nodes_3d.iter().find(|node| node.id == experience_id.to_string()).unwrap();
        assert_eq!(node.person_name, None);
        assert!(!payload.nodes_3d.iter().any(|node| node.entity_type == "PERSON"));
        assert!(payload.lines_3d.is_empty());
    }

    /// TC-03-RUST-012 [REQ-03-DATA-001][REQ-03-DATA-003][REQ-03-RULE-017] Negative:
    /// malformed filter and render payload JSON are rejected by serde, and the serialized
    /// filter carries exactly the documented keys (no scope fields in the IPC contract).
    #[test]
    fn rejects_malformed_payload_json_and_keeps_filter_contract_minimal() {
        assert!(serde_json::from_str::<LayoutFilterRequest>(r#"{ "zScaleFactor": 1.0 }"#).is_err());
        assert!(serde_json::from_str::<LayoutFilterRequest>(r#"{ "timeScaleMode": "Linear", "zScaleFactor": "big" }"#).is_err());
        let serialized = serde_json::to_value(LayoutFilterRequest { time_scale_mode: "Linear".to_string(), z_scale_factor: 1.0 }).unwrap();
        let keys = serialized.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(keys, vec!["timeScaleMode".to_string(), "zScaleFactor".to_string()]);
        assert!(serde_json::from_str::<RenderPayload>(r#"{ "nodes3d": 7, "lines3d": [], "warnings": [] }"#).is_err());
        assert!(serde_json::from_str::<RenderPayload>(r#"{ "lines3d": [], "warnings": [] }"#).is_err());
    }

    /// TC-03-RUST-013 [REQ-03-DATA-001][REQ-03-DATA-003] Positive: the filter and render
    /// payload contracts round-trip through the documented camelCase JSON shapes.
    #[test]
    fn round_trips_layout_payload_contracts() {
        let filter: LayoutFilterRequest = serde_json::from_str(r#"{ "timeScaleMode": "SequentialIndex", "zScaleFactor": 1.5 }"#).unwrap();
        assert_eq!(filter.time_scale_mode, "SequentialIndex");
        assert_eq!(filter.z_scale_factor, 1.5);
        let payload = RenderPayload {
            nodes_3d: vec![Node3dGeometry {
                fact_endpoint: None,
                fact_time: None,
                id: "fact-1".to_string(),
                entity_type: "FACT".to_string(),
                label: "First".to_string(),
                x: 1.0,
                y: 2.0,
                z: 3.0,
                person_name: Some("Ada".to_string()),
                is_direct_fact: Some(true),
                parent_experience_ids: Some(vec!["exp-1".to_string()]),
                linked_entity_ids: Some(vec!["fact-2".to_string()]),
            }],
            lines_3d: vec![Line3dGeometry {
                id: "link-1".to_string(),
                line_type: "LINK".to_string(),
                from: [0.0, 0.0, 0.0],
                to: [1.0, 1.0, 1.0],
                from_id: Some("fact-1".to_string()),
                to_id: Some("fact-2".to_string()),
                control_points: None,
            }],
            warnings: vec!["Unreferenced folder detected".to_string()],
        };
        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(json["nodes3d"][0]["entityType"], "FACT");
        assert_eq!(json["nodes3d"][0]["isDirectFact"], true);
        assert_eq!(json["lines3d"][0]["fromId"], "fact-1");
        assert_eq!(json["lines3d"][0]["toId"], "fact-2");
        let round_tripped: RenderPayload = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&round_tripped).unwrap(), json);
    }

    fn experience(experience_id: Uuid, name: &str, parent_experience_ids: Vec<Uuid>) -> crate::hasm::definitions::Experience {
        crate::hasm::definitions::Experience { link: Vec::new(), experience_id, person_id: Uuid::nil(), experience_name: name.to_string(), experience_description_path: String::new(), parent_experience_ids, link_ids: vec![], markdown: String::new(), markdown_path: String::new() }
    }

    fn fact(fact_id: Uuid, name: &str, occurred_at: &str, experience_id: Uuid) -> Fact {
        Fact { end_time: String::new(), link: Vec::new(), fact_id, fact_name: name.to_string(), occurred_at: occurred_at.to_string(), fact_description_path: String::new(), experience_ids: vec![experience_id], person_ids: vec![], link_ids: vec![], markdown: String::new(), markdown_path: String::new() }
    }

    fn link(name: &str, related_ids: Vec<Uuid>) -> Link {
        Link { link: Vec::new(), link_id: Uuid::nil(), link_name: name.to_string(), link_type: "references".to_string(), link_description_path: String::new(), related_ids, markdown: String::new(), markdown_path: String::new() }
    }
}

/// [REQ-07-FUNC-501][REQ-03-RULE-019] Builds an isolated temporary workspace (folders, Markdown, SQLite)
/// used by the native command-chain regression tests.
pub fn create_test_workspace_fixture() -> Result<TestWorkspaceFixture, String> {
    let root = {
        let temp_dir = std::env::temp_dir();
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos();
        let base_name = format!("hasm-test-workspace-{timestamp}");
        let mut candidate = temp_dir.join(&base_name);
        let mut suffix = 0u32;
        loop {
            match fs::create_dir(&candidate) {
                Ok(()) => break candidate,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    suffix += 1;
                    candidate = temp_dir.join(format!("{base_name}-{suffix}"));
                }
                Err(error) => return Err(error.to_string()),
            }
        }
    };
    let person_id = "11111111-1111-1111-1111-111111111111";
    let root_experience_id = "22222222-2222-2222-2222-222222222221";
    let research_experience_id = "22222222-2222-2222-2222-222222222222";
    let writing_experience_id = "22222222-2222-2222-2222-222222222223";
    let facts = [
        ("33333333-3333-3333-3333-333333333331", "Foundation", "2022-01-10", root_experience_id),
        ("33333333-3333-3333-3333-333333333332", "First experiment", "2023-04-20", research_experience_id),
        ("33333333-3333-3333-3333-333333333333", "Draft completed", "2024-02-12", writing_experience_id),
        ("33333333-3333-3333-3333-333333333334", "Peer review", "2024-08-03", research_experience_id),
        ("33333333-3333-3333-3333-333333333335", "Publication", "2025-01-15", writing_experience_id),
    ];

    write_test_entity(&root, "PERSON", person_id, "Ada", "A test person.")?;
    write_test_entity(&root, "EXPERIENCE", root_experience_id, "Life stream", "Root timeline branch.")?;
    write_test_entity(&root, "EXPERIENCE", research_experience_id, "Research", "Research branches from the life stream.")?;
    write_test_entity(&root, "EXPERIENCE", writing_experience_id, "Writing", "Writing merges research work into publication.")?;
    for (id, name, occurred_at, _) in facts { write_test_entity(&root, "FACT", id, name, &format!("Occurred at {occurred_at}."))?; }
    write_test_entity(&root, "LINK", "44444444-4444-4444-4444-444444444444", "Supports", "Relationship metadata.")?;

    let connection = Connection::open(root.join("hasm.db")).map_err(|error| error.to_string())?;
    connection.execute_batch(&format!(
        "CREATE TABLE person (person_id TEXT PRIMARY KEY, person_name TEXT, person_description_path TEXT, birthday TEXT, die TEXT, link_ids TEXT);
         CREATE TABLE experience (experience_id TEXT PRIMARY KEY, person_id TEXT, experience_name TEXT, experience_description_path TEXT, parent_experience_ids TEXT, link_ids TEXT);
         CREATE TABLE fact (fact_id TEXT PRIMARY KEY, fact_name TEXT, occurred_at TEXT, fact_description_path TEXT, experience_ids TEXT, person_ids TEXT, link_ids TEXT);
         CREATE TABLE link (link_id TEXT PRIMARY KEY, link_name TEXT, link_type TEXT, link_description_path TEXT, related_ids TEXT);
         INSERT INTO person VALUES ('{person_id}', 'Ada', 'PERSON/{person_id}/main.md', '1815-12-10', '', '[]');
         INSERT INTO experience VALUES ('{root_experience_id}', '{person_id}', 'Life stream', 'EXPERIENCE/{root_experience_id}/main.md', '[]', '[]');
         INSERT INTO experience VALUES ('{research_experience_id}', '{person_id}', 'Research', 'EXPERIENCE/{research_experience_id}/main.md', '[\"{root_experience_id}\"]', '[]');
         INSERT INTO experience VALUES ('{writing_experience_id}', '{person_id}', 'Writing', 'EXPERIENCE/{writing_experience_id}/main.md', '[\"{root_experience_id}\", \"{research_experience_id}\"]', '[]');
         INSERT INTO link VALUES ('44444444-4444-4444-4444-444444444444', 'Supports', 'relationship', 'LINK/44444444-4444-4444-4444-444444444444/main.md', '[]');"
    )).map_err(|error| error.to_string())?;
    for (id, name, occurred_at, experience_id) in facts {
        connection.execute(
            "INSERT INTO fact VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![id, name, occurred_at, format!("FACT/{id}/main.md"), format!("[\"{experience_id}\"]"), format!("[\"{person_id}\"]"), "[]"],
        ).map_err(|error| error.to_string())?;
    }
    let model = service::read_model_database(&root.to_string_lossy())?;
    info!("[SEQ-MD-03][TEST] populated workspace fixture created");
    Ok(TestWorkspaceFixture { path: root.to_string_lossy().to_string(), model })
}

fn write_test_entity(root: &PathBuf, entity_type: &str, id: &str, title: &str, body: &str) -> Result<(), String> {
    let directory = root.join(entity_type).join(id);
    fs::create_dir_all(directory.join("assets")).map_err(|error| error.to_string())?;
    fs::write(directory.join("main.md"), format!("# {title}\n\n{body}\n")).map_err(|error| error.to_string())
}