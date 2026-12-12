use crate::board::{Board, Scoring, Step};
use crate::crypto::{seal_profile_hex, unseal_profile_hex, vault};
use crate::rng::GemRng;
use crate::tables::{LevelSpec, SealedConfig, GOAL_ICE};
use crate::vm::JesterVm;

pub const BOOSTER_HAMMER: usize = 0;
pub const BOOSTER_SHUFFLE: usize = 1;
pub const BOOSTER_MOVES: usize = 2;

pub const UPGRADE_MAGNET: usize = 0;
pub const UPGRADE_MOVES: usize = 1;
pub const UPGRADE_LUCKY: usize = 2;

const PROFILE_VERSION: u8 = 1;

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

/// One attempt at a campaign level. Shared by the live game and the odds simulator.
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
        };
        (session, lucky_cells)
    }

    fn absorb(&mut self, steps: &[Step]) {
        for s in steps {
            self.score += s.gain;
            self.gems_cleared += s.collected.iter().map(|&c| c as u64).sum::<u64>();
            self.specials_made += s.specials_made as u64;
            self.jokers_made += s.jokers_made as u64;
            for g in &mut self.goals {
                let add = if g.kind == GOAL_ICE { s.ice_cleared } else { s.collected[g.kind as usize] };
                g.progress = (g.progress + add).min(g.target);
            }
        }
    }

    pub fn goals_done(&self) -> bool {
        self.goals.iter().all(Goal::done)
    }

    pub fn stars(&self) -> u32 {
        if !self.goals_done() {
            return 0;
        }
        1 + (self.score >= self.stars_thresholds[1]) as u32 + (self.score >= self.stars_thresholds[2]) as u32
    }

    pub fn goal_kinds(&self) -> Vec<u8> {
        self.goals.iter().filter(|g| !g.done() && g.kind != GOAL_ICE).map(|g| g.kind).collect()
    }

    pub fn wants_ice(&self) -> bool {
        self.goals.iter().any(|g| g.kind == GOAL_ICE && !g.done())
    }

    /// Applies a resolved move. Returns (shuffled, finale_bonus).
    fn finish_turn(&mut self, steps: &[Step], spent_move: bool, finale_per_move: u64, rng: &mut GemRng) -> (bool, u64) {
        self.absorb(steps);
        if spent_move {
            self.moves_left = self.moves_left.saturating_sub(1);
        }
        let mut finale = 0;
        if self.goals_done() {
            finale = self.moves_left as u64 * finale_per_move;
            self.score += finale;
            self.status = Status::Won;
            return (false, finale);
        }
        if self.moves_left == 0 {
            self.status = Status::Lost;
            return (false, finale);
        }
        (self.board.ensure_playable(rng), finale)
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
}

pub struct JokerEngine {
    pub cfg: SealedConfig,
    rng: GemRng,
    vm: JesterVm,
    pub coins: u64,
    pub xp: u64,
    pub rank: u32,
    pub best_stars: Vec<u8>,
    pub max_unlocked: u32,
    pub inventory: [u32; 3],
    pub upgrade_tiers: [u32; 3],
    pub themes_owned: u32,
    pub theme_selected: u32,
    pub tutorial_seen: bool,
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
            max_unlocked: 1,
            inventory: [boosters; 3],
            upgrade_tiers: [0; 3],
            themes_owned: 1,
            theme_selected: 0,
            tutorial_seen: false,
            stats: Stats::default(),
            session: None,
            events: Events::new("init"),
            rng: GemRng::from_os_entropy(),
            vm: JesterVm::new(),
            cfg,
        }
    }

    fn scoring(&self) -> Scoring {
        Scoring {
            base: self.cfg.base_gem_score,
            line: self.cfg.line_bonus,
            bomb: self.cfg.bomb_bonus,
            joker: self.cfg.joker_bonus,
            combo_swap: self.cfg.combo_swap_bonus,
            ice: self.cfg.ice_score,
            special_spawn_bps: self.cfg.special_spawn_bps,
            cascade_cap: self.cfg.cascade_cap,
        }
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

    pub fn quit_level(&mut self) {
        if let Some(s) = &self.session {
            if s.status == Status::Playing && s.moves_left < s.moves_total {
                self.stats.levels_lost += 1;
            }
        }
        self.session = None;
        self.events = Events::new("quit_level");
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
                let mut ev = Events::new("swap");
                ev.swap = Some((a as usize, b as usize));
                let (shuffled, finale) = session.finish_turn(&steps, true, self.cfg.finale_per_move, &mut self.rng);
                ev.steps = steps;
                ev.shuffled = shuffled;
                ev.finale_bonus = finale;
                self.events = ev;
                self.stats.moves_made += 1;
                self.settle_outcome();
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
        let mut ev = Events::new("hammer");
        let (shuffled, finale) = session.finish_turn(&steps, false, self.cfg.finale_per_move, &mut self.rng);
        ev.steps = steps;
        ev.shuffled = shuffled;
        ev.finale_bonus = finale;
        self.events = ev;
        self.settle_outcome();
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
        let session = self.session.as_mut().unwrap();
        session.board.reshuffle(&mut self.rng);
        self.events = Events::new("shuffle");
        self.events.shuffled = true;
    }

    /// +moves booster. Also revives a lost attempt ("continue").
    pub fn use_extra_moves(&mut self) {
        let Some(session) = self.session.as_mut() else {
            self.events = Events::fail("extra_moves", "no_session");
            return;
        };
        if session.status == Status::Won {
            self.events = Events::fail("extra_moves", "not_playing");
            return;
        }
        if self.inventory[BOOSTER_MOVES] == 0 {
            self.events = Events::fail("extra_moves", "no_booster");
            return;
        }
        self.inventory[BOOSTER_MOVES] -= 1;
        let amount = self.cfg.moves_booster_amount;
        session.moves_left += amount;
        session.moves_total += amount;
        session.status = Status::Playing;
        session.board.ensure_playable(&mut self.rng);
        self.events = Events::new("extra_moves");
    }

    pub fn hint(&self) -> Option<(usize, usize)> {
        let s = self.session.as_ref()?;
        if s.status != Status::Playing {
            return None;
        }
        s.board.best_move(&s.goal_kinds(), s.wants_ice()).map(|(a, b, _)| (a, b))
    }

    fn settle_outcome(&mut self) {
        let Some(session) = self.session.as_ref() else { return };
        let (status, level, score, stars) = (session.status, session.level, session.score, session.stars());
        let (gems, specials, jokers) = (session.gems_cleared, session.specials_made, session.jokers_made);
        match status {
            Status::Playing => {}
            Status::Won => {
                self.events.won_now = true;
                self.events.stars = stars;
                let idx = level as usize - 1;
                if stars as u8 > self.best_stars[idx] {
                    self.events.new_best = true;
                    self.best_stars[idx] = stars as u8;
                }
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
                self.stats.gems_cleared += gems;
                self.stats.specials_made += specials;
                self.stats.jokers_made += jokers;
            }
            Status::Lost => {
                self.events.lost_now = true;
                let xp = self.xp_gain(level, 0, false);
                self.events.xp_gain = xp;
                self.add_xp(xp);
                self.stats.levels_lost += 1;
                self.stats.gems_cleared += gems;
                self.stats.specials_made += specials;
                self.stats.jokers_made += jokers;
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
        let mut buf = Vec::with_capacity(160);
        buf.push(PROFILE_VERSION);
        buf.push(self.tutorial_seen as u8);
        buf.extend_from_slice(&self.coins.to_le_bytes());
        buf.extend_from_slice(&self.xp.to_le_bytes());
        buf.extend_from_slice(&self.rank.to_le_bytes());
        buf.extend_from_slice(&self.max_unlocked.to_le_bytes());
        buf.push(self.best_stars.len() as u8);
        buf.extend_from_slice(&self.best_stars);
        for v in self.inventory.iter().chain(self.upgrade_tiers.iter()) {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        buf.extend_from_slice(&self.themes_owned.to_le_bytes());
        buf.extend_from_slice(&self.theme_selected.to_le_bytes());
        let s = &self.stats;
        for v in [s.levels_won, s.levels_lost, s.gems_cleared, s.specials_made, s.jokers_made, s.best_score, s.moves_made] {
            buf.extend_from_slice(&v.to_le_bytes());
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
        let parsed = (|| {
            let tutorial = r.u8()? != 0;
            let coins = r.u64()?;
            let xp = r.u64()?;
            let rank = r.u32()?;
            let max_unlocked = r.u32()?;
            let n = r.u8()? as usize;
            let stars = r.bytes(n)?.to_vec();
            let mut nums = [0u32; 6];
            for v in &mut nums {
                *v = r.u32()?;
            }
            let owned = r.u32()?;
            let selected = r.u32()?;
            let mut st = [0u64; 7];
            for v in &mut st {
                *v = r.u64()?;
            }
            Some((tutorial, coins, xp, rank, max_unlocked, stars, nums, owned, selected, st))
        })();
        let Some((tutorial, coins, xp, rank, max_unlocked, stars, nums, owned, selected, st)) = parsed else {
            return false;
        };
        let levels = self.cfg.level_count as usize;
        self.tutorial_seen = tutorial;
        self.coins = coins;
        self.xp = xp;
        self.rank = rank.clamp(1, self.cfg.rank_count);
        self.max_unlocked = max_unlocked.clamp(1, self.cfg.level_count);
        self.best_stars = (0..levels).map(|i| stars.get(i).copied().unwrap_or(0).min(3)).collect();
        self.inventory = [nums[0], nums[1], nums[2]];
        self.upgrade_tiers = [nums[3], nums[4], nums[5]].map(|t| t.min(self.cfg.upgrade_tiers));
        self.themes_owned = owned | 1;
        self.theme_selected = if self.themes_owned & (1 << selected.min(31)) != 0 { selected } else { 0 };
        self.stats = Stats {
            levels_won: st[0],
            levels_lost: st[1],
            gems_cleared: st[2],
            specials_made: st[3],
            jokers_made: st[4],
            best_score: st[5],
            moves_made: st[6],
        };
        true
    }

    // ---- JSON ----

    pub fn to_state_json(&mut self) -> String {
        let mut j = String::with_capacity(8192);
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
                "{{\"n\":{},\"stars\":{},\"unlocked\":{},\"moves\":{},\"colors\":{},\"ice\":{},\"reward\":{},\"goals\":{}}}",
                spec.number,
                self.best_stars[i],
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
            "\"inventory\":[{},{},{}],\"booster_prices\":[{},{},{}],\"moves_booster_amount\":{},",
            self.inventory[0],
            self.inventory[1],
            self.inventory[2],
            self.cfg.booster_prices[0],
            self.cfg.booster_prices[1],
            self.cfg.booster_prices[2],
            self.cfg.moves_booster_amount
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

        let s = self.stats;
        let total_stars: u32 = self.best_stars.iter().map(|&x| x as u32).sum();
        j.push_str(&format!(
            "\"stats\":{{\"levels_won\":{},\"levels_lost\":{},\"gems_cleared\":{},\"specials_made\":{},\"jokers_made\":{},\"best_score\":{},\"moves_made\":{},\"total_stars\":{}}},",
            s.levels_won, s.levels_lost, s.gems_cleared, s.specials_made, s.jokers_made, s.best_score, s.moves_made, total_stars
        ));

        match &self.session {
            None => j.push_str("\"session\":null,"),
            Some(ss) => {
                j.push_str(&format!(
                    "\"session\":{{\"level\":{},\"status\":\"{}\",\"moves_left\":{},\"moves_total\":{},\"score\":{},\"stars\":{},\"thresholds\":[{},{},{}],",
                    ss.level,
                    ss.status.as_str(),
                    ss.moves_left,
                    ss.moves_total,
                    ss.score,
                    ss.stars(),
                    ss.stars_thresholds[0],
                    ss.stars_thresholds[1],
                    ss.stars_thresholds[2]
                ));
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
            "\"events\":{{\"action\":\"{}\",\"ok\":{},\"error\":\"{}\",\"shuffled\":{},\"won_now\":{},\"lost_now\":{},\"stars\":{},\"new_best\":{},\"reward\":{},\"xp_gain\":{},\"ranked_up\":{},\"rank_reward\":{},\"finale_bonus\":{},",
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
            e.finale_bonus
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
    let sc = Scoring {
        base: cfg.base_gem_score,
        line: cfg.line_bonus,
        bomb: cfg.bomb_bonus,
        joker: cfg.joker_bonus,
        combo_swap: cfg.combo_swap_bonus,
        ice: cfg.ice_score,
        special_spawn_bps: cfg.special_spawn_bps,
        cascade_cap: cfg.cascade_cap,
    };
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
