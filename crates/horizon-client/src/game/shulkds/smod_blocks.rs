//! ShulkDS declarative `.smod` block behavior registries (`furnace_speedup`,
//! `furnace_award_trigger`, and `seat_height`).

use super::{Game, Mapping};
use horizon_client::entities::Cushion;
use horizon_core::geometry::Vec3;
use std::{
    collections::HashMap,
    sync::{PoisonError, RwLock},
};

#[derive(Default)]
struct SmodBlockRegistry {
    furnace_speedup: HashMap<String, u8>,
    furnace_award_trigger: HashMap<String, String>,
    seat_height: HashMap<String, f32>,
}

static REGISTRY: RwLock<Option<SmodBlockRegistry>> = RwLock::new(None);

/// Invisible ephemeral cushion color sentinel used for `seat_height` furniture blocks.
pub(in crate::game) const EPHEMERAL_SEAT_COLOR: u8 = 255;

pub(in crate::game) fn register(mods: &[horizon_client::mod_content::ContentMod]) {
    let mut reg = SmodBlockRegistry::default();
    for m in mods {
        for b in &m.content.blocks {
            if let Some(speedup) = b.furnace_speedup
                && speedup > 1
            {
                reg.furnace_speedup.insert(b.id.clone(), speedup);
            }
            if let Some(trigger) = &b.furnace_award_trigger {
                reg.furnace_award_trigger
                    .insert(b.id.clone(), trigger.clone());
            }
            if let Some(height) = b.seat_height {
                reg.seat_height.insert(b.id.clone(), height);
            }
        }
    }
    let has_any = !reg.furnace_speedup.is_empty()
        || !reg.furnace_award_trigger.is_empty()
        || !reg.seat_height.is_empty();
    *REGISTRY.write().unwrap_or_else(PoisonError::into_inner) = has_any.then_some(reg);
}

pub(in crate::game) fn furnace_speedup(block_name: &str) -> u8 {
    let guard = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    guard
        .as_ref()
        .and_then(|r| r.furnace_speedup.get(block_name).copied())
        .unwrap_or(1)
}

#[allow(dead_code)]
pub(in crate::game) fn furnace_award_trigger(block_name: &str) -> Option<String> {
    let guard = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    guard
        .as_ref()
        .and_then(|r| r.furnace_award_trigger.get(block_name).cloned())
}

pub(in crate::game) fn seat_height(block_name: &str) -> Option<f32> {
    let guard = REGISTRY.read().unwrap_or_else(PoisonError::into_inner);
    guard
        .as_ref()
        .and_then(|r| r.seat_height.get(block_name).copied())
}

impl Game<'_> {
    /// Right-click a `.smod` furniture block declaring `seat_height` to sit on it via
    /// an ephemeral invisible cushion entity.
    pub(in crate::game) fn sit_on_smod_furniture(&mut self, pos: [i32; 3]) -> bool {
        if self.keys.held(Mapping::Sneak) {
            return false;
        }
        let state = self.world.block(pos[0], pos[1], pos[2]);
        let name = self.res.facts().get(state).name.clone();
        let Some(height) = seat_height(&name) else {
            return false;
        };
        let existing = self.cushions.iter().position(|c| c.pos == pos);
        let id = if let Some(i) = existing {
            let id = self.cushions[i].id;
            let occupied = self.riding == Some(id)
                || self
                    .lan
                    .as_ref()
                    .is_some_and(|h| h.hub.guests.iter().any(|g| g.vehicle == Some(id)));
            if occupied {
                return false;
            }
            id
        } else {
            let id = self.take_entity_id();
            let yaw = self
                .pack
                .assets
                .registry
                .state(state)
                .and_then(|s| s.properties.get("facing"))
                .map(|f| match f.as_str() {
                    "south" => 0.0,
                    "west" => 90.0,
                    "north" => 180.0,
                    "east" => 270.0,
                    _ => self.yaw,
                })
                .unwrap_or(self.yaw);
            self.cushions.push(Cushion {
                attachment_lifetime: Default::default(),
                join: Default::default(),
                id,
                position: Vec3::new(
                    f64::from(pos[0]) + 0.5,
                    f64::from(pos[1]) + f64::from(height),
                    f64::from(pos[2]) + 0.5,
                ),
                pos,
                yaw,
                color: EPHEMERAL_SEAT_COLOR,
                check_interval: 0,
                custom_name: None,
                size_answer: None,
            });
            id
        };
        if !self.native_may_board(id) {
            return true;
        }
        self.stop_riding();
        if self.riding.is_some() {
            return true;
        }
        self.riding = Some(id);
        self.swing_arm();
        true
    }
}
