use crate::crypto::{unseal_string, unseal_u32_vec, unseal_u64_vec, vault};

pub const GOAL_ICE: u8 = 8;
pub const GOAL_SPECIALS: u8 = 9;
pub const GOAL_NONE: u8 = 255;

#[derive(Clone, Copy, Debug)]
pub struct EndlessConfig {
    pub start_ms: u64,
    pub max_ms: u64,
    pub per_match_ms: u64,
    pub per_extra_gem_ms: u64,
    pub special_ms: u64,
    pub joker_ms: u64,
    pub cascade_ms: u64,
    pub stage_base: u64,
    pub decay_pct: u64,
    pub min_gain_pct: u64,
    pub booster_time_ms: u64,
    pub coin_div: u64,
    pub xp_div: u64,
    pub max_xp: u64,
    pub stage_6_colors: u32,
    pub stage_7_colors: u32,
}

impl EndlessConfig {
    /// Score needed to reach `stage + 1`.
    pub fn stage_threshold(&self, stage: u32) -> u64 {
        let s = stage as u64;
        self.stage_base * s * (s + 1) / 2
    }

    pub fn gain_pct(&self, stage: u32) -> u64 {
        100u64.saturating_sub(self.decay_pct * (stage.saturating_sub(1)) as u64).max(self.min_gain_pct)
    }

    pub fn colors_for(&self, stage: u32) -> usize {
        if stage >= self.stage_7_colors {
            7
        } else if stage >= self.stage_6_colors {
            6
        } else {
            5
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Achievement {
    pub metric: u32,
    pub threshold: u64,
    pub reward: u64,
}

#[derive(Clone, Debug)]
pub struct LevelSpec {
    pub number: u32,
    pub moves: u32,
    pub colors: Vec<u8>,
    pub goals: Vec<(u8, u32)>,
    pub ice_mask: u64,
    pub ice_layers: u8,
    pub stars: [u64; 3],
    pub reward: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct UpgradeTrack {
    pub base: u64,
    pub growth_pct: u64,
}

/// Decoded gameplay configuration. Values live only in memory; the binary
/// carries the encrypted blobs produced by build.rs.
#[derive(Clone)]
pub struct SealedConfig {
    pub starting_coins: u64,
    pub base_gem_score: u64,
    pub line_bonus: u64,
    pub bomb_bonus: u64,
    pub joker_bonus: u64,
    pub combo_swap_bonus: u64,
    pub ice_score: u64,
    pub finale_per_move: u64,
    pub booster_prices: [u64; 3],
    pub moves_booster_amount: u32,
    pub starting_boosters: u32,
    pub level_count: u32,
    pub rank_count: u32,
    pub upgrade_tiers: u32,
    pub special_spawn_bps: u32,
    pub cascade_cap: u32,
    pub spawn_weights: Vec<u32>,
    pub lucky_weights: Vec<u32>,
    pub levels: Vec<LevelSpec>,
    pub xp_ranks: Vec<u64>,
    pub upgrades: Vec<UpgradeTrack>,
    pub themes: Vec<(u32, u64)>,
    pub endless: EndlessConfig,
    pub achievements: Vec<Achievement>,
}

impl SealedConfig {
    pub fn load() -> Self {
        let c = unseal_u64_vec(vault::BLOB_CORE_CONSTS, vault::BLOB_CORE_CONSTS_TAG);
        let raw_levels = unseal_u64_vec(vault::BLOB_LEVELS, vault::BLOB_LEVELS_TAG);
        let levels = raw_levels
            .chunks(12)
            .enumerate()
            .map(|(idx, l)| {
                let colors = (0..8u8).filter(|k| l[1] & (1 << k) != 0).collect();
                let mut goals = vec![(l[2] as u8, l[3] as u32)];
                if l[4] as u8 != GOAL_NONE {
                    goals.push((l[4] as u8, l[5] as u32));
                }
                LevelSpec {
                    number: idx as u32 + 1,
                    moves: l[0] as u32,
                    colors,
                    goals,
                    ice_mask: l[6],
                    ice_layers: l[7] as u8,
                    stars: [l[8], l[9], l[10]],
                    reward: l[11],
                }
            })
            .collect();
        let up = unseal_u64_vec(vault::BLOB_UPGRADES, vault::BLOB_UPGRADES_TAG);
        let th = unseal_u64_vec(vault::BLOB_THEMES, vault::BLOB_THEMES_TAG);
        let e = unseal_u64_vec(vault::BLOB_ENDLESS, vault::BLOB_ENDLESS_TAG);
        let ach = unseal_u64_vec(vault::BLOB_ACHIEVEMENTS, vault::BLOB_ACHIEVEMENTS_TAG);
        Self {
            endless: EndlessConfig {
                start_ms: e[0],
                max_ms: e[1],
                per_match_ms: e[2],
                per_extra_gem_ms: e[3],
                special_ms: e[4],
                joker_ms: e[5],
                cascade_ms: e[6],
                stage_base: e[7],
                decay_pct: e[8],
                min_gain_pct: e[9],
                booster_time_ms: e[10],
                coin_div: e[11],
                xp_div: e[12],
                max_xp: e[13],
                stage_6_colors: e[14] as u32,
                stage_7_colors: e[15] as u32,
            },
            achievements: ach.chunks(3).map(|a| Achievement { metric: a[0] as u32, threshold: a[1], reward: a[2] }).collect(),
            starting_coins: c[0],
            base_gem_score: c[1],
            line_bonus: c[2],
            bomb_bonus: c[3],
            joker_bonus: c[4],
            combo_swap_bonus: c[5],
            ice_score: c[6],
            finale_per_move: c[7],
            booster_prices: [c[8], c[9], c[10]],
            moves_booster_amount: c[11] as u32,
            starting_boosters: c[12] as u32,
            level_count: c[13] as u32,
            rank_count: c[14] as u32,
            upgrade_tiers: c[15] as u32,
            special_spawn_bps: c[16] as u32,
            cascade_cap: c[17] as u32,
            spawn_weights: unseal_u32_vec(vault::BLOB_SPAWN_W, vault::BLOB_SPAWN_W_TAG),
            lucky_weights: unseal_u32_vec(vault::BLOB_LUCKY_W, vault::BLOB_LUCKY_W_TAG),
            levels,
            xp_ranks: unseal_u64_vec(vault::BLOB_XP_RANKS, vault::BLOB_XP_RANKS_TAG),
            upgrades: up.chunks(2).map(|u| UpgradeTrack { base: u[0], growth_pct: u[1] }).collect(),
            themes: th.chunks(2).map(|t| (t[0] as u32, t[1])).collect(),
        }
    }

    pub fn level(&self, number: u32) -> Option<&LevelSpec> {
        if number == 0 {
            return None;
        }
        self.levels.get(number as usize - 1)
    }
}

pub struct AppMeta {
    pub app_name: String,
    pub subtitle: String,
    pub bundle_id: String,
    pub privacy_url: String,
    pub support_url: String,
    pub sku: String,
    pub apple_id: String,
}

impl AppMeta {
    pub fn load() -> Self {
        Self {
            sku: unseal_string(vault::BLOB_SKU, vault::BLOB_SKU_TAG),
            apple_id: unseal_string(vault::BLOB_APPLE_ID, vault::BLOB_APPLE_ID_TAG),
            app_name: unseal_string(vault::BLOB_APP_NAME, vault::BLOB_APP_NAME_TAG),
            subtitle: unseal_string(vault::BLOB_APP_SUBTITLE, vault::BLOB_APP_SUBTITLE_TAG),
            bundle_id: unseal_string(vault::BLOB_BUNDLE_ID, vault::BLOB_BUNDLE_ID_TAG),
            privacy_url: unseal_string(vault::BLOB_PRIVACY_URL, vault::BLOB_PRIVACY_URL_TAG),
            support_url: unseal_string(vault::BLOB_SUPPORT_URL, vault::BLOB_SUPPORT_URL_TAG),
        }
    }
}
