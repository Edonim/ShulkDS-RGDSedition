//! Snapshots of world/player state, events dispatched to `.smod` code, and
//! safe actions queued by scripts/Wasm for execution on the game thread.

use crate::ui::ModScreenDef;
use serde::{Deserialize, Serialize};

/// Read-only snapshot of the active player and world state passed into `.smod` callbacks.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SmodContext {
    pub player_pos: [f64; 3],
    pub player_yaw: f32,
    pub player_pitch: f32,
    pub player_health: f32,
    pub player_max_health: f32,
    pub player_food: i32,
    pub player_sneaking: bool,
    pub creative: bool,
    pub held_item: Option<String>,
    pub held_count: u8,
    pub dimension: String,
    pub biome: String,
    pub world_name: String,
    pub world_time: i64,
    pub day_time: i64,
    pub tick_count: u64,
}

/// Optional read-only block lookup callback supplied while dispatching an event.
pub type BlockReader<'a> = &'a dyn Fn(i32, i32, i32) -> String;

/// Events dispatched by the game to loaded `.smod` Lua scripts and Wasm modules.
#[derive(Clone, Debug)]
pub enum SmodEvent<'a> {
    Load,
    Tick {
        tick: u64,
    },
    BlockBreak {
        pos: [i32; 3],
        block: &'a str,
        tool: Option<&'a str>,
        sneaking: bool,
    },
    BlockPlace {
        pos: [i32; 3],
        block: &'a str,
    },
    ItemUse {
        item: &'a str,
        count: u8,
        sneaking: bool,
    },
    EntityHurt {
        entity: &'a str,
        amount: f32,
        source: &'a str,
    },
    Command {
        command: &'a str,
        args: &'a [String],
    },
    UiAction {
        mod_id: &'a str,
        action: &'a str,
        value: Option<String>,
    },
    ControllerAction {
        mod_id: &'a str,
        action: &'a str,
    },
}

/// Safe, validated game actions queued by `.smod` code and drained on the game thread.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SmodAction {
    ChatMessage {
        text: String,
    },
    ActionBar {
        text: String,
    },
    SetBlock {
        x: i32,
        y: i32,
        z: i32,
        block: String,
    },
    BreakBlock {
        x: i32,
        y: i32,
        z: i32,
        #[serde(default = "default_true")]
        drop_loot: bool,
    },
    GiveItem {
        item: String,
        #[serde(default = "default_one")]
        count: u8,
    },
    ConsumeHeld {
        #[serde(default = "default_one")]
        count: u8,
    },
    PlaySound {
        sound: String,
        #[serde(default = "default_f32_one")]
        volume: f32,
        #[serde(default = "default_f32_one")]
        pitch: f32,
    },
    SpawnParticle {
        particle: String,
        x: f64,
        y: f64,
        z: f64,
        #[serde(default = "default_u32_one")]
        count: u32,
    },
    TeleportPlayer {
        x: f64,
        y: f64,
        z: f64,
    },
    AddPlayerVelocity {
        vx: f64,
        vy: f64,
        vz: f64,
    },
    HealPlayer {
        amount: f32,
    },
    DamagePlayer {
        amount: f32,
    },
    GiveEffect {
        effect: String,
        ticks: u32,
        #[serde(default)]
        amplifier: u8,
    },
    RunCommand {
        command: String,
    },
    Rumble {
        low: f32,
        high: f32,
        duration_ms: u32,
    },
    OpenScreen {
        screen: ModScreenDef,
    },
    CloseScreen,
}

fn default_true() -> bool {
    true
}
fn default_one() -> u8 {
    1
}
fn default_u32_one() -> u32 {
    1
}
fn default_f32_one() -> f32 {
    1.0
}

/// Hard cap on actions a single mod event invocation can queue, preventing spam.
pub const MAX_ACTIONS_PER_CALL: usize = 256;
