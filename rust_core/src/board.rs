use crate::rng::GemRng;
use std::collections::VecDeque;

pub const W: usize = 8;
pub const H: usize = 8;
pub const N: usize = W * H;
pub const EMPTY: u8 = 255;
pub const JOKER: u8 = 8;

pub const SP_NONE: u8 = 0;
pub const SP_LINE_H: u8 = 1;
pub const SP_LINE_V: u8 = 2;
pub const SP_BOMB: u8 = 3;
pub const SP_JOKER: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub kind: u8,
    pub special: u8,
    pub ice: u8,
}

impl Cell {
    pub const EMPTY: Cell = Cell { kind: EMPTY, special: SP_NONE, ice: 0 };
}

#[derive(Clone, Copy, Debug)]
pub struct Scoring {
    pub base: u64,
    pub line: u64,
    pub bomb: u64,
    pub joker: u64,
    pub combo_swap: u64,
    pub ice: u64,
    pub special_spawn_bps: u32,
    pub cascade_cap: u32,
}

/// One resolution wave: specials triggered, gems removed, specials created,
/// gravity moves and refills. Swift animates steps in order.
#[derive(Clone, Default, Debug)]
pub struct Step {
    pub blasts: Vec<(usize, u8)>,
    pub cleared: Vec<usize>,
    pub created: Vec<(usize, u8, u8)>,
    pub falls: Vec<(usize, usize)>,
    pub spawns: Vec<(usize, u8, u8, u8)>,
    pub ice_hits: Vec<(usize, u8)>,
    pub group_sizes: Vec<u32>,
    pub collected: [u32; 8],
    pub ice_cleared: u32,
    pub specials_made: u32,
    pub jokers_made: u32,
    pub gain: u64,
    pub combo: u32,
}

pub struct Group {
    pub cells: Vec<usize>,
    pub max_h: usize,
    pub max_v: usize,
    pub cross: Option<usize>,
}

impl Group {
    pub fn special(&self) -> u8 {
        if self.max_h >= 5 || self.max_v >= 5 {
            SP_JOKER
        } else if self.max_h >= 3 && self.max_v >= 3 {
            SP_BOMB
        } else if self.max_h == 4 {
            SP_LINE_H
        } else if self.max_v == 4 {
            SP_LINE_V
        } else {
            SP_NONE
        }
    }

    fn anchor(&self, swap: Option<(usize, usize)>) -> usize {
        if let Some((a, b)) = swap {
            if self.cells.contains(&b) {
                return b;
            }
            if self.cells.contains(&a) {
                return a;
            }
        }
        if let Some(x) = self.cross {
            return x;
        }
        let mut sorted = self.cells.clone();
        sorted.sort_unstable();
        sorted[sorted.len() / 2]
    }
}

#[derive(Clone)]
pub struct Board {
    pub cells: [Cell; N],
    pub colors: Vec<u8>,
    weights: Vec<u32>,
}

pub fn adjacent(a: usize, b: usize) -> bool {
    if a >= N || b >= N {
        return false;
    }
    let (ra, ca) = (a / W, a % W);
    let (rb, cb) = (b / W, b % W);
    (ra == rb && ca.abs_diff(cb) == 1) || (ca == cb && ra.abs_diff(rb) == 1)
}

fn area(r: usize, c: usize, radius: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for y in r.saturating_sub(radius)..=(r + radius).min(H - 1) {
        for x in c.saturating_sub(radius)..=(c + radius).min(W - 1) {
            out.push(y * W + x);
        }
    }
    out
}

fn is_line(sp: u8) -> bool {
    sp == SP_LINE_H || sp == SP_LINE_V
}

fn find_root(parent: &mut [usize; N], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn union(parent: &mut [usize; N], a: usize, b: usize) {
    let ra = find_root(parent, a);
    let rb = find_root(parent, b);
    if ra != rb {
        parent[ra] = rb;
    }
}

impl Board {
    pub fn generate(colors: &[u8], all_weights: &[u32], ice_mask: u64, ice_layers: u8, rng: &mut GemRng) -> Board {
        let weights = colors
            .iter()
            .map(|&k| all_weights.get(k as usize).copied().unwrap_or(1000).max(1))
            .collect();
        let mut board = Board { cells: [Cell::EMPTY; N], colors: colors.to_vec(), weights };
        for i in 0..N {
            if (ice_mask >> i) & 1 == 1 {
                board.cells[i].ice = ice_layers.max(1);
            }
        }
        let all: Vec<usize> = (0..N).collect();
        board.fill_without_matches(&all, rng);
        if !board.has_move() {
            board.reshuffle(rng);
        }
        board
    }

    /// Changes which gem kinds refill the board; gems already on the board stay.
    pub fn set_palette(&mut self, colors: &[u8], all_weights: &[u32]) {
        self.colors = colors.to_vec();
        self.weights = colors
            .iter()
            .map(|&k| all_weights.get(k as usize).copied().unwrap_or(1000).max(1))
            .collect();
    }

    fn random_kind(&self, rng: &mut GemRng) -> u8 {
        self.colors[rng.weighted_index(&self.weights)]
    }

    fn fill_without_matches(&mut self, positions: &[usize], rng: &mut GemRng) {
        for &i in positions {
            let (r, c) = (i / W, i % W);
            let mut pick = self.random_kind(rng);
            for attempt in 0..48 {
                let k = if attempt == 0 { pick } else { self.random_kind(rng) };
                let left = c >= 2 && self.cells[i - 1].kind == k && self.cells[i - 2].kind == k;
                let right = c + 2 < W && self.cells[i + 1].kind == k && self.cells[i + 2].kind == k;
                let mid_h = c >= 1 && c + 1 < W && self.cells[i - 1].kind == k && self.cells[i + 1].kind == k;
                let up = r >= 2 && self.cells[i - W].kind == k && self.cells[i - 2 * W].kind == k;
                let down = r + 2 < H && self.cells[i + W].kind == k && self.cells[i + 2 * W].kind == k;
                let mid_v = r >= 1 && r + 1 < H && self.cells[i - W].kind == k && self.cells[i + W].kind == k;
                pick = k;
                if !(left || right || mid_h || up || down || mid_v) {
                    break;
                }
            }
            self.cells[i].kind = pick;
            self.cells[i].special = SP_NONE;
        }
    }

    fn matchable(&self, i: usize) -> bool {
        self.cells[i].kind < JOKER
    }

    pub fn find_groups(&self) -> Vec<Group> {
        let mut h_len = [0u8; N];
        let mut v_len = [0u8; N];
        let mut parent: [usize; N] = core::array::from_fn(|i| i);

        for r in 0..H {
            let mut c = 0;
            while c < W {
                let i = r * W + c;
                if !self.matchable(i) {
                    c += 1;
                    continue;
                }
                let k = self.cells[i].kind;
                let mut e = c + 1;
                while e < W && self.cells[r * W + e].kind == k {
                    e += 1;
                }
                if e - c >= 3 {
                    for x in c..e {
                        h_len[r * W + x] = (e - c) as u8;
                        if x > c {
                            union(&mut parent, r * W + x - 1, r * W + x);
                        }
                    }
                }
                c = e;
            }
        }
        for c in 0..W {
            let mut r = 0;
            while r < H {
                let i = r * W + c;
                if !self.matchable(i) {
                    r += 1;
                    continue;
                }
                let k = self.cells[i].kind;
                let mut e = r + 1;
                while e < H && self.cells[e * W + c].kind == k {
                    e += 1;
                }
                if e - r >= 3 {
                    for y in r..e {
                        v_len[y * W + c] = (e - r) as u8;
                        if y > r {
                            union(&mut parent, (y - 1) * W + c, y * W + c);
                        }
                    }
                }
                r = e;
            }
        }

        let mut slot_of_root = [usize::MAX; N];
        let mut groups: Vec<Group> = Vec::new();
        for i in 0..N {
            if h_len[i] == 0 && v_len[i] == 0 {
                continue;
            }
            let root = find_root(&mut parent, i);
            if slot_of_root[root] == usize::MAX {
                slot_of_root[root] = groups.len();
                groups.push(Group { cells: Vec::new(), max_h: 0, max_v: 0, cross: None });
            }
            let g = &mut groups[slot_of_root[root]];
            g.cells.push(i);
            g.max_h = g.max_h.max(h_len[i] as usize);
            g.max_v = g.max_v.max(v_len[i] as usize);
            if h_len[i] > 0 && v_len[i] > 0 && g.cross.is_none() {
                g.cross = Some(i);
            }
        }
        groups
    }

    fn most_common_kind(&self) -> u8 {
        let mut counts = [0u32; 8];
        for cell in &self.cells {
            if cell.kind < JOKER {
                counts[cell.kind as usize] += 1;
            }
        }
        let mut best = 0usize;
        for k in 1..8 {
            if counts[k] > counts[best] {
                best = k;
            }
        }
        best as u8
    }

    fn effect(&self, i: usize, special: u8) -> Vec<usize> {
        let (r, c) = (i / W, i % W);
        match special {
            SP_LINE_H => (0..W).map(|x| r * W + x).collect(),
            SP_LINE_V => (0..H).map(|y| y * W + c).collect(),
            SP_BOMB => area(r, c, 1),
            SP_JOKER => {
                let k = self.most_common_kind();
                (0..N).filter(|&j| self.cells[j].kind == k).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Clears `seeds` and everything their specials reach (chain reactions).
    /// Cells listed in `protect` are consumed into a new special instead of emptied.
    fn blast(&mut self, seeds: &[usize], protect: &[usize], step: &mut Step, sc: &Scoring) {
        let mut queue: VecDeque<usize> = seeds.iter().copied().collect();
        let mut done = [false; N];
        while let Some(i) = queue.pop_front() {
            if done[i] {
                continue;
            }
            done[i] = true;
            let cell = self.cells[i];
            if cell.kind == EMPTY {
                continue;
            }
            if cell.special != SP_NONE {
                step.blasts.push((i, cell.special));
                step.gain += match cell.special {
                    SP_BOMB => sc.bomb,
                    SP_JOKER => sc.joker,
                    _ => sc.line,
                };
                for j in self.effect(i, cell.special) {
                    if !done[j] {
                        queue.push_back(j);
                    }
                }
            }
            if cell.kind < JOKER {
                step.collected[cell.kind as usize] += 1;
            }
            step.gain += sc.base;
            if cell.ice > 0 {
                let left = cell.ice - 1;
                self.cells[i].ice = left;
                step.ice_hits.push((i, left));
                step.gain += sc.ice;
                if left == 0 {
                    step.ice_cleared += 1;
                }
            }
            if protect.contains(&i) {
                self.cells[i].special = SP_NONE;
            } else {
                self.cells[i].kind = EMPTY;
                self.cells[i].special = SP_NONE;
                step.cleared.push(i);
            }
        }
    }

    fn gravity(&mut self, rng: &mut GemRng, step: &mut Step, sc: &Scoring) {
        for c in 0..W {
            let mut write = H as isize - 1;
            for r in (0..H).rev() {
                let i = r * W + c;
                if self.cells[i].kind != EMPTY {
                    let target = write as usize * W + c;
                    if target != i {
                        self.cells[target].kind = self.cells[i].kind;
                        self.cells[target].special = self.cells[i].special;
                        self.cells[i].kind = EMPTY;
                        self.cells[i].special = SP_NONE;
                        step.falls.push((i, target));
                    }
                    write -= 1;
                }
            }
            let empties = (write + 1) as usize;
            for r in 0..empties {
                let i = r * W + c;
                let kind = self.random_kind(rng);
                let special = if rng.chance_bps(sc.special_spawn_bps) {
                    if rng.range_u32(2) == 0 { SP_LINE_H } else { SP_LINE_V }
                } else {
                    SP_NONE
                };
                self.cells[i].kind = kind;
                self.cells[i].special = special;
                step.spawns.push((i, kind, special, empties as u8));
            }
        }
    }

    fn cascade(&mut self, rng: &mut GemRng, mut swap: Option<(usize, usize)>, start_combo: u32, steps: &mut Vec<Step>, sc: &Scoring) {
        let mut combo = start_combo;
        while (steps.len() as u32) < sc.cascade_cap {
            let groups = self.find_groups();
            if groups.is_empty() {
                break;
            }
            combo += 1;
            let mut step = Step { combo, ..Default::default() };
            let mut seeds = Vec::new();
            let mut creates = Vec::new();
            for g in &groups {
                seeds.extend_from_slice(&g.cells);
                step.group_sizes.push(g.cells.len() as u32);
                let sp = g.special();
                if sp != SP_NONE {
                    let pos = g.anchor(swap);
                    let kind = if sp == SP_JOKER { JOKER } else { self.cells[pos].kind };
                    creates.push((pos, kind, sp));
                }
            }
            let protect: Vec<usize> = creates.iter().map(|c| c.0).collect();
            self.blast(&seeds, &protect, &mut step, sc);
            for &(pos, kind, sp) in &creates {
                self.cells[pos].kind = kind;
                self.cells[pos].special = sp;
                step.created.push((pos, kind, sp));
                step.specials_made += 1;
                if sp == SP_JOKER {
                    step.jokers_made += 1;
                }
            }
            step.gain *= combo as u64;
            self.gravity(rng, &mut step, sc);
            steps.push(step);
            swap = None;
        }
    }

    fn swap_gems(&mut self, a: usize, b: usize) {
        let (ka, sa) = (self.cells[a].kind, self.cells[a].special);
        self.cells[a].kind = self.cells[b].kind;
        self.cells[a].special = self.cells[b].special;
        self.cells[b].kind = ka;
        self.cells[b].special = sa;
    }

    fn is_combo_pair(x: Cell, y: Cell) -> bool {
        x.special == SP_JOKER || y.special == SP_JOKER || (x.special != SP_NONE && y.special != SP_NONE)
    }

    /// Swaps two adjacent gems and resolves the board. Returns None when the swap is not a legal move.
    pub fn try_swap(&mut self, a: usize, b: usize, rng: &mut GemRng, sc: &Scoring) -> Option<Vec<Step>> {
        if !adjacent(a, b) {
            return None;
        }
        let (ca, cb) = (self.cells[a], self.cells[b]);
        if ca.kind == EMPTY || cb.kind == EMPTY {
            return None;
        }
        self.swap_gems(a, b);
        let mut steps = Vec::new();
        if Self::is_combo_pair(ca, cb) {
            let mut step = Step { combo: 1, ..Default::default() };
            self.special_combo(a, b, &mut step, rng, sc);
            self.gravity(rng, &mut step, sc);
            steps.push(step);
            self.cascade(rng, None, 1, &mut steps, sc);
            return Some(steps);
        }
        if self.find_groups().is_empty() {
            self.swap_gems(a, b);
            return None;
        }
        self.cascade(rng, Some((a, b)), 0, &mut steps, sc);
        Some(steps)
    }

    fn special_combo(&mut self, a: usize, b: usize, step: &mut Step, rng: &mut GemRng, sc: &Scoring) {
        let x = self.cells[b];
        let y = self.cells[a];
        let (r, c) = (b / W, b % W);
        step.gain += sc.combo_swap;
        if x.special != SP_NONE {
            step.blasts.push((b, x.special));
        }
        if y.special != SP_NONE {
            step.blasts.push((a, y.special));
        }
        let seeds: Vec<usize> = if x.special == SP_JOKER && y.special == SP_JOKER {
            self.cells[a].special = SP_NONE;
            self.cells[b].special = SP_NONE;
            (0..N).filter(|&j| self.cells[j].kind != EMPTY).collect()
        } else if x.special == SP_JOKER || y.special == SP_JOKER {
            let (joker_pos, other) = if x.special == SP_JOKER { (b, y) } else { (a, x) };
            self.cells[joker_pos].special = SP_NONE;
            let mut seeds = vec![joker_pos];
            for j in 0..N {
                if self.cells[j].kind == other.kind {
                    if other.special != SP_NONE {
                        self.cells[j].special = if is_line(other.special) {
                            if rng.range_u32(2) == 0 { SP_LINE_H } else { SP_LINE_V }
                        } else {
                            other.special
                        };
                    }
                    seeds.push(j);
                }
            }
            seeds
        } else {
            self.cells[a].special = SP_NONE;
            self.cells[b].special = SP_NONE;
            if is_line(x.special) && is_line(y.special) {
                let mut s: Vec<usize> = (0..W).map(|xx| r * W + xx).collect();
                s.extend((0..H).map(|yy| yy * W + c));
                s
            } else if x.special == SP_BOMB && y.special == SP_BOMB {
                area(r, c, 2)
            } else {
                let mut s = Vec::new();
                for yy in r.saturating_sub(1)..=(r + 1).min(H - 1) {
                    s.extend((0..W).map(|xx| yy * W + xx));
                }
                for xx in c.saturating_sub(1)..=(c + 1).min(W - 1) {
                    s.extend((0..H).map(|yy| yy * W + xx));
                }
                s
            }
        };
        self.blast(&seeds, &[], step, sc);
    }

    /// Booster: smashes one cell (triggering its special) without spending a move.
    pub fn hammer(&mut self, i: usize, rng: &mut GemRng, sc: &Scoring) -> Option<Vec<Step>> {
        if i >= N || self.cells[i].kind == EMPTY {
            return None;
        }
        let mut step = Step { combo: 1, ..Default::default() };
        self.blast(&[i], &[], &mut step, sc);
        self.gravity(rng, &mut step, sc);
        let mut steps = vec![step];
        self.cascade(rng, None, 1, &mut steps, sc);
        Some(steps)
    }

    fn neighbors_forward(i: usize) -> [Option<usize>; 2] {
        let (r, c) = (i / W, i % W);
        [if c + 1 < W { Some(i + 1) } else { None }, if r + 1 < H { Some(i + W) } else { None }]
    }

    pub fn has_move(&self) -> bool {
        let mut probe = self.clone();
        for i in 0..N {
            for j in Self::neighbors_forward(i).into_iter().flatten() {
                let (ci, cj) = (self.cells[i], self.cells[j]);
                if ci.kind == EMPTY || cj.kind == EMPTY {
                    continue;
                }
                if Self::is_combo_pair(ci, cj) {
                    return true;
                }
                probe.swap_gems(i, j);
                let found = !probe.find_groups().is_empty();
                probe.swap_gems(i, j);
                if found {
                    return true;
                }
            }
        }
        false
    }

    /// Greedy move evaluation used for hints and the odds simulator.
    pub fn best_move(&self, goal_kinds: &[u8], wants_ice: bool) -> Option<(usize, usize, i32)> {
        let mut best: Option<(usize, usize, i32)> = None;
        let mut probe = self.clone();
        for i in 0..N {
            for j in Self::neighbors_forward(i).into_iter().flatten() {
                let (ci, cj) = (self.cells[i], self.cells[j]);
                if ci.kind == EMPTY || cj.kind == EMPTY {
                    continue;
                }
                let value = if Self::is_combo_pair(ci, cj) {
                    let joker_bonus = if ci.special == SP_JOKER || cj.special == SP_JOKER { 40 } else { 0 };
                    let goal_bonus = if goal_kinds.contains(&ci.kind) || goal_kinds.contains(&cj.kind) { 20 } else { 0 };
                    30 + joker_bonus + goal_bonus
                } else {
                    probe.swap_gems(i, j);
                    let groups = probe.find_groups();
                    if groups.is_empty() {
                        probe.swap_gems(i, j);
                        continue;
                    }
                    let mut v = 0i32;
                    for g in &groups {
                        v += g.cells.len() as i32;
                        v += match g.special() {
                            SP_JOKER => 30,
                            SP_BOMB => 14,
                            SP_LINE_H | SP_LINE_V => 9,
                            _ => 0,
                        };
                        for &cell in &g.cells {
                            let cc = probe.cells[cell];
                            if goal_kinds.contains(&cc.kind) {
                                v += 3;
                            }
                            if wants_ice && cc.ice > 0 {
                                v += 4;
                            }
                            if cc.special != SP_NONE {
                                v += 7;
                            }
                        }
                        let lowest = g.cells.iter().map(|&x| x / W).max().unwrap_or(0) as i32;
                        v += lowest / 3;
                    }
                    probe.swap_gems(i, j);
                    v
                };
                if best.map_or(true, |(_, _, bv)| value > bv) {
                    best = Some((i, j, value));
                }
            }
        }
        best
    }

    pub fn reshuffle(&mut self, rng: &mut GemRng) {
        let idx: Vec<usize> = (0..N).filter(|&i| self.cells[i].kind < JOKER).collect();
        let mut gems: Vec<(u8, u8)> = idx.iter().map(|&i| (self.cells[i].kind, self.cells[i].special)).collect();
        for _ in 0..200 {
            for k in (1..gems.len()).rev() {
                let j = rng.range_u32(k as u32 + 1) as usize;
                gems.swap(k, j);
            }
            for (n, &i) in idx.iter().enumerate() {
                self.cells[i].kind = gems[n].0;
                self.cells[i].special = gems[n].1;
            }
            if self.find_groups().is_empty() && self.has_move() {
                return;
            }
        }
        for _ in 0..64 {
            for &i in &idx {
                self.cells[i].kind = EMPTY;
                self.cells[i].special = SP_NONE;
            }
            self.fill_without_matches(&idx, rng);
            if self.find_groups().is_empty() && self.has_move() {
                return;
            }
        }
    }

    /// Returns true when the board had no legal move and was reshuffled.
    pub fn ensure_playable(&mut self, rng: &mut GemRng) -> bool {
        if self.has_move() {
            return false;
        }
        self.reshuffle(rng);
        true
    }

    pub fn seed_specials(&mut self, count: u32, lucky_weights: &[u32], rng: &mut GemRng) -> Vec<usize> {
        let mut placed = Vec::new();
        let mut guard = 0;
        while (placed.len() as u32) < count && guard < 200 {
            guard += 1;
            let i = rng.range_u32(N as u32) as usize;
            if self.cells[i].kind >= JOKER || self.cells[i].special != SP_NONE {
                continue;
            }
            self.cells[i].special = match rng.weighted_index(lucky_weights) {
                0 => SP_LINE_H,
                1 => SP_LINE_V,
                _ => SP_BOMB,
            };
            placed.push(i);
        }
        placed
    }
}
