//! FTB Ultimine native mod (.smod) for Starling / Sunrise.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};

use mod_api::{
    self, Flow, Hooks, HostSide, LevelRef, PlayerDestroyedBlockEvent, PlayerLoggedInEvent,
    PlayerSwitchHotbarSlotPreEvent, PlayerToggleSneakEvent, ServerHost, Text,
};

const MAX_BLOCKS: usize = 64;

const MODES: [&str; 5] = [
    "Veio / Arvore",
    "Area 3x3",
    "Tunel 1x2",
    "Escada Descendo",
    "Escada Subindo",
];

#[derive(Default)]
struct UltimineState {
    modes: HashMap<u128, usize>,
    sneaking: HashMap<u128, bool>,
    active: HashSet<u128>,
}

fn state() -> &'static Mutex<UltimineState> {
    static STATE: OnceLock<Mutex<UltimineState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(UltimineState::default()))
}

fn is_tool(item_id: &str) -> bool {
    item_id.contains("_pickaxe")
        || item_id.contains("_axe")
        || item_id.contains("_shovel")
        || item_id.contains("_hoe")
        || item_id.ends_with(":shears")
}

fn base_block_id(raw: &str) -> &str {
    raw.split('[').next().unwrap_or(raw)
}

fn is_unbreakable(block_id: &str) -> bool {
    matches!(
        block_id,
        "minecraft:air"
            | "minecraft:cave_air"
            | "minecraft:void_air"
            | "minecraft:bedrock"
            | "minecraft:barrier"
            | "minecraft:command_block"
            | "minecraft:chain_command_block"
            | "minecraft:repeating_command_block"
            | "minecraft:end_portal_frame"
            | "minecraft:end_portal"
            | "minecraft:nether_portal"
            | "minecraft:structure_block"
            | "minecraft:jigsaw"
            | "minecraft:water"
            | "minecraft:lava"
    )
}

fn block_id_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let st = level.block_state(host, pos)?;
    let raw = host.block_state_string(st)?;
    Some(base_block_id(&raw).to_string())
}

fn collect_vein(
    host: &dyn ServerHost,
    level: LevelRef,
    start: [i32; 3],
    target_id: &str,
) -> Vec<[i32; 3]> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    let mut results = Vec::new();

    visited.insert(start);
    queue.push_back(start);

    while let Some([x, y, z]) = queue.pop_front() {
        if results.len() >= MAX_BLOCKS {
            break;
        }
        for dx in
