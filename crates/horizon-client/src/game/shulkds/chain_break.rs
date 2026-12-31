//! Data-driven chain-break rules (`data/<id>/horizon/chain_break/*.json`).
//! With no chain-break mod enabled, `RULES` is empty and block breaking hits
//! an immediate fast path with zero effect on vanilla behavior.

use super::Game;
use horizon_core::position::BlockPos;
use horizon_mod_package::content::{ChainBreakRule, ChainMatch, ChainSneak};
use horizon_world::registry::BlockStateId;
use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, PoisonError, RwLock},
};

static RULES: RwLock<Vec<Arc<ChainBreakRule>>> = RwLock::new(Vec::new());

const LEAVES_PER_TICK: usize = 4;

pub(in crate::game) struct ChainBreakJob {
    conn: Option<u32>,
    targets: VecDeque<[i32; 3]>,
    felled: Vec<[i32; 3]>,
    leaves: VecDeque<[i32; 3]>,
    had_tool: bool,
    damage_tool: bool,
    interval: u32,
    cooldown: u32,
    leaf_decay_radius: usize,
    blocks: Vec<String>,
    center_name: String,
    match_mode: ChainMatch,
}

pub(in crate::game) fn register(mods: &[horizon_client::mod_content::ContentMod]) {
    let rules = mods
        .iter()
        .flat_map(|m| m.content.chain_break_rules.iter())
        .map(|r| Arc::new(r.clone()))
        .collect();
    *RULES.write().unwrap_or_else(PoisonError::into_inner) = rules;
}

fn matches_entry(
    entry: &str,
    name: &str,
    has_tag: impl Fn(&str, &str) -> bool,
) -> bool {
    match entry.strip_prefix('#') {
        Some(tag) => has_tag(tag, name),
        None => entry == name,
    }
}

fn matches_any(
    entries: &[String],
    name: &str,
    has_tag: &impl Fn(&str, &str) -> bool,
) -> bool {
    entries.iter().any(|e| matches_entry(e, name, has_tag))
}

fn sneak_allowed(mode: ChainSneak, sneaking: bool) -> bool {
    match mode {
        ChainSneak::Any => true,
        ChainSneak::Required => sneaking,
        ChainSneak::NotSneaking => !sneaking,
    }
}

fn neighbor_offsets(diagonal: bool) -> &'static [[i32; 3]] {
    const ORTHO: [[i32; 3]; 6] = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    const ALL_26: [[i32; 3]; 26] = [
        [-1, -1, -1], [-1, -1, 0], [-1, -1, 1],
        [-1, 0, -1],  [-1, 0, 0],  [-1, 0, 1],
        [-1, 1, -1],  [-1, 1, 0],  [-1, 1, 1],
        [0, -1, -1],  [0, -1, 0],  [0, -1, 1],
        [0, 0, -1],                [0, 0, 1],
        [0, 1, -1],   [0, 1, 0],   [0, 1, 1],
        [1, -1, -1],  [1, -1, 0],  [1, -1, 1],
        [1, 0, -1],   [1, 0, 0],   [1, 0, 1],
        [1, 1, -1],   [1, 1, 0],   [1, 1, 1],
    ];
    if diagonal { &ALL_26 } else { &ORTHO }
}

impl Game<'_> {
    fn is_persistent_leaf(&self, state: BlockStateId) -> bool {
        self.pack
            .assets
            .registry
            .state(state)
            .and_then(|s| s.properties.get("persistent"))
            .is_some_and(|v| v == "true")
    }

    fn collect_capitate_leaves(
        &self,
        felled: &[[i32; 3]],
        radius: usize,
        blocks: &[String],
        center_name: &str,
        match_mode: ChainMatch,
    ) -> VecDeque<[i32; 3]> {
        let r = radius as i32;
        if r <= 0 || felled.is_empty() {
            return VecDeque::new();
        }
        let items = self.res.items();
        let facts = self.res.facts();
        let has_block_tag = |tag: &str, name: &str| {
            items
                .block_tags
                .get(tag)
                .is_some_and(|set| set.contains(name))
        };
        let is_log_match = |name: &str| match match_mode {
            ChainMatch::SameBlock => name == center_name,
            ChainMatch::SameRule => matches_any(blocks, name, &has_block_tag),
        };

        let mut candidates: HashSet<[i32; 3]> = HashSet::new();
        let mut sum = [0i64; 3];
        for &[fx, fy, fz] in felled {
            sum[0] += i64::from(fx);
            sum[1] += i64::from(fy);
            sum[2] += i64::from(fz);
            for dx in -r..=r {
                for dy in -r..=r {
                    for dz in -r..=r {
                        let p = [fx + dx, fy + dy, fz + dz];
                        if candidates.contains(&p) {
                            continue;
                        }
                        let state = self.world.block(p[0], p[1], p[2]);
                        if state == BlockStateId(0) {
                            continue;
                        }
                        let name = facts.get(state).name.as_ref();
                        if has_block_tag("minecraft:leaves", name)
                            && !self.is_persistent_leaf(state)
                        {
                            candidates.insert(p);
                        }
                    }
                }
            }
        }

        // Skip any leaf still supported by a surviving matching log (e.g. a neighboring tree).
        let mut keep: Vec<[i32; 3]> = candidates
            .into_iter()
            .filter(|&[lx, ly, lz]| {
                for dx in -r..=r {
                    for dy in -r..=r {
                        for dz in -r..=r {
                            let state = self.world.block(lx + dx, ly + dy, lz + dz);
                            if state == BlockStateId(0) {
                                continue;
                            }
                            if is_log_match(facts.get(state).name.as_ref()) {
                                return false;
                            }
                        }
                    }
                }
                true
            })
            .collect();

        let count = felled.len() as i64;
        let cx = sum[0] / count;
        let cy = sum[1] / count;
        let cz = sum[2] / count;
        keep.sort_by_key(|&[x, y, z]| {
            let dx = i64::from(x) - cx;
            let dy = i64::from(y) - cy;
            let dz = i64::from(z) - cz;
            dx * dx + dy * dy + dz * dz
        });
        VecDeque::from(keep)
    }

    fn break_chained_block(&mut self, np: [i32; 3], had_tool: bool, damage_tool: bool) -> bool {
        if !self.creative && damage_tool && had_tool && self.held().is_none() {
            return false;
        }
        let prev = self.lan_break_pos.take();
        let prev_guard = self.in_chain_break;
        self.in_chain_break = true;
        let _ = self.with_player_actor(|game| game.break_block_as_player(np));
        self.in_chain_break = prev_guard;
        self.lan_break_pos = prev;
        true
    }

    fn pop_capitate_leaf(&mut self, lp: [i32; 3]) {
        let state = self.world.block(lp[0], lp[1], lp[2]);
        if state == BlockStateId(0) || self.is_persistent_leaf(state) {
            return;
        }
        let is_leaf = self
            .res
            .items()
            .block_tags
            .get("minecraft:leaves")
            .is_some_and(|set| set.contains(self.res.facts().get(state).name.as_ref()));
        if !is_leaf {
            return;
        }
        let prev = self.lan_break_pos.take();
        let removed = self.with_level(|b, level, ticks| {
            b.player_destroy_block(
                level,
                ticks,
                BlockPos::new(lp[0], lp[1], lp[2]),
                false,
                true,
                None,
            )
        });
        if removed
            && self
                .ui
                .rules
                .bool_at(horizon_client::gamerules::vanilla::BLOCK_DROPS)
        {
            let drops = self.block_loot_at(lp, state, None, None, None);
            for d in drops {
                if &*d.item == "minecraft:air" {
                    continue;
                }
                let at = lp.map(|v| f64::from(v) + 0.5);
                self.spawn_item(d, at, [0.0, 0.2, 0.0], 10);
            }
        }
        let _ = self.process_level_events();
        self.lan_break_pos = prev;
    }

    pub(in crate::game) fn tick_chain_breaks(&mut self) {
        if self.chain_breaks.is_empty() {
            return;
        }
        let mut jobs = std::mem::take(&mut self.chain_breaks);
        for job in &mut jobs {
            if let Some(&np) = job.targets.front() {
                if job.cooldown > 0 {
                    job.cooldown -= 1;
                    continue;
                }
                job.targets.pop_front();
                job.cooldown = job.interval.saturating_sub(1);
                let ok = match job.conn {
                    Some(conn) => self
                        .as_guest(conn, |game| {
                            game.break_chained_block(np, job.had_tool, job.damage_tool)
                        })
                        .unwrap_or(false),
                    None => self.break_chained_block(np, job.had_tool, job.damage_tool),
                };
                if ok {
                    job.felled.push(np);
                } else {
                    job.targets.clear();
                }
                continue;
            }

            if job.leaf_decay_radius > 0 && !job.felled.is_empty() {
                let leaves = self.collect_capitate_leaves(
                    &job.felled,
                    job.leaf_decay_radius,
                    &job.blocks,
                    &job.center_name,
                    job.match_mode,
                );
                job.leaves = leaves;
                job.felled.clear();
            }

            for _ in 0..LEAVES_PER_TICK {
                let Some(lp) = job.leaves.pop_front() else {
                    break;
                };
                self.pop_capitate_leaf(lp);
            }
        }
        jobs.retain(|j| !j.targets.is_empty() || !j.leaves.is_empty() || !j.felled.is_empty());
        self.chain_breaks = jobs;
    }

    pub(in crate::game) fn chain_break_after(
        &mut self,
        start: [i32; 3],
        center_name: &str,
        held_item: Option<&str>,
        sneaking: bool,
    ) {
        if self.in_chain_break {
            return;
        }
        let rules: Vec<Arc<ChainBreakRule>> = {
            let guard = RULES.read().unwrap_or_else(PoisonError::into_inner);
            if guard.is_empty() {
                return;
            }
            guard.iter().cloned().collect()
        };

        let matching_rule = {
            let items = self.res.items();
            let has_block_tag = |tag: &str, name: &str| {
                items
                    .block_tags
                    .get(tag)
                    .is_some_and(|set| set.contains(name))
            };
            let has_item_tag = |tag: &str, name: &str| {
                items
                    .item_tags
                    .get(tag)
                    .is_some_and(|set| set.contains(name))
            };
            rules.into_iter().find(|rule| {
                if !sneak_allowed(rule.sneak, sneaking) {
                    return false;
                }
                if !rule.tools.is_empty() {
                    let Some(item) = held_item else {
                        return false;
                    };
                    if !matches_any(&rule.tools, item, &has_item_tag) {
                        return false;
                    }
                }
                matches_any(&rule.blocks, center_name, &has_block_tag)
            })
        };
        let Some(rule) = matching_rule else {
            return;
        };

        let max_extra = rule.max_blocks.saturating_sub(1);
        if max_extra == 0 {
            return;
        }

        let offsets = neighbor_offsets(rule.diagonal);
        let mut visited: HashSet<[i32; 3]> = HashSet::new();
        let mut queue: VecDeque<[i32; 3]> = VecDeque::new();
        let mut targets: VecDeque<[i32; 3]> = VecDeque::new();
        let mut found_leaves = !rule.require_leaves;

        visited.insert(start);
        queue.push_back(start);

        {
            let items = self.res.items();
            let facts = self.res.facts();
            let has_block_tag = |tag: &str, name: &str| {
                items
                    .block_tags
                    .get(tag)
                    .is_some_and(|set| set.contains(name))
            };

            while let Some(cur) = queue.pop_front() {
                for &[dx, dy, dz] in offsets {
                    let np = [cur[0] + dx, cur[1] + dy, cur[2] + dz];
                    if !visited.insert(np) {
                        continue;
                    }
                    let state = self.world.block(np[0], np[1], np[2]);
                    if state == BlockStateId(0) {
                        continue;
                    }
                    let nfacts = facts.get(state);
                    let nname = nfacts.name.as_ref();
                    if !found_leaves && has_block_tag("minecraft:leaves", nname) {
                        found_leaves = true;
                    }
                    if targets.len() >= max_extra || nfacts.hardness < 0.0 {
                        continue;
                    }
                    let is_match = match rule.match_mode {
                        ChainMatch::SameBlock => nname == center_name,
                        ChainMatch::SameRule => matches_any(&rule.blocks, nname, &has_block_tag),
                    };
                    if is_match {
                        targets.push_back(np);
                        queue.push_back(np);
                    }
                }
                if targets.len() >= max_extra && found_leaves {
                    break;
                }
            }
        }

        if targets.is_empty() || (rule.require_leaves && !found_leaves) {
            return;
        }

        let had_tool = held_item.is_some();
        if rule.break_interval_ticks == 0 && rule.leaf_decay_radius == 0 {
            for np in targets {
                if !self.break_chained_block(np, had_tool, rule.damage_tool) {
                    break;
                }
            }
            return;
        }

        self.chain_breaks.push(ChainBreakJob {
            conn: self.lan_acting,
            targets,
            felled: vec![start],
            leaves: VecDeque::new(),
            had_tool,
            damage_tool: rule.damage_tool,
            interval: rule.break_interval_ticks,
            cooldown: 0,
            leaf_decay_radius: rule.leaf_decay_radius,
            blocks: rule.blocks.clone(),
            center_name: center_name.to_owned(),
            match_mode: rule.match_mode,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sneak_modes_match_expected() {
        assert!(sneak_allowed(ChainSneak::Any, false));
        assert!(sneak_allowed(ChainSneak::Any, true));
        assert!(!sneak_allowed(ChainSneak::Required, false));
        assert!(sneak_allowed(ChainSneak::Required, true));
        assert!(sneak_allowed(ChainSneak::NotSneaking, false));
        assert!(!sneak_allowed(ChainSneak::NotSneaking, true));
    }

    #[test]
    fn neighbor_counts_match_diagonal_flag() {
        assert_eq!(neighbor_offsets(false).len(), 6);
        assert_eq!(neighbor_offsets(true).len(), 26);
    }

    #[test]
    fn matches_exact_id_and_tag() {
        let has_tag = |tag: &str, name: &str| tag == "minecraft:logs" && name == "minecraft:oak_log";
        assert!(matches_entry("minecraft:oak_log", "minecraft:oak_log", has_tag));
        assert!(!matches_entry("minecraft:birch_log", "minecraft:oak_log", has_tag));
        assert!(matches_entry("#minecraft:logs", "minecraft:oak_log", has_tag));
        assert!(!matches_entry("#minecraft:logs", "minecraft:stone", has_tag));
    }
}
