use std::collections::{HashSet, VecDeque};

pub const LIMITS: [usize; 4] = [16, 32, 64, 128];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Shapeless,
    Square3x3,
    Tunnel1x2,
    Tunnel1x1,
    StairsDown,
    StairsUp,
}

pub const MODES: [Mode; 6] = [
    Mode::Shapeless,
    Mode::Square3x3,
    Mode::Tunnel1x2,
    Mode::Tunnel1x1,
    Mode::StairsDown,
    Mode::StairsUp,
];

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Shapeless => "Veio / Arvore",
            Mode::Square3x3 => "Area 3x3",
            Mode::Tunnel1x2 => "Tunel 1x2",
            Mode::Tunnel1x1 => "Tunel 1x1",
            Mode::StairsDown => "Escada Descendo",
            Mode::StairsUp => "Escada Subindo",
        }
    }

    pub fn next(self) -> Self {
        let idx = MODES.iter().position(|m| *m == self).unwrap_or(0);
        MODES[(idx + 1) % MODES.len()]
    }

    pub fn prev(self) -> Self {
        let idx = MODES.iter().position(|m| *m == self).unwrap_or(0);
        MODES[(idx + MODES.len() - 1) % MODES.len()]
    }
}

fn short(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

pub fn is_tool(item_id: &str) -> bool {
    let s = short(item_id);
    s.ends_with("_pickaxe")
        || s.ends_with("_axe")
        || s.ends_with("_shovel")
        || s.ends_with("_hoe")
        || s == "shears"
}

pub fn is_unbreakable(block_name: &str) -> bool {
    let s = short(block_name);
    matches!(
        s,
        "air"
            | "cave_air"
            | "void_air"
            | "water"
            | "lava"
            | "bedrock"
            | "barrier"
            | "command_block"
            | "chain_command_block"
            | "repeating_command_block"
            | "structure_block"
            | "structure_void"
            | "jigsaw"
            | "end_portal"
            | "end_portal_frame"
            | "end_gateway"
            | "nether_portal"
            | "light"
            | "reinforced_deepslate"
    )
}

fn ore_family(name: &str) -> &str {
    let s = short(name);
    s.strip_prefix("deepslate_").unwrap_or(s)
}

pub fn blocks_match(origin: &str, candidate: &str) -> bool {
    if origin == candidate {
        return true;
    }
    let a = short(origin);
    let b = short(candidate);
    if a.ends_with("_ore") && b.ends_with("_ore") {
        return ore_family(a) == ore_family(b);
    }
    false
}

pub fn collect_shapeless<F>(
    origin: [i32; 3],
    origin_name: &str,
    limit: usize,
    mut block_at: F,
) -> Vec<[i32; 3]>
where
    F: FnMut([i32; 3]) -> Option<String>,
{
    let mut visited: HashSet<[i32; 3]> = HashSet::new();
    let mut queue: VecDeque<[i32; 3]> = VecDeque::new();
    let mut out: Vec<[i32; 3]> = Vec::new();

    visited.insert(origin);
    queue.push_back(origin);

    let max_extra = limit.saturating_sub(1);
    while let Some(cur) = queue.pop_front() {
        if out.len() >= max_extra {
            break;
        }
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let next = [cur[0] + dx, cur[1] + dy, cur[2] + dz];
                    if !visited.insert(next) {
                        continue;
                    }
                    if let Some(name) = block_at(next) {
                        if !is_unbreakable(&name) && blocks_match(origin_name, &name) {
                            out.push(next);
                            if out.len() >= max_extra {
                                return out;
                            }
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn collect_shaped(mode: Mode, origin: [i32; 3], fwd: [i32; 3], limit: usize) -> Vec<[i32; 3]> {
    let max_extra = limit.saturating_sub(1);
    let mut out: Vec<[i32; 3]> = Vec::new();

    let hfwd = if fwd[0] != 0 || fwd[2] != 0 {
        [fwd[0], 0, fwd[2]]
    } else {
        [0, 0, 1]
    };

    match mode {
        Mode::Shapeless => {}
        Mode::Square3x3 => {
            if fwd[1] != 0 {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if dx == 0 && dz == 0 {
                            continue;
                        }
                        out.push([origin[0] + dx, origin[1], origin[2] + dz]);
                    }
                }
            } else {
                let side = [-hfwd[2], 0, hfwd[0]];
                for s in -1..=1 {
                    for dy in -1..=1 {
                        if s == 0 && dy == 0 {
                            continue;
                        }
                        out.push([
                            origin[0] + side[0] * s,
                            origin[1] + dy,
                            origin[2] + side[2] * s,
                        ]);
                    }
                }
            }
        }
        Mode::Tunnel1x2 => {
            let steps = (max_extra / 2).clamp(1, 16) as i32;
            out.push([origin[0], origin[1] - 1, origin[2]]);
            for i in 1..steps {
                let x = origin[0] + hfwd[0] * i;
                let z = origin[2] + hfwd[2] * i;
                out.push([x, origin[1], z]);
                out.push([x, origin[1] - 1, z]);
            }
        }
        Mode::Tunnel1x1 => {
            let steps = max_extra.clamp(1, 24) as i32;
            for i in 1..=steps {
                out.push([
                    origin[0] + fwd[0] * i,
                    origin[1] + fwd[1] * i,
                    origin[2] + fwd[2] * i,
                ]);
            }
        }
        Mode::StairsDown => {
            let steps = (max_extra / 3).clamp(1, 12) as i32;
            for i in 1..=steps {
                let x = origin[0] + hfwd[0] * i;
                let y = origin[1] - i;
                let z = origin[2] + hfwd[2] * i;
                out.push([x, y, z]);
                out.push([x, y + 1, z]);
                out.push([x, y + 2, z]);
            }
        }
        Mode::StairsUp => {
            let steps = (max_extra / 3).clamp(1, 12) as i32;
            for i in 1..=steps {
                let x = origin[0] + hfwd[0] * i;
                let y = origin[1] + i;
                let z = origin[2] + hfwd[2] * i;
                out.push([x, y, z]);
                out.push([x, y + 1, z]);
                out.push([x, y + 2, z]);
            }
        }
    }

    out.truncate(max_extra);
    out
}
