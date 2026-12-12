use crate::board::{Board, Scoring, Step};
use crate::crypto::{seal_profile_hex, unseal_profile_hex, vault};
use crate::rng::GemRng;
use crate::tables::{EndlessConfig, LevelSpec, SealedConfig, GOAL_ICE, GOAL_SPECIALS};
use crate::vm::JesterVm;

pub const BOOSTER_HAMMER: usize = 0;
pub const BOOSTER_SHUFFLE: usize = 1;
pub const BOOSTER_MOVES: usize = 2;

pub const UPGRADE_MAGNET: usize = 0;
pub const UPGRADE_MOVES: usize = 1;
pub const UPGRADE_LUCKY: usize = 2;

const PROFILE_VERSION: u8 = 2;
const MAX_RECORDS: usize = 10;
const MAX_TICK_MS: u64 = 1_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Playing,
    Won,
    Lost,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Playing => "playing",
            Status::Won => "won",
            Status::Lost => "lost",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub kind: u8,
    pub target: u32,
    pub progress: u32,
}

impl Goal {
    fn done(&self) -> bool {
        self.progress >= self.target
    }
}

/// Timed endless run state.
#[derive(Clone, Debug)]
pub struct EndlessState {
    pub time_left_ms: u64,
    pub stage: u32,
    pub palette: Vec<u8>,
    pub started_at: u64,
}

/// One attempt: a campaign level or an endless run. Shared by the live game and the simulator.
#[derive(Clone)]
pub struct Session {
    pub level: u32,
    pub board: Board,
    pub moves_left: u32,
    pub moves_total: u32,
    pub score: u64,
    pub goals: Vec<Goal>,
    pub status: Status,
    pub stars_thresholds: [u64; 3],
    pub gems_cleared: u64,
    pub specials_made: u64,
    pub jokers_made: u64,
    pub ice_broken: u64,
    pub max_combo: u32,
    pub endless: Option<EndlessState>,
}

impl Session {
    pub fn new(spec: &LevelSpec, cfg: &SealedConfig, extra_moves: u32, lucky: u32, rng: &mut GemRng) -> (Session, Vec<usize>) {
        let mut board = Board::generate(&spec.colors, &cfg.spawn_weights, spec.ice_mask, spec.ice_layers, rng);
        let lucky_cells = board.seed_specials(lucky, &cfg.lucky_weights, rng);
        let moves = spec.moves + extra_moves;
        let session = Session {
            level: spec.number,
            board,
            moves_left: moves,
            moves_total: moves,
            score: 0,
            goals: spec.goals.iter().map(|&(kind, target)| Goal { kind, target, progress: 0 }).collect(),
            status: Status::Playing,
            stars_thresholds: spec.stars,
            gems_cleared: 0,
            specials_made: 0,
            jokers_made: 0,
            ice_broken: 0,
            max_combo: 0,
            endless: None,
        };
        (session, lucky_cells)
    }

    pub fn new_endless(cfg: &SealedConfig, lucky: u32, now: u64, rng: &mut GemRng) -> (Session, Vec<usize>) {
        let mut palette: Vec<u8> = (0..8).collect();
        for k in (1..palette.len()).rev() {
            let j = rng.range_u32(k as u32 + 1) as usize;
            palette.swap(k, j);
        }
        palette.truncate(7);
        let e = &cfg.endless;
        let mut board = Board::generate(&palette[..e.colors_for(1)], &cfg.spawn_weights, 0, 0, rng);
        let lucky_cells = board.seed_specials(lucky, &cfg.lucky_weights, rng);
        let session = Session {
            level: 0,
            board,
            moves_left: 0,
            moves_total: 0,
            score: 0,
            goals: Vec::new(),
            status: Status::Playing,
            stars_thresholds: [0; 3],
            gems_cleared: 0,
            specials_made: 0,
            jokers_made: 0,
            ice_broken: 0,
            max_combo: 0,
            endless: Some(EndlessState { time_left_ms: e.start_ms, stage: 1, palette, started_at: now }),
        };
        (session, lucky_cells)
    }

    pub fn is_endless(&self) -> bool {
        self.endless.is_some()
    }

    fn absorb(&mut self, steps: &[Step]) {
        for s in steps {
            self.score += s.gain;
            self.gems_cleared += s.collected.iter().map(|&c| c as u64).sum::<u64>();
            self.specials_made += s.specials_made as u64;
            self.jokers_made += s.jokers_made as u64;
            self.ice_broken += s.ice_cleared as u64;
            self.max_combo = self.max_combo.max(s.combo);
            for g in &mut self.goals {
                let add = match g.kind {
                    GOAL_ICE => s.ice_cleared,
                    GOAL_SPECIALS => s.specials_made,
                    k => s.collected[k as usize],
                };
                g.progress = (g.progress + add).min(g.target);
            }
        }
    }

    pub fn goals_done(&self) -> bool {
        self.goals.iter().all(Goal::done)
    }

    pub fn stars(&self) -> u32 {
        if self.is_endless() || !self.goals_done() {
            return 0;
        }
        1 + (self.score >= self.stars_thresholds[1]) as u32 + (self.score >= self.stars_thresholds[2]) as u32
    }

    pub fn goal_kinds(&self) -> Vec<u8> {
        self.goals.iter().filter(|g| !g.done() && g.kind < GOAL_ICE).map(|g| g.kind).collect()
    }

    pub fn wants_ice(&self) -> bool {
        self.goals.iter().any(|g| g.kind == GOAL_ICE && !g.done())
    }

    /// Applies a resolved campaign move. Returns (shuffled, finale_bonus).
    fn finish_turn(&mut self, steps: &[Step], spent_move: bool, finale_per_move: u64, rng: &mut GemRng) -> (bool, u64) {
        self.absorb(steps);
        if spent_move {
            self.moves_left = self.moves_left.saturating_sub(1);
        }
        if self.goals_done() {
            let finale = self.moves_left as u64 * finale_per_move;
            self.score += finale;
            self.status = Status::Won;
            return (false, finale);
        }
        if self.moves_left == 0 {
            self.status = Status::Lost;
            return (false, 0);
        }
        (self.board.ensure_playable(rng), 0)
    }

    /// Applies a resolved endless move. Returns (shuffled, time_gain_ms, stage_up).
    fn finish_endless_turn(&mut self, steps: &[Step], e: &EndlessConfig, all_weights: &[u32], rng: &mut GemRng) -> (bool, u64, bool) {
        self.absorb(steps);
        let score = self.score;
        let st = self.endless.as_mut().expect("endless session");
        let mut gain = 0u64;
        for s in steps {
            for &size in &s.group_sizes {
                gain += e.per_match_ms + e.per_extra_gem_ms * size.saturating_sub(3) as u64;
            }
            gain += e.special_ms * s.specials_made as u64 + e.joker_ms * s.jokers_made as u64;
            gain += e.cascade_ms * s.combo.saturating_sub(1) as u64;
        }
        gain = gain * e.gain_pct(st.stage) / 100;
        let before = st.time_left_ms;
        st.time_left_ms = (st.time_left_ms + gain).min(e.max_ms);
        let applied = st.time_left_ms - before;
        let mut stage_up = false;
        while score >= e.stage_threshold(st.stage) {
            st.stage += 1;
            stage_up = true;
        }
        if stage_up {
            let colors = e.colors_for(st.stage).min(st.palette.len());
            let palette = st.palette[..colors].to_vec();
            self.board.set_palette(&palette, all_weights);
        }
        (self.board.ensure_playable(rng), applied, stage_up)
    }
}

#[derive(Clone, Default)]
pub struct Events {
    pub action: &'static str,
    pub ok: bool,
    pub error: &'static str,
    pub steps: Vec<Step>,
    pub swap: Option<(usize, usize)>,
    pub shuffled: bool,
    pub lucky_cells: Vec<usize>,
    pub won_now: bool,
    pub lost_now: bool,
    pub stars: u32,
    pub new_best: bool,
    pub reward: u64,
    pub xp_gain: u64,
    pub ranked_up: bool,
    pub rank_reward: u64,
    pub finale_bonus: u64,
    pub time_gain_ms: u64,
    pub stage_up: bool,
    pub endless_over: bool,
    pub record_rank: u32,
}

impl Events {
    fn new(action: &'static str) -> Self {
        Self { action, ok: true, ..Default::default() }
    }
    fn fail(action: &'static str, error: &'static str) -> Self {
        Self { action, ok: false, error, ..Default::default() }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub levels_won: u64,
    pub levels_lost: u64,
    pub gems_cleared: u64,
    pub specials_made: u64,
    pub jokers_made: u64,
    pub best_score: u64,
    pub moves_made: u64,
    pub ice_broken: u64,
    pub best_combo: u64,
    pub endless_games: u64,
    pub endless_best: u64,
    pub endless_best_stage: u64,
    pub boosters_used: u64,
}

impl Stats {
    fn to_array(self) -> [u64; 13] {
        [
            self.levels_won,
            self.levels_lost,
            self.gems_cleared,
            self.specials_made,
            self.jokers_made,
            self.best_score,
            self.moves_made,
            self.ice_broken,
            self.best_combo,
            self.endless_games,
            self.endless_best,
            self.endless_best_stage,
            self.boosters_used,
        ]
    }

    fn from_array(a: [u64; 13]) -> Self {
        Self {
            levels_won: a[0],
            levels_lost: a[1],
            gems_cleared: a[2],
            specials_made: a[3],
            jokers_made: a[4],
            best_score: a[5],
            moves_made: a[6],
            ice_broken: a[7],
            best_combo: a[8],
            endless_games: a[9],
            endless_best: a[10],
            endless_best_stage: a[11],
            boosters_used: a[12],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndlessRecord {
    pub score: u64,
    pub stage: u32,
    pub played_at: u64,
}

pub struct JokerEngine {
    pub cfg: SealedConfig,
    rng: GemRng,
    vm: JesterVm,
    pub coins: u64,
    pub xp: u64,
    pub rank: u32,
    pub best_stars: Vec<u8>,
    pub best_scores: Vec<u64>,
    pub max_unlocked: u32,
    pub inventory: [u32; 3],
    pub upgrade_tiers: [u32; 3],
    pub themes_owned: u32,
    pub theme_selected: u32,
    pub tutorial_seen: bool,
    pub achievements_claimed: u64,
    pub records: Vec<EndlessRecord>,
    pub stats: Stats,
    pub session: Option<Session>,
    pub events: Events,
}

impl JokerEngine {
    pub fn new(profile_hex: Option<&str>) -> Self {
        let cfg = SealedConfig::load();
        let mut eng = Self::fresh(cfg);
        if let Some(hex) = profile_hex {
            if !hex.is_empty() && !eng.import_sealed_profile(hex) {
                let cfg = eng.cfg.clone();
                eng = Self::fresh(cfg);
            }
        }
        eng
    }

    fn fresh(cfg: SealedConfig) -> Self {
        let levels = cfg.level_count as usize;
        let boosters = cfg.starting_boosters;
        Self {
            coins: cfg.starting_coins,
            xp: 0,
            rank: 1,
            best_stars: vec![0; levels],
            best_scores: vec![0; levels],
            max_unlocked: 1,
            inventory: [boosters; 3],
            upgrade_tiers: [0; 3],
            themes_owned: 1,
            theme_selected: 0,
            tutorial_seen: false,
            achievements_claimed: 0,
            records: Vec::new(),
            stats: Stats::default(),
            session: None,
            events: Events::new("init"),
            rng: GemRng::from_os_entropy(),
            vm: JesterVm::new(),
            cfg,
        }
    }

    fn scoring(&self) -> Scoring {
        scoring_of(&self.cfg)
    }

    // ---- VM-backed formulas ----

    pub fn upgrade_price(&mut self, track: usize) -> u64 {
        let t = self.cfg.upgrades[track];
        let tier = self.upgrade_tiers[track] as u64;
        self.vm.exec_sealed(vault::VM_PROG_SHOP_PRICE, vault::VM_PROG_SHOP_PRICE_TAG, &[t.base, t.growth_pct, tier])
    }

    pub(crate) fn extra_moves_for(&mut self, tier: u32) -> u32 {
        self.vm.exec_sealed(vault::VM_PROG_EXTRA_MOVES, vault::VM_PROG_EXTRA_MOVES_TAG, &[tier as u64]) as u32
    }

    pub(crate) fn lucky_for(&mut self, tier: u32) -> u32 {
        self.vm.exec_sealed(vault::VM_PROG_LUCKY, vault::VM_PROG_LUCKY_TAG, &[tier as u64]) as u32
    }

    fn coin_reward(&mut self, base: u64, stars: u32) -> u64 {
        let tier = self.upgrade_tiers[UPGRADE_MAGNET] as u64;
        self.vm.exec_sealed(vault::VM_PROG_COIN_REWARD, vault::VM_PROG_COIN_REWARD_TAG, &[base, tier, stars as u64])
    }

    fn xp_gain(&mut self, level: u32, stars: u32, won: bool) -> u64 {
        self.vm.exec_sealed(vault::VM_PROG_XP_GAIN, vault::VM_PROG_XP_GAIN_TAG, &[level as u64, stars as u64, won as u64])
    }

    fn rank_for_xp(&self, xp: u64) -> u32 {
        (self.cfg.xp_ranks.iter().filter(|&&t| xp >= t).count() as u32).clamp(1, self.cfg.rank_count)
    }

    fn rank_reward(rank: u32) -> u64 {
        50 + rank as u64 * 25
    }

    fn add_xp(&mut self, amount: u64) {
        self.xp += amount;
        let new_rank = self.rank_for_xp(self.xp);
        while self.rank < new_rank {
            self.rank += 1;
            let bonus = Self::rank_reward(self.rank);
            self.coins += bonus;
            self.events.ranked_up = true;
            self.events.rank_reward += bonus;
        }
    }

    // ---- Actions ----

    pub fn start_level(&mut self, number: u32) {
        if number == 0 || number > self.cfg.level_count {
            self.events = Events::fail("start_level", "invalid_level");
            return;
        }
        if number > self.max_unlocked {
            self.events = Events::fail("start_level", "locked");
            return;
        }
        let spec = self.cfg.level(number).cloned().expect("level exists");
        let extra = self.extra_moves_for(self.upgrade_tiers[UPGRADE_MOVES]);
        let lucky = self.lucky_for(self.upgrade_tiers[UPGRADE_LUCKY]);
        let (session, lucky_cells) = Session::new(&spec, &self.cfg, extra, lucky, &mut self.rng);
        self.session = Some(session);
        self.events = Events::new("start_level");
        self.events.lucky_cells = lucky_cells;
    }

    /// Starts a timed endless run. `now` is the unix time used to date the record.
    pub fn start_endless(&mut self, now: u64) {
        let lucky = self.lucky_for(self.upgrade_tiers[UPGRADE_LUCKY]);
        let (session, lucky_cells) = Session::new_endless(&self.cfg, lucky, now, &mut self.rng);
        self.session = Some(session);
        self.events = Events::new("start_endless");
        self.events.lucky_cells = lucky_cells;
    }

    /// Leaving a running endless game banks it like a time-out, so the score still counts as a record.
    pub fn quit_level(&mut self) {
        self.events = Events::new("quit_level");
        if let Some(s) = self.session.as_mut() {
            if s.status == Status::Playing {
                if s.is_endless() {
                    if s.score > 0 {
                        s.status = Status::Lost;
                        self.settle_outcome();
                    }
                } else if s.moves_left < s.moves_total {
                    self.stats.levels_lost += 1;
                }
            }
        }
        self.session = None;
    }

    fn playing_session(&mut self, action: &'static str) -> bool {
        match &self.session {
            None => {
                self.events = Events::fail(action, "no_session");
                false
            }
            Some(s) if s.status != Status::Playing => {
                self.events = Events::fail(action, "not_playing");
                false
            }
            _ => true,
        }
    }

    fn resolve_turn(&mut self, action: &'static str, steps: Vec<Step>, spent_move: bool) {
        let mut ev = Events::new(action);
        let session = self.session.as_mut().expect("session");
        if session.is_endless() {
            let (shuffled, gain, stage_up) = session.finish_endless_turn(&steps, &self.cfg.endless, &self.cfg.spawn_weights, &mut self.rng);
            ev.shuffled = shuffled;
            ev.time_gain_ms = gain;
            ev.stage_up = stage_up;
        } else {
            let (shuffled, finale) = session.finish_turn(&steps, spent_move, self.cfg.finale_per_move, &mut self.rng);
            ev.shuffled = shuffled;
            ev.finale_bonus = finale;
        }
        ev.steps = steps;
        let swap = self.events.swap;
        self.events = ev;
        self.events.swap = swap;
        self.settle_outcome();
    }

    pub fn swap(&mut self, a: u32, b: u32) {
        if !self.playing_session("swap") {
            return;
        }
        let sc = self.scoring();
        let session = self.session.as_mut().unwrap();
        match session.board.try_swap(a as usize, b as usize, &mut self.rng, &sc) {
            None => {
                self.events = Events::fail("swap", "invalid_swap");
                self.events.swap = Some((a as usize, b as usize));
            }
            Some(steps) => {
                self.events.swap = Some((a as usize, b as usize));
                self.stats.moves_made += 1;
                self.resolve_turn("swap", steps, true);
            }
        }
    }

    pub fn use_hammer(&mut self, cell: u32) {
        if !self.playing_session("hammer") {
            return;
        }
        if self.inventory[BOOSTER_HAMMER] == 0 {
            self.events = Events::fail("hammer", "no_booster");
            return;
        }
        let sc = self.scoring();
        let session = self.session.as_mut().unwrap();
        let Some(steps) = session.board.hammer(cell as usize, &mut self.rng, &sc) else {
            self.events = Events::fail("hammer", "invalid_cell");
            return;
        };
        self.inventory[BOOSTER_HAMMER] -= 1;
        self.stats.boosters_used += 1;
        self.events.swap = None;
        self.resolve_turn("hammer", steps, false);
    }

    pub fn use_shuffle(&mut self) {
        if !self.playing_session("shuffle") {
            return;
        }
        if self.inventory[BOOSTER_SHUFFLE] == 0 {
            self.events = Events::fail("shuffle", "no_booster");
            return;
        }
        self.inventory[BOOSTER_SHUFFLE] -= 1;
        self.stats.boosters_used += 1;
        let session = self.session.as_mut().unwrap();
        session.board.reshuffle(&mut self.rng);
        self.events = Events::new("shuffle");
        self.events.shuffled = true;
    }

    /// +moves booster (campaign) or +time booster (endless). Also revives a lost campaign attempt.
    pub fn use_extra_moves(&mut self) {
        let Some(session) = self.session.as_mut() else {
            self.events = Events::fail("extra_moves", "no_session");
            return;
        };
        if session.status == Status::Won || (session.is_endless() && session.status != Status::Playing) {
            self.events = Events::fail("extra_moves", "not_playing");
            return;
        }
        if self.inventory[BOOSTER_MOVES] == 0 {
            self.events = Events::fail("extra_moves", "no_booster");
            return;
        }
        self.inventory[BOOSTER_MOVES] -= 1;
        self.stats.boosters_used += 1;
        let mut ev = Events::new("extra_moves");
        if let Some(st) = session.endless.as_mut() {
            let before = st.time_left_ms;
            st.time_left_ms = (st.time_left_ms + self.cfg.endless.booster_time_ms).min(self.cfg.endless.max_ms);
            ev.time_gain_ms = st.time_left_ms - before;
        } else {
            let amount = self.cfg.moves_booster_amount;
            session.moves_left += amount;
            session.moves_total += amount;
            session.status = Status::Playing;
            session.board.ensure_playable(&mut self.rng);
        }
        self.events = ev;
    }

    /// Advances the endless timer by wall-clock time measured in Swift.
    pub fn tick(&mut self, elapsed_ms: u64) -> String {
        let mut ended = false;
        if let Some(s) = self.session.as_mut() {
            if s.status == Status::Playing {
                if let Some(st) = s.endless.as_mut() {
                    st.time_left_ms = st.time_left_ms.saturating_sub(elapsed_ms.min(MAX_TICK_MS));
                    if st.time_left_ms == 0 {
                        s.status = Status::Lost;
                        ended = true;
                    }
                }
            }
        }
        if ended {
            self.events = Events::new("time_up");
            self.settle_outcome();
        }
        let left = self.session.as_ref().and_then(|s| s.endless.as_ref()).map_or(0, |e| e.time_left_ms);
        format!("{{\"time_left_ms\":{},\"ended\":{}}}", left, ended)
    }

    pub fn hint(&self) -> Option<(usize, usize)> {
        let s = self.session.as_ref()?;
        if s.status != Status::Playing {
            return None;
        }
        s.board.best_move(&s.goal_kinds(), s.wants_ice()).map(|(a, b, _)| (a, b))
    }

    fn absorb_stats(&mut self) {
        let Some(s) = self.session.as_ref() else { return };
        self.stats.gems_cleared += s.gems_cleared;
        self.stats.specials_made += s.specials_made;
        self.stats.jokers_made += s.jokers_made;
        self.stats.ice_broken += s.ice_broken;
        self.stats.best_combo = self.stats.best_combo.max(s.max_combo as u64);
    }

    fn settle_outcome(&mut self) {
        let Some(session) = self.session.as_ref() else { return };
        if session.status == Status::Playing {
            return;
        }
        if session.is_endless() {
            self.settle_endless();
            return;
        }
        let (status, level, score, stars) = (session.status, session.level, session.score, session.stars());
        let idx = level as usize - 1;
        self.absorb_stats();
        if status == Status::Won {
            self.events.won_now = true;
            self.events.stars = stars;
            if stars as u8 > self.best_stars[idx] || score > self.best_scores[idx] {
                self.events.new_best = true;
            }
            self.best_stars[idx] = self.best_stars[idx].max(stars as u8);
            self.best_scores[idx] = self.best_scores[idx].max(score);
            let base = self.cfg.levels[idx].reward;
            let reward = self.coin_reward(base, stars);
            self.coins += reward;
            self.events.reward = reward;
            let xp = self.xp_gain(level, stars, true);
            self.events.xp_gain = xp;
            self.add_xp(xp);
            if level == self.max_unlocked && level < self.cfg.level_count {
                self.max_unlocked = level + 1;
            }
            self.stats.levels_won += 1;
            self.stats.best_score = self.stats.best_score.max(score);
        } else {
            self.events.lost_now = true;
            let xp = self.xp_gain(level, 0, false);
            self.events.xp_gain = xp;
            self.add_xp(xp);
            self.stats.levels_lost += 1;
        }
    }

    fn settle_endless(&mut self) {
        let Some(session) = self.session.as_ref() else { return };
        let Some(st) = session.endless.as_ref() else { return };
        let e = self.cfg.endless;
        let (score, stage, started) = (session.score, st.stage, st.started_at);
        self.absorb_stats();
        self.events.endless_over = true;
        self.events.lost_now = true;
        self.events.new_best = score > self.stats.endless_best;
        let magnet = 100 + self.upgrade_tiers[UPGRADE_MAGNET] as u64 * 5;
        let reward = score / e.coin_div.max(1) * magnet / 100;
        self.coins += reward;
        self.events.reward = reward;
        let xp = if score > 0 { (score / e.xp_div.max(1)).min(e.max_xp) + 10 } else { 0 };
        self.events.xp_gain = xp;
        self.add_xp(xp);
        self.stats.endless_games += 1;
        self.stats.endless_best = self.stats.endless_best.max(score);
        self.stats.endless_best_stage = self.stats.endless_best_stage.max(stage as u64);
        if score > 0 {
            let rec = EndlessRecord { score, stage, played_at: started };
            let pos = self.records.iter().position(|r| score > r.score).unwrap_or(self.records.len());
            if pos < MAX_RECORDS {
                self.records.insert(pos, rec);
                self.records.truncate(MAX_RECORDS);
                self.events.record_rank = pos as u32 + 1;
            }
        }
    }

    pub fn buy_booster(&mut self, kind: u32) {
        let k = kind as usize;
        if k > BOOSTER_MOVES {
            self.events = Events::fail("buy_booster", "invalid_item");
            return;
        }
        let price = self.cfg.booster_prices[k];
        if self.coins < price {
            self.events = Events::fail("buy_booster", "not_enough_coins");
            return;
        }
        self.coins -= price;
        self.inventory[k] += 1;
        self.events = Events::new("buy_booster");
    }

    pub fn buy_upgrade(&mut self, track: u32) {
        let t = track as usize;
        if t > UPGRADE_LUCKY {
            self.events = Events::fail("buy_upgrade", "invalid_item");
            return;
        }
        if self.upgrade_tiers[t] >= self.cfg.upgrade_tiers {
            self.events = Events::fail("buy_upgrade", "max_tier");
            return;
        }
        let price = self.upgrade_price(t);
        if self.coins < price {
            self.events = Events::fail("buy_upgrade", "not_enough_coins");
            return;
        }
        self.coins -= price;
        self.upgrade_tiers[t] += 1;
        self.events = Events::new("buy_upgrade");
    }

    pub fn buy_theme(&mut self, id: u32) {
        let Some(&(_, price)) = self.cfg.themes.iter().find(|t| t.0 == id) else {
            self.events = Events::fail("buy_theme", "invalid_item");
            return;
        };
        if self.themes_owned & (1 << id) != 0 {
            self.events = Events::fail("buy_theme", "owned");
            return;
        }
        if self.coins < price {
            self.events = Events::fail("buy_theme", "not_enough_coins");
            return;
        }
        self.coins -= price;
        self.themes_owned |= 1 << id;
        self.theme_selected = id;
        self.events = Events::new("buy_theme");
    }

    pub fn select_theme(&mut self, id: u32) {
        if id >= 32 || self.themes_owned & (1 << id) == 0 {
            self.events = Events::fail("select_theme", "not_owned");
            return;
        }
        self.theme_selected = id;
        self.events = Events::new("select_theme");
    }

    // ---- Achievements ----

    pub fn metric(&self, id: u32) -> u64 {
        let s = &self.stats;
        match id {
            0 => self.best_stars.iter().filter(|&&x| x > 0).count() as u64,
            1 => self.best_stars.iter().map(|&x| x as u64).sum(),
            2 => s.gems_cleared,
            3 => s.specials_made,
            4 => s.jokers_made,
            5 => s.ice_broken,
            6 => s.best_combo,
            7 => s.endless_games,
            8 => s.endless_best,
            9 => s.endless_best_stage,
            10 => self.rank as u64,
            11 => self.upgrade_tiers.iter().map(|&t| t as u64).sum(),
            12 => self.themes_owned.count_ones() as u64,
            13 => s.boosters_used,
            _ => 0,
        }
    }

    fn achievement_ready(&self, idx: usize) -> bool {
        let a = self.cfg.achievements[idx];
        self.achievements_claimed & (1 << idx) == 0 && self.metric(a.metric) >= a.threshold
    }

    pub fn claim_achievement(&mut self, id: u32) {
        let idx = id as usize;
        if idx >= self.cfg.achievements.len() {
            self.events = Events::fail("claim", "invalid_item");
            return;
        }
        if self.achievements_claimed & (1 << idx) != 0 {
            self.events = Events::fail("claim", "claimed");
            return;
        }
        if !self.achievement_ready(idx) {
            self.events = Events::fail("claim", "not_ready");
            return;
        }
        self.achievements_claimed |= 1 << idx;
        let reward = self.cfg.achievements[idx].reward;
        self.coins += reward;
        self.events = Events::new("claim");
        self.events.reward = reward;
    }

    pub fn mark_tutorial_seen(&mut self) {
        self.tutorial_seen = true;
        self.events = Events::new("tutorial");
    }

    pub fn reset_progress(&mut self) {
        let cfg = self.cfg.clone();
        *self = Self::fresh(cfg);
        self.tutorial_seen = true;
        self.events = Events::new("reset");
    }

    // ---- Odds simulator ----

    /// Plays `runs` attempts of a level with a greedy bot using the player's current upgrades.
    pub fn simulate_level(&mut self, number: u32, runs: u32) -> String {
        let Some(spec) = self.cfg.level(number).cloned() else {
            return "{}".to_string();
        };
        let runs = runs.clamp(1, 500);
        let extra = self.extra_moves_for(self.upgrade_tiers[UPGRADE_MOVES]);
        let lucky = self.lucky_for(self.upgrade_tiers[UPGRADE_LUCKY]);
        let r = simulate(&self.cfg, &spec, runs, extra, lucky, self.rng.next_u64());
        format!(
            "{{\"level\":{},\"runs\":{},\"wins\":{},\"win_pct\":{:.1},\"avg_stars\":{:.2},\"avg_score\":{},\"avg_moves_left\":{:.1},\"star_dist\":[{},{},{},{}]}}",
            number,
            runs,
            r.wins,
            r.wins as f64 * 100.0 / runs as f64,
            r.total_stars as f64 / runs as f64,
            r.total_score / runs as u64,
            r.total_moves_left as f64 / r.wins.max(1) as f64,
            r.star_dist[0],
            r.star_dist[1],
            r.star_dist[2],
            r.star_dist[3]
        )
    }

    // ---- Profile codec ----

    pub fn export_sealed_profile(&self) -> String {
        let mut buf = Vec::with_capacity(512);
        buf.push(PROFILE_VERSION);
        buf.push(self.tutorial_seen as u8);
        buf.extend_from_slice(&self.coins.to_le_bytes());
        buf.extend_from_slice(&self.xp.to_le_bytes());
        buf.extend_from_slice(&self.rank.to_le_bytes());
        buf.extend_from_slice(&self.max_unlocked.to_le_bytes());
        buf.push(self.best_stars.len() as u8);
        buf.extend_from_slice(&self.best_stars);
        for v in &self.best_scores {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        for v in self.inventory.iter().chain(self.upgrade_tiers.iter()) {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        buf.extend_from_slice(&self.themes_owned.to_le_bytes());
        buf.extend_from_slice(&self.theme_selected.to_le_bytes());
        buf.extend_from_slice(&self.achievements_claimed.to_le_bytes());
        for v in self.stats.to_array() {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        buf.push(self.records.len() as u8);
        for r in &self.records {
            buf.extend_from_slice(&r.score.to_le_bytes());
            buf.extend_from_slice(&r.stage.to_le_bytes());
            buf.extend_from_slice(&r.played_at.to_le_bytes());
        }
        seal_profile_hex(&buf)
    }

    pub fn import_sealed_profile(&mut self, hex: &str) -> bool {
        let Some(buf) = unseal_profile_hex(hex) else {
            return false;
        };
        let mut r = Reader { buf: &buf, pos: 0 };
        if r.u8() != Some(PROFILE_VERSION) {
            return false;
        }
        let Some(p) = read_profile(&mut r) else {
            return false;
        };
        let levels = self.cfg.level_count as usize;
        self.tutorial_seen = p.tutorial;
        self.coins = p.coins;
        self.xp = p.xp;
        self.rank = p.rank.clamp(1, self.cfg.rank_count);
        self.max_unlocked = p.max_unlocked.clamp(1, self.cfg.level_count);
        self.best_stars = (0..levels).map(|i| p.stars.get(i).copied().unwrap_or(0).min(3)).collect();
        self.best_scores = (0..levels).map(|i| p.scores.get(i).copied().unwrap_or(0)).collect();
        self.inventory = [p.nums[0], p.nums[1], p.nums[2]];
        self.upgrade_tiers = [p.nums[3], p.nums[4], p.nums[5]].map(|t| t.min(self.cfg.upgrade_tiers));
        self.themes_owned = p.owned | 1;
        self.theme_selected = if self.themes_owned & (1 << p.selected.min(31)) != 0 { p.selected } else { 0 };
        self.achievements_claimed = p.claimed;
        self.stats = Stats::from_array(p.stats);
        self.records = p.records;
        self.records.truncate(MAX_RECORDS);
        true
    }

    // ---- JSON ----

    pub fn to_state_json(&mut self) -> String {
        let mut j = String::with_capacity(16384);
        let rank_curr = self.cfg.xp_ranks.get(self.rank as usize - 1).copied().unwrap_or(0);
        let rank_next = self.cfg.xp_ranks.get(self.rank as usize).copied().unwrap_or(rank_curr);
        j.push_str(&format!(
            "{{\"coins\":{},\"xp\":{},\"rank\":{},\"rank_count\":{},\"rank_xp_curr\":{},\"rank_xp_next\":{},\"tutorial_seen\":{},\"max_unlocked\":{},",
            self.coins,
            self.xp,
            self.rank,
            self.cfg.rank_count,
            rank_curr,
            rank_next,
            self.tutorial_seen,
            self.max_unlocked
        ));

        j.push_str("\"levels\":[");
        for (i, spec) in self.cfg.levels.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            j.push_str(&format!(
                "{{\"n\":{},\"stars\":{},\"best\":{},\"unlocked\":{},\"moves\":{},\"colors\":{},\"ice\":{},\"reward\":{},\"goals\":{}}}",
                spec.number,
                self.best_stars[i],
                self.best_scores[i],
                spec.number <= self.max_unlocked,
                spec.moves,
                spec.colors.len(),
                spec.ice_mask != 0,
                spec.reward,
                json_pairs(&spec.goals.iter().map(|&(k, c)| (k as u64, c as u64)).collect::<Vec<_>>())
            ));
        }
        j.push_str("],");

        j.push_str(&format!(
            "\"inventory\":[{},{},{}],\"booster_prices\":[{},{},{}],\"moves_booster_amount\":{},\"time_booster_sec\":{},",
            self.inventory[0],
            self.inventory[1],
            self.inventory[2],
            self.cfg.booster_prices[0],
            self.cfg.booster_prices[1],
            self.cfg.booster_prices[2],
            self.cfg.moves_booster_amount,
            self.cfg.endless.booster_time_ms / 1000
        ));

        j.push_str("\"upgrades\":[");
        for t in 0..3 {
            if t > 0 {
                j.push(',');
            }
            let tier = self.upgrade_tiers[t];
            let price = self.upgrade_price(t);
            let (value, next) = match t {
                UPGRADE_MAGNET => (tier * 5, (tier + 1).min(self.cfg.upgrade_tiers) * 5),
                UPGRADE_MOVES => (self.extra_moves_for(tier), self.extra_moves_for((tier + 1).min(self.cfg.upgrade_tiers))),
                _ => (self.lucky_for(tier), self.lucky_for((tier + 1).min(self.cfg.upgrade_tiers))),
            };
            j.push_str(&format!(
                "{{\"id\":{},\"tier\":{},\"max\":{},\"price\":{},\"value\":{},\"next_value\":{}}}",
                t, tier, self.cfg.upgrade_tiers, price, value, next
            ));
        }
        j.push_str("],");

        j.push_str("\"themes\":[");
        for (i, &(id, price)) in self.cfg.themes.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            j.push_str(&format!(
                "{{\"id\":{},\"price\":{},\"owned\":{},\"selected\":{}}}",
                id,
                price,
                self.themes_owned & (1 << id) != 0,
                self.theme_selected == id
            ));
        }
        j.push_str("],");

        let mut ready = 0;
        j.push_str("\"achievements\":[");
        for (i, a) in self.cfg.achievements.iter().enumerate() {
            if i > 0 {
                j.push(',');
            }
            let claimed = self.achievements_claimed & (1 << i) != 0;
            let progress = self.metric(a.metric);
            if !claimed && progress >= a.threshold {
                ready += 1;
            }
            j.push_str(&format!(
                "{{\"id\":{},\"metric\":{},\"threshold\":{},\"progress\":{},\"reward\":{},\"claimed\":{}}}",
                i,
                a.metric,
                a.threshold,
                progress.min(a.threshold),
                a.reward,
                claimed
            ));
        }
        j.push_str(&format!("],\"achievements_ready\":{},", ready));

        j.push_str("\"records\":[");
        j.push_str(&join(self.records.iter().map(|r| format!("[{},{},{}]", r.score, r.stage, r.played_at))));
        j.push_str("],");

        let s = self.stats;
        let total_stars: u32 = self.best_stars.iter().map(|&x| x as u32).sum();
        j.push_str(&format!(
            "\"stats\":{{\"levels_won\":{},\"levels_lost\":{},\"gems_cleared\":{},\"specials_made\":{},\"jokers_made\":{},\"best_score\":{},\"moves_made\":{},\"total_stars\":{},\"ice_broken\":{},\"best_combo\":{},\"endless_games\":{},\"endless_best\":{},\"endless_best_stage\":{},\"boosters_used\":{}}},",
            s.levels_won,
            s.levels_lost,
            s.gems_cleared,
            s.specials_made,
            s.jokers_made,
            s.best_score,
            s.moves_made,
            total_stars,
            s.ice_broken,
            s.best_combo,
            s.endless_games,
            s.endless_best,
            s.endless_best_stage,
            s.boosters_used
        ));

        match &self.session {
            None => j.push_str("\"session\":null,"),
            Some(ss) => {
                j.push_str(&format!(
                    "\"session\":{{\"mode\":\"{}\",\"level\":{},\"status\":\"{}\",\"moves_left\":{},\"moves_total\":{},\"score\":{},\"stars\":{},\"max_combo\":{},\"thresholds\":[{},{},{}],",
                    if ss.is_endless() { "endless" } else { "campaign" },
                    ss.level,
                    ss.status.as_str(),
                    ss.moves_left,
                    ss.moves_total,
                    ss.score,
                    ss.stars(),
                    ss.max_combo,
                    ss.stars_thresholds[0],
                    ss.stars_thresholds[1],
                    ss.stars_thresholds[2]
                ));
                if let Some(st) = &ss.endless {
                    let e = &self.cfg.endless;
                    j.push_str(&format!(
                        "\"endless\":{{\"time_left_ms\":{},\"time_max_ms\":{},\"stage\":{},\"stage_from\":{},\"stage_to\":{},\"gain_pct\":{},\"best\":{}}},",
                        st.time_left_ms,
                        e.max_ms,
                        st.stage,
                        if st.stage <= 1 { 0 } else { e.stage_threshold(st.stage - 1) },
                        e.stage_threshold(st.stage),
                        e.gain_pct(st.stage),
                        self.stats.endless_best
                    ));
                } else {
                    j.push_str("\"endless\":null,");
                }
                j.push_str("\"goals\":[");
                for (i, g) in ss.goals.iter().enumerate() {
                    if i > 0 {
                        j.push(',');
                    }
                    j.push_str(&format!("[{},{},{}]", g.kind, g.target, g.progress));
                }
                j.push_str("],\"colors\":[");
                j.push_str(&join(ss.board.colors.iter().map(|c| c.to_string())));
                j.push_str("],\"board\":[");
                j.push_str(&join(ss.board.cells.iter().map(|c| format!("[{},{},{}]", c.kind, c.special, c.ice))));
                j.push_str("]},");
            }
        }

        let e = &self.events;
        j.push_str(&format!(
            "\"events\":{{\"action\":\"{}\",\"ok\":{},\"error\":\"{}\",\"shuffled\":{},\"won_now\":{},\"lost_now\":{},\"stars\":{},\"new_best\":{},\"reward\":{},\"xp_gain\":{},\"ranked_up\":{},\"rank_reward\":{},\"finale_bonus\":{},\"time_gain_ms\":{},\"stage_up\":{},\"endless_over\":{},\"record_rank\":{},",
            e.action,
            e.ok,
            e.error,
            e.shuffled,
            e.won_now,
            e.lost_now,
            e.stars,
            e.new_best,
            e.reward,
            e.xp_gain,
            e.ranked_up,
            e.rank_reward,
            e.finale_bonus,
            e.time_gain_ms,
            e.stage_up,
            e.endless_over,
            e.record_rank
        ));
        match e.swap {
            Some((a, b)) => j.push_str(&format!("\"swap\":[{},{}],", a, b)),
            None => j.push_str("\"swap\":null,"),
        }
        j.push_str("\"lucky\":[");
        j.push_str(&join(e.lucky_cells.iter().map(|c| c.to_string())));
        j.push_str("],\"steps\":[");
        j.push_str(&join(e.steps.iter().map(step_json)));
        j.push_str("]}}");
        j
    }

    pub fn hint_json(&self) -> String {
        match self.hint() {
            Some((a, b)) => format!("{{\"a\":{},\"b\":{}}}", a, b),
            None => "{}".to_string(),
        }
    }

    pub fn get_sealed_meta(&self, kind: u32) -> String {
        let meta = crate::tables::AppMeta::load();
        match kind {
            1 => meta.privacy_url,
            2 => meta.support_url,
            3 => meta.bundle_id,
            4 => meta.sku,
            5 => meta.apple_id,
            6 => meta.app_name,
            7 => meta.subtitle,
            _ => String::new(),
        }
    }

    pub fn probability_tables_json(&self) -> String {
        let cfg = &self.cfg;
        let mut j = String::from("{\"spawn\":[");
        let rows: Vec<String> = [5usize, 6, 7]
            .iter()
            .map(|&n| {
                let total: u32 = cfg.spawn_weights.iter().take(n).sum();
                let pct = cfg.spawn_weights.first().copied().unwrap_or(0) as f64 * 100.0 / total.max(1) as f64;
                format!("{{\"colors\":{},\"pct_each\":{:.2}}}", n, pct)
            })
            .collect();
        j.push_str(&rows.join(","));
        let lw_total: u32 = cfg.lucky_weights.iter().sum();
        j.push_str(&format!(
            "],\"special_spawn_pct\":{:.2},\"lucky_pct\":[{:.1},{:.1},{:.1}],",
            cfg.special_spawn_bps as f64 / 100.0,
            cfg.lucky_weights[0] as f64 * 100.0 / lw_total.max(1) as f64,
            cfg.lucky_weights[1] as f64 * 100.0 / lw_total.max(1) as f64,
            cfg.lucky_weights[2] as f64 * 100.0 / lw_total.max(1) as f64
        ));
        j.push_str(&format!(
            "\"score\":{{\"gem\":{},\"line\":{},\"bomb\":{},\"joker\":{},\"combo_swap\":{},\"ice\":{},\"finale_per_move\":{}}},",
            cfg.base_gem_score, cfg.line_bonus, cfg.bomb_bonus, cfg.joker_bonus, cfg.combo_swap_bonus, cfg.ice_score, cfg.finale_per_move
        ));
        let e = &cfg.endless;
        j.push_str(&format!(
            "\"endless\":{{\"start_ms\":{},\"max_ms\":{},\"per_match_ms\":{},\"per_extra_gem_ms\":{},\"special_ms\":{},\"joker_ms\":{},\"cascade_ms\":{},\"booster_ms\":{},\"coin_div\":{},\"stages\":[{}]}},",
            e.start_ms,
            e.max_ms,
            e.per_match_ms,
            e.per_extra_gem_ms,
            e.special_ms,
            e.joker_ms,
            e.cascade_ms,
            e.booster_time_ms,
            e.coin_div,
            join((1..=12u32).map(|s| format!(
                "[{},{},{},{}]",
                s,
                if s == 1 { 0 } else { e.stage_threshold(s - 1) },
                e.colors_for(s),
                e.gain_pct(s)
            )))
        ));
        j.push_str("\"levels\":[");
        j.push_str(&join(cfg.levels.iter().map(|l| {
            format!(
                "{{\"n\":{},\"moves\":{},\"colors\":{},\"goals\":{},\"ice_cells\":{},\"ice_layers\":{},\"stars\":[{},{},{}],\"reward\":{}}}",
                l.number,
                l.moves,
                l.colors.len(),
                json_pairs(&l.goals.iter().map(|&(k, c)| (k as u64, c as u64)).collect::<Vec<_>>()),
                l.ice_mask.count_ones(),
                l.ice_layers,
                l.stars[0],
                l.stars[1],
                l.stars[2],
                l.reward
            )
        })));
        j.push_str("],\"ranks\":[");
        j.push_str(&join(cfg.xp_ranks.iter().enumerate().map(|(i, &xp)| format!("[{},{},{}]", i + 1, xp, Self::rank_reward(i as u32 + 1)))));
        j.push_str("]}");
        j
    }
}

struct ProfileData {
    tutorial: bool,
    coins: u64,
    xp: u64,
    rank: u32,
    max_unlocked: u32,
    stars: Vec<u8>,
    scores: Vec<u64>,
    nums: [u32; 6],
    owned: u32,
    selected: u32,
    claimed: u64,
    stats: [u64; 13],
    records: Vec<EndlessRecord>,
}

fn read_profile(r: &mut Reader) -> Option<ProfileData> {
    let tutorial = r.u8()? != 0;
    let coins = r.u64()?;
    let xp = r.u64()?;
    let rank = r.u32()?;
    let max_unlocked = r.u32()?;
    let n = r.u8()? as usize;
    let stars = r.bytes(n)?.to_vec();
    let mut scores = Vec::with_capacity(n);
    for _ in 0..n {
        scores.push(r.u64()?);
    }
    let mut nums = [0u32; 6];
    for v in &mut nums {
        *v = r.u32()?;
    }
    let owned = r.u32()?;
    let selected = r.u32()?;
    let claimed = r.u64()?;
    let mut stats = [0u64; 13];
    for v in &mut stats {
        *v = r.u64()?;
    }
    let count = r.u8()? as usize;
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        records.push(EndlessRecord { score: r.u64()?, stage: r.u32()?, played_at: r.u64()? });
    }
    Some(ProfileData { tutorial, coins, xp, rank, max_unlocked, stars, scores, nums, owned, selected, claimed, stats, records })
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.buf.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(out)
    }
    fn u8(&mut self) -> Option<u8> {
        self.bytes(1).map(|b| b[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.bytes(4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    }
    fn u64(&mut self) -> Option<u64> {
        self.bytes(8).map(|b| u64::from_le_bytes(b.try_into().unwrap()))
    }
}

fn join<I: Iterator<Item = String>>(it: I) -> String {
    it.collect::<Vec<_>>().join(",")
}

fn json_pairs(pairs: &[(u64, u64)]) -> String {
    format!("[{}]", join(pairs.iter().map(|(a, b)| format!("[{},{}]", a, b))))
}

fn step_json(s: &Step) -> String {
    format!(
        "{{\"blasts\":[{}],\"cleared\":[{}],\"created\":[{}],\"falls\":[{}],\"spawns\":[{}],\"ice\":[{}],\"gain\":{},\"combo\":{}}}",
        join(s.blasts.iter().map(|(i, sp)| format!("[{},{}]", i, sp))),
        join(s.cleared.iter().map(|i| i.to_string())),
        join(s.created.iter().map(|(i, k, sp)| format!("[{},{},{}]", i, k, sp))),
        join(s.falls.iter().map(|(a, b)| format!("[{},{}]", a, b))),
        join(s.spawns.iter().map(|(i, k, sp, d)| format!("[{},{},{},{}]", i, k, sp, d))),
        join(s.ice_hits.iter().map(|(i, left)| format!("[{},{}]", i, left))),
        s.gain,
        s.combo
    )
}

fn scoring_of(cfg: &SealedConfig) -> Scoring {
    Scoring {
        base: cfg.base_gem_score,
        line: cfg.line_bonus,
        bomb: cfg.bomb_bonus,
        joker: cfg.joker_bonus,
        combo_swap: cfg.combo_swap_bonus,
        ice: cfg.ice_score,
        special_spawn_bps: cfg.special_spawn_bps,
        cascade_cap: cfg.cascade_cap,
    }
}

#[derive(Default, Debug)]
pub struct SimResult {
    pub wins: u32,
    pub total_stars: u32,
    pub total_score: u64,
    pub total_moves_left: u64,
    pub star_dist: [u32; 4],
}

pub fn simulate(cfg: &SealedConfig, spec: &LevelSpec, runs: u32, extra_moves: u32, lucky: u32, seed: u64) -> SimResult {
    let mut rng = GemRng::from_seed(seed);
    let sc = scoring_of(cfg);
    let mut res = SimResult::default();
    for _ in 0..runs {
        let (mut s, _) = Session::new(spec, cfg, extra_moves, lucky, &mut rng);
        let mut guard = 0;
        while s.status == Status::Playing && guard < 400 {
            guard += 1;
            let Some((a, b, _)) = s.board.best_move(&s.goal_kinds(), s.wants_ice()) else {
                s.board.reshuffle(&mut rng);
                continue;
            };
            if let Some(steps) = s.board.try_swap(a, b, &mut rng, &sc) {
                s.finish_turn(&steps, true, cfg.finale_per_move, &mut rng);
            }
        }
        let stars = s.stars();
        if s.status == Status::Won {
            res.wins += 1;
            res.total_moves_left += s.moves_left as u64;
        }
        res.total_stars += stars;
        res.total_score += s.score;
        res.star_dist[stars.min(3) as usize] += 1;
    }
    res
}

/// Greedy bot endless run used by tests: plays `moves` swaps assuming `ms_per_move` of thinking time.
#[cfg(test)]
pub fn simulate_endless(cfg: &SealedConfig, seed: u64, ms_per_move: u64) -> (u64, u32, u32) {
    let mut rng = GemRng::from_seed(seed);
    let sc = scoring_of(cfg);
    let (mut s, _) = Session::new_endless(cfg, 0, 0, &mut rng);
    let mut moves = 0;
    while s.endless.as_ref().unwrap().time_left_ms > ms_per_move && moves < 2_000 {
        s.endless.as_mut().unwrap().time_left_ms -= ms_per_move;
        let Some((a, b, _)) = s.board.best_move(&[], false) else {
            s.board.reshuffle(&mut rng);
            continue;
        };
        if let Some(steps) = s.board.try_swap(a, b, &mut rng, &sc) {
            s.finish_endless_turn(&steps, &cfg.endless, &cfg.spawn_weights, &mut rng);
            moves += 1;
        }
    }
    (s.score, s.endless.as_ref().unwrap().stage, moves)
}
