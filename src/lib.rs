//! FTB Ultimine native mod (.smod) for Starling / Sunrise.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};

use mod_api::{
    self, Flow, Hooks, LevelRef, PlayerDestroyedBlockEvent, PlayerLoggedInEvent,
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
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let next = [x + dx, y + dy, z + dz];
                    if !visited.insert(next) {
                        continue;
                    }
                    if let Some(id) = block_id_at(host, level, next) {
                        if id == target_id {
                            results.push(next);
                            queue.push_back(next);
                            if results.len() >= MAX_BLOCKS {
                                return results;
                            }
                        }
                    }
                }
            }
        }
    }
    results
}

fn collect_shape(mode: usize, start: [i32; 3], view: [f64; 3]) -> Vec<[i32; 3]> {
    let [sx, sy, sz] = start;
    let [vx, vy, vz] = view;
    let mut out = Vec::new();

    let (hx, hz) = if vx.abs() > vz.abs() {
        (if vx >= 0.0 { 1 } else { -1 }, 0)
    } else {
        (0, if vz >= 0.0 { 1 } else { -1 })
    };

    match mode {
        1 => {
            let vertical = vy.abs() > vx.abs() && vy.abs() > vz.abs();
            for a in -1..=1 {
                for b in -1..=1 {
                    if a == 0 && b == 0 {
                        continue;
                    }
                    if vertical {
                        out.push([sx + a, sy, sz + b]);
                    } else if hx != 0 {
                        out.push([sx, sy + a, sz + b]);
                    } else {
                        out.push([sx + a, sy + b, sz]);
                    }
                }
            }
        }
        2 => {
            for step in 0..4 {
                let bx = sx + hx * step;
                let bz = sz + hz * step;
                if step > 0 {
                    out.push([bx, sy, bz]);
                }
                out.push([bx, sy - 1, bz]);
            }
        }
        3 => {
            for step in 1..=4 {
                let bx = sx + hx * step;
                let bz = sz + hz * step;
                let by = sy - step;
                out.push([bx, by, bz]);
                out.push([bx, by + 1, bz]);
                out.push([bx, by + 2, bz]);
            }
        }
        4 => {
            for step in 1..=4 {
                let bx = sx + hx * step;
                let bz = sz + hz * step;
                let by = sy + step;
                out.push([bx, by, bz]);
                out.push([bx, by + 1, bz]);
                out.push([bx, by + 2, bz]);
            }
        }
        _ => {}
    }

    out
}

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let Some(player) = host.player(event.player) {
            let _ = player.tell(
                host,
                Text::literal("FTB Ultimine carregado! Agache (R3) + L1/R1 para trocar o modo."),
            );
        }
    }

    fn player_toggle_sneak(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut PlayerToggleSneakEvent<'_>,
    ) {
        if let Ok(mut st) = state().lock() {
            st.sneaking.insert(event.player, event.sneaking);
        }
    }

    fn player_switch_hotbar_slot_pre(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerSwitchHotbarSlotPreEvent,
    ) -> Flow {
        let Some(player) = host.player(event.player) else {
            return Flow::Continue;
        };

        let is_sneaking = state()
            .lock()
            .ok()
            .and_then(|st| st.sneaking.get(&event.player).copied())
            .unwrap_or(false)
            || player.entity().is_crouching(host).unwrap_or(false);

        if !is_sneaking {
            return Flow::Continue;
        }

        let Some(living) = host.living(player.entity()) else {
            return Flow::Continue;
        };
        let Some(held) = living.weapon_item(host) else {
            return Flow::Continue;
        };
        if !is_tool(&held.item().id(host)) {
            return Flow::Continue;
        }

        let diff = (event.new_slot - event.old_slot).rem_euclid(9);
        let delta: isize = match diff {
            1 => 1,
            8 => -1,
            _ => return Flow::Continue,
        };

        let new_mode = if let Ok(mut st) = state().lock() {
            let cur = *st.modes.get(&event.player).unwrap_or(&0) as isize;
            let next = (cur + delta).rem_euclid(MODES.len() as isize) as usize;
            st.modes.insert(event.player, next);
            next
        } else {
            return Flow::Continue;
        };

        let _ = player.action_bar(
            host,
            Text::literal(format!("[FTB Ultimine] Modo: {}", MODES[new_mode])),
        );
        Flow::Cancel
    }

    fn player_destroyed_block(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerDestroyedBlockEvent,
    ) {
        let Some(player) = host.players().acting_player() else {
            return;
        };
        let uuid = player.uuid();

        let (already_active, is_sneaking_cached, mode) = match state().lock() {
            Ok(st) => (
                st.active.contains(&uuid),
                st.sneaking.get(&uuid).copied().unwrap_or(false),
                *st.modes.get(&uuid).unwrap_or(&0),
            ),
            Err(_) => return,
        };

        if already_active {
            return;
        }

        let is_sneaking =
            is_sneaking_cached || player.entity().is_crouching(host).unwrap_or(false);
        if !is_sneaking {
            return;
        }

        let Some(living) = host.living(player.entity()) else {
            return;
        };
        let Some(held) = living.weapon_item(host) else {
            return;
        };
        if !is_tool(&held.item().id(host)) {
            return;
        }

        let Some(raw_state) = host.block_state_string(event.state) else {
            return;
        };
        let target_id = base_block_id(&raw_state).to_string();
        if is_unbreakable(&target_id) {
            return;
        }

        let Some(level) = player.level(host) else {
            return;
        };
        let view = player
            .entity()
            .view_vector(host)
            .unwrap_or([0.0, 0.0, 1.0]);

        let targets = if mode == 0 {
            collect_vein(host, level, event.pos, &target_id)
        } else {
            collect_shape(mode, event.pos, view)
                .into_iter()
                .filter(|&pos| {
                    block_id_at(host, level, pos)
                        .map(|id| !is_unbreakable(&id))
                        .unwrap_or(false)
                })
                .collect()
        };

        if targets.is_empty() {
            return;
        }

        let is_creative = player.is_creative(host).unwrap_or(false);

        if let Ok(mut st) = state().lock() {
            st.active.insert(uuid);
        }

        for pos in targets {
            if !is_creative && living.weapon_item(host).is_none() {
                break;
            }
                        let _ = player.destroy_block(host, pos, true);
        }

        if let Ok(mut st) = state().lock() {
            st.active.remove(&uuid);
        }
    }
}
