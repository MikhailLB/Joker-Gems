use std::env;
use std::fs::File;
use std::io::Write;
use std::path::Path;

// Compile-time sealed vault & bytecode compiler for Joker Gems.
// URLs, identifiers, scoring constants, spawn tables, level definitions,
// shop tiers and VM bytecode are encrypted (S-box + keyed stream + split key
// shares) so none of them appear as plaintext in the compiled binary.

const MASTER_SEED: u64 = 0xC2B2_AE3D_27D4_EB4F ^ 0x4A4F_4B45_5247_454D;

struct SplitMix64(u64);
impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

fn build_sbox(rng: &mut SplitMix64) -> [u8; 256] {
    let mut sbox = [0u8; 256];
    for i in 0..256 {
        sbox[i] = i as u8;
    }
    for i in (1..256).rev() {
        let j = (rng.next() as usize) % (i + 1);
        sbox.swap(i, j);
    }
    sbox
}

fn invert_sbox(sbox: &[u8; 256]) -> [u8; 256] {
    let mut inv = [0u8; 256];
    for i in 0..256 {
        inv[sbox[i] as usize] = i as u8;
    }
    inv
}

fn derive_stream_byte(k_a: u64, k_b: u64, tag: u32, pos: usize) -> u8 {
    let mut st = k_a
        .wrapping_add((tag as u64).wrapping_mul(0xD1B5_4A32_D192_ED03))
        .wrapping_add((pos as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
    st ^= k_b.rotate_left((pos as u32 * 7 + tag) & 63);
    st = (st ^ (st >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    st = (st ^ (st >> 31)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((st ^ (st >> 27)) & 0xFF) as u8
}

fn seal_bytes(plain: &[u8], tag: u32, k_a: u64, k_b: u64, sbox: &[u8; 256]) -> Vec<u8> {
    let mut out = Vec::with_capacity(plain.len());
    let mut prev: u8 = ((tag.wrapping_mul(0x45D9_F3B)) >> 16) as u8;
    for (i, &b) in plain.iter().enumerate() {
        let ks = derive_stream_byte(k_a, k_b, tag, i);
        let mixed = b.wrapping_add(ks) ^ prev;
        let sub = sbox[mixed as usize];
        let rot = sub.rotate_left(((i as u32 + tag) & 7) as u32);
        out.push(rot);
        prev = rot.wrapping_add(ks ^ 0xA5);
    }
    out
}

fn write_blob(f: &mut File, name: &str, tag: u32, data: &[u8], k_a: u64, k_b: u64, sbox: &[u8; 256]) {
    let enc = seal_bytes(data, tag, k_a, k_b, sbox);
    writeln!(f, "pub const {}_TAG: u32 = 0x{:08X};", name, tag).unwrap();
    write!(f, "pub const {}: &[u8] = &[", name).unwrap();
    for (idx, b) in enc.iter().enumerate() {
        if idx > 0 {
            write!(f, ",").unwrap();
        }
        write!(f, "0x{:02X}", b).unwrap();
    }
    writeln!(f, "];").unwrap();
}

fn u64s_to_le(vals: &[u64]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn u32s_to_le(vals: &[u32]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

// Bytecode builder for JesterVM.
// Logical opcodes: 0 HALT, 1 PUSH_IMM64, 2 LOAD, 3 STORE, 4 ADD, 5 SUB, 6 MUL, 7 DIV,
// 8 MOD, 9 MIN, 10 MAX, 11 CMP_GE, 12 CMP_EQ, 13 JZ, 14 JMP, 15 DUP, 16 SWAP,
// 17 MIX_ENTROPY, 18 CLAMP, 19 NOP_DECOY
struct Asm {
    code: Vec<u8>,
    ops: [u8; 20],
}

impl Asm {
    fn new(ops: [u8; 20]) -> Self {
        Self { code: Vec::new(), ops }
    }
    fn op(&mut self, idx: usize) {
        self.code.push(self.ops[idx]);
    }
    fn push(&mut self, v: u64) {
        self.op(1);
        self.code.extend_from_slice(&v.to_le_bytes());
    }
    fn load(&mut self, r: u8) {
        self.op(2);
        self.code.push(r);
    }
    fn store(&mut self, r: u8) {
        self.op(3);
        self.code.push(r);
    }
    fn decoy(&mut self, n: u8) {
        self.op(19);
        self.code.push(n);
    }
    fn finish(mut self) -> Vec<u8> {
        self.op(0);
        self.code
    }
}

/// 8x8 ice layouts, bit index = row * 8 + col (row 0 is the top row).
fn ice_pattern(id: u32) -> u64 {
    let mut mask = 0u64;
    for row in 0..8u32 {
        for col in 0..8u32 {
            let on = match id {
                0 => row == 3 || row == 4,                                       // center band
                1 => (2..=5).contains(&row) && (2..=5).contains(&col),           // center square
                2 => col == 3 || col == 4,                                       // center column band
                3 => row >= 5,                                                   // bottom three rows
                4 => (row + col) % 2 == 0 && (1..=6).contains(&row) && (1..=6).contains(&col), // checker
                5 => row == col || row + col == 7,                               // diagonal cross
                6 => row == 2 || row == 5,                                       // twin bands
                7 => row == 0 || row == 7 || col == 0 || col == 7,               // outer ring
                8 => row == 3 || row == 4 || col == 3 || col == 4,               // plus sign
                _ => (row as i32 * 2 - 7).abs() + (col as i32 * 2 - 7).abs() <= 6, // diamond
            };
            if on {
                mask |= 1u64 << (row * 8 + col);
            }
        }
    }
    mask
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let mut rng = SplitMix64(MASTER_SEED);
    let k_a = rng.next();
    let k_b = rng.next();
    let share_a1 = rng.next();
    let share_a2 = k_a ^ share_a1.rotate_left(13);
    let share_b1 = rng.next();
    let share_b2 = k_b.wrapping_sub(share_b1.rotate_right(7));

    let sbox = build_sbox(&mut rng);
    let inv_sbox = invert_sbox(&sbox);

    let mut op_perm = [0u8; 256];
    for i in 0..256 {
        op_perm[i] = i as u8;
    }
    for i in (1..256).rev() {
        let j = (rng.next() as usize) % (i + 1);
        op_perm.swap(i, j);
    }
    let mut ops = [0u8; 20];
    ops.copy_from_slice(&op_perm[0..20]);

    let out_dir = env::var("OUT_DIR").unwrap();
    let dest = Path::new(&out_dir).join("sealed_vault.rs");
    let mut f = File::create(&dest).unwrap();

    writeln!(f, "// Auto-generated sealed vault. Do not edit.").unwrap();
    writeln!(f, "pub const KEY_S_A1: u64 = 0x{:016X};", share_a1).unwrap();
    writeln!(f, "pub const KEY_S_A2: u64 = 0x{:016X};", share_a2).unwrap();
    writeln!(f, "pub const KEY_S_B1: u64 = 0x{:016X};", share_b1).unwrap();
    writeln!(f, "pub const KEY_S_B2: u64 = 0x{:016X};", share_b2).unwrap();
    write!(f, "pub const INV_SBOX: [u8; 256] = [").unwrap();
    for (i, b) in inv_sbox.iter().enumerate() {
        if i > 0 { write!(f, ",").unwrap(); }
        write!(f, "0x{:02X}", b).unwrap();
    }
    writeln!(f, "];").unwrap();
    write!(f, "pub const VM_OP_MAP: [u8; 20] = [").unwrap();
    for (i, b) in ops.iter().enumerate() {
        if i > 0 { write!(f, ",").unwrap(); }
        write!(f, "0x{:02X}", b).unwrap();
    }
    writeln!(f, "];").unwrap();

    // 1. App identity & links
    write_blob(&mut f, "BLOB_PRIVACY_URL", 0x11A2_3301, b"https://jokkergems.com/privacy-policy.html", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_SUPPORT_URL", 0x11A2_3302, b"https://jokkergems.com/support.html", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_BUNDLE_ID", 0x11A2_3303, b"com.studio.jokergems", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_SKU", 0x11A2_3304, b"com.studio.jokergems", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_APPLE_ID", 0x11A2_3305, b"6842202381", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_APP_NAME", 0x11A2_3306, b"Joker Gems!", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_APP_SUBTITLE", 0x11A2_3307, b"Jewel Match Board Puzzle", k_a, k_b, &sbox);
    write_blob(&mut f, "BLOB_STATE_SALT", 0x11A2_3308, b"JKR-GEMS-2026-HARLEQUIN-SEAL-V1", k_a, k_b, &sbox);

    // 2. Core constants
    // [0] starting_coins            [1] base_gem_score        [2] line_blast_bonus
    // [3] bomb_blast_bonus          [4] joker_blast_bonus     [5] combo_swap_bonus
    // [6] ice_break_score           [7] finale_score_per_move [8] hammer_price
    // [9] shuffle_price             [10] moves_price          [11] moves_booster_amount
    // [12] starting_boosters_each   [13] campaign_levels      [14] player_ranks
    // [15] upgrade_tiers            [16] special_spawn_bps    [17] cascade_safety_cap
    let core_consts: [u64; 18] = [
        300, 20, 120, 160, 300, 500, 40, 150, 150, 120, 200, 5, 2, 60, 20, 20, 60, 40,
    ];
    write_blob(&mut f, "BLOB_CORE_CONSTS", 0x22B3_4401, &u64s_to_le(&core_consts), k_a, k_b, &sbox);

    // 3. Gem spawn weights (8 gem kinds; a level uses a subset, renormalized)
    let spawn_weights: [u32; 8] = [1000, 1000, 1000, 1000, 1000, 1000, 1000, 1000];
    write_blob(&mut f, "BLOB_SPAWN_W", 0x33C4_5501, &u32s_to_le(&spawn_weights), k_a, k_b, &sbox);

    // Lucky-start special weights: [line_h, line_v, bomb] (sum = 1000)
    let lucky_weights: [u32; 3] = [380, 380, 240];
    write_blob(&mut f, "BLOB_LUCKY_W", 0x33C4_5502, &u32s_to_le(&lucky_weights), k_a, k_b, &sbox);

    // 4. 60 campaign levels, 12 u64 each:
    // [moves, color_mask, g1_kind, g1_count, g2_kind, g2_count, ice_mask, ice_layers, star1, star2, star3, reward]
    // goal kind 0..7 = gem kind, 8 = ice, 9 = special gems created, 255 = none
    let mut levels: Vec<u64> = Vec::with_capacity(60 * 12);
    let mut levels_tail: Vec<u64> = Vec::with_capacity(30 * 12);
    for lvl in 31u64..=60 {
        let k = lvl - 30;
        let double_ice = k >= 12 && k % 4 == 0;
        let colors: u64 = if k % 3 == 0 && !double_ice { 7 } else { 6 };
        let mut mask = 0u64;
        let mut kinds = Vec::new();
        for i in 0..colors {
            let kind = (lvl * 5 + i) % 8;
            mask |= 1 << kind;
            kinds.push(kind);
        }
        let relief = if colors == 7 { 5 } else { 0 };
        let ice_level = k % 2 == 0;
        let pattern = ((k / 2 + 3) % 10) as u32;
        let (ice_mask, ice_layers) = if ice_level {
            (ice_pattern(pattern), if double_ice { 2 } else { 1 })
        } else {
            (0, 0)
        };
        let (g2_kind, g2_count) = if ice_level {
            (8, ice_mask.count_ones() as u64)
        } else if k % 4 == 1 {
            (9, 3 + k / 10)
        } else {
            (kinds[1], 10 + k / 4 - relief / 2)
        };
        let moves = 24 + k / 6
            + if colors == 7 { 4 } else { 0 }
            + if ice_level { 5 } else { 0 }
            + if ice_layers == 2 { 11 } else { 0 }
            + if ice_level && (pattern == 5 || pattern == 7) { 5 } else { 0 }
            + if ice_layers == 2 && colors == 7 { 4 } else { 0 }
            + if g2_kind == 9 { 2 } else { 0 };
        let star1 = 5_400 + k * 90;
        levels_tail.extend_from_slice(&[
            moves, mask, kinds[0], 16 + k / 2 - relief, g2_kind, g2_count, ice_mask, ice_layers,
            star1, star1 * 15 / 10, star1 * 21 / 10, 40 + lvl * 12,
        ]);
    }
    for lvl in 1u64..=30 {
        let colors: u64 = if lvl <= 6 { 5 } else if lvl <= 21 { 6 } else { 7 };
        let mut mask = 0u64;
        let mut kinds = Vec::new();
        for i in 0..colors {
            let k = (lvl * 3 + i) % 8;
            mask |= 1 << k;
            kinds.push(k);
        }
        let g1_kind = kinds[0];
        let seven_relief = if colors == 7 { 5 } else { 0 };
        let g1_count = 12 + lvl * 7 / 10 - seven_relief;
        let ice_level = lvl >= 8 && lvl % 2 == 0;
        let (ice_mask, ice_layers) = if ice_level {
            let layers = if lvl >= 26 { 2 } else { 1 };
            (ice_pattern(((lvl / 2) % 7) as u32), layers)
        } else {
            (0, 0)
        };
        let moves = 20 + lvl / 3
            + if colors == 7 { 4 } else { 0 }
            + if ice_level { 5 } else { 0 }
            + if ice_layers == 2 { 7 } else { 0 }
            + if ice_level && (lvl / 2) % 7 == 5 { 5 } else { 0 };
        let (g2_kind, g2_count) = if ice_level {
            (8, ice_mask.count_ones() as u64)
        } else if lvl >= 4 {
            (kinds[1], 8 + lvl / 3 - seven_relief / 2)
        } else {
            (255, 0)
        };
        let star1 = 1_200 + lvl * 220;
        let star2 = star1 * 17 / 10;
        let star3 = star1 * 25 / 10;
        let reward = 40 + lvl * 12;
        levels.extend_from_slice(&[
            moves, mask, g1_kind, g1_count, g2_kind, g2_count, ice_mask, ice_layers, star1, star2, star3, reward,
        ]);
    }
    levels.extend_from_slice(&levels_tail);
    write_blob(&mut f, "BLOB_LEVELS", 0x44D5_6601, &u64s_to_le(&levels), k_a, k_b, &sbox);

    // 4b. Endless (timed) mode:
    // [0] start_ms [1] max_ms [2] per_match_ms [3] per_extra_gem_ms [4] special_made_ms
    // [5] joker_made_ms [6] cascade_ms [7] stage_base_score [8] decay_pct_per_stage
    // [9] min_gain_pct [10] booster_time_ms [11] coin_divisor [12] xp_divisor [13] max_xp
    // [14] stage_for_6_colors [15] stage_for_7_colors
    let endless: [u64; 16] = [60_000, 120_000, 900, 350, 1_200, 2_500, 400, 2_500, 6, 40, 10_000, 40, 120, 250, 3, 6];
    write_blob(&mut f, "BLOB_ENDLESS", 0x44D5_6603, &u64s_to_le(&endless), k_a, k_b, &sbox);

    // 4c. Achievements [metric, threshold, coin_reward]
    // metrics: 0 levels_won 1 total_stars 2 gems 3 specials 4 jokers 5 ice 6 best_combo
    // 7 endless_games 8 endless_best 9 endless_stage 10 rank 11 upgrade_tiers 12 themes 13 boosters_used
    let achievements: [[u64; 3]; 33] = [
        [0, 5, 100], [0, 20, 300], [0, 45, 800], [0, 60, 2_000],
        [1, 30, 200], [1, 90, 600], [1, 180, 2_500],
        [2, 1_000, 100], [2, 10_000, 500], [2, 50_000, 1_500],
        [3, 25, 150], [3, 250, 600], [3, 1_000, 1_800],
        [4, 5, 200], [4, 50, 1_000],
        [5, 50, 150], [5, 500, 900],
        [6, 4, 150], [6, 7, 700],
        [7, 5, 150], [7, 25, 600],
        [8, 10_000, 200], [8, 40_000, 800], [8, 100_000, 2_500],
        [9, 5, 300], [9, 10, 1_500],
        [10, 10, 800], [10, 20, 3_000],
        [11, 15, 400], [11, 45, 2_000],
        [12, 6, 2_000],
        [13, 10, 150], [13, 50, 700],
    ];
    let flat: Vec<u64> = achievements.iter().flatten().copied().collect();
    write_blob(&mut f, "BLOB_ACHIEVEMENTS", 0x44D5_6604, &u64s_to_le(&flat), k_a, k_b, &sbox);

    // 5. 20 player rank XP thresholds
    let xp_ranks: Vec<u64> = (0u64..20).map(|r| if r == 0 { 0 } else { 60 * r * r + 140 * r }).collect();
    write_blob(&mut f, "BLOB_XP_RANKS", 0x44D5_6602, &u64s_to_le(&xp_ranks), k_a, k_b, &sbox);

    // 6. Shop: 3 upgrade tracks x 20 tiers [base_cost, growth_pct]
    // 0 Coin Magnet (+5% level coins / tier), 1 Jester Time (+1 move every 2 tiers), 2 Royal Start (+1 special every 4 tiers)
    let upgrades: [u64; 6] = [180, 136, 260, 142, 320, 145];
    write_blob(&mut f, "BLOB_UPGRADES", 0x55E6_7701, &u64s_to_le(&upgrades), k_a, k_b, &sbox);

    // 6 board themes [id, cost]
    let themes: [u64; 12] = [0, 0, 1, 600, 2, 1_400, 3, 2_800, 4, 5_000, 5, 9_000];
    write_blob(&mut f, "BLOB_THEMES", 0x55E6_7702, &u64s_to_le(&themes), k_a, k_b, &sbox);

    // 7. JesterVM programs
    // SHOP_PRICE: r0 base, r1 growth_pct, r2 tier -> base + base*tier*(growth-100)/100 + tier^2*base/8, rounded to 10
    let mut p = Asm::new(ops);
    p.decoy(0x2B);
    p.load(0);
    p.load(0);
    p.load(2);
    p.op(6);
    p.load(1);
    p.push(100);
    p.op(5);
    p.op(6);
    p.push(100);
    p.op(7);
    p.op(4);
    p.load(2);
    p.load(2);
    p.op(6);
    p.load(0);
    p.op(6);
    p.push(8);
    p.op(7);
    p.op(4);
    p.push(5);
    p.op(4);
    p.push(10);
    p.op(7);
    p.push(10);
    p.op(6);
    p.store(0);
    write_blob(&mut f, "VM_PROG_SHOP_PRICE", 0x66F7_8801, &p.finish(), k_a, k_b, &sbox);

    // COIN_REWARD: r0 base_reward, r1 magnet_tier, r2 stars -> (base + stars*base/4) * (100 + tier*5) / 100
    let mut p = Asm::new(ops);
    p.decoy(0x61);
    p.load(0);
    p.load(2);
    p.load(0);
    p.op(6);
    p.push(4);
    p.op(7);
    p.op(4);
    p.push(100);
    p.load(1);
    p.push(5);
    p.op(6);
    p.op(4);
    p.op(6);
    p.push(100);
    p.op(7);
    p.store(0);
    write_blob(&mut f, "VM_PROG_COIN_REWARD", 0x66F7_8802, &p.finish(), k_a, k_b, &sbox);

    // XP_GAIN: r0 level, r1 stars, r2 won(0/1) -> won * (30 + level*4 + stars*15) + (1-won) * 8
    let mut p = Asm::new(ops);
    p.decoy(0x17);
    p.push(30);
    p.load(0);
    p.push(4);
    p.op(6);
    p.op(4);
    p.load(1);
    p.push(15);
    p.op(6);
    p.op(4);
    p.load(2);
    p.op(6);
    p.push(1);
    p.load(2);
    p.op(5);
    p.push(8);
    p.op(6);
    p.op(4);
    p.store(0);
    write_blob(&mut f, "VM_PROG_XP_GAIN", 0x66F7_8803, &p.finish(), k_a, k_b, &sbox);

    // EXTRA_MOVES: r0 tier -> clamp((tier + 1) / 2, 0, 10)
    let mut p = Asm::new(ops);
    p.load(0);
    p.push(1);
    p.op(4);
    p.push(2);
    p.op(7);
    p.push(0);
    p.push(10);
    p.op(18);
    p.store(0);
    write_blob(&mut f, "VM_PROG_EXTRA_MOVES", 0x66F7_8804, &p.finish(), k_a, k_b, &sbox);

    // LUCKY_SPECIALS: r0 tier -> clamp((tier + 3) / 4, 0, 5)
    let mut p = Asm::new(ops);
    p.decoy(0x4E);
    p.load(0);
    p.push(3);
    p.op(4);
    p.push(4);
    p.op(7);
    p.push(0);
    p.push(5);
    p.op(18);
    p.store(0);
    write_blob(&mut f, "VM_PROG_LUCKY", 0x66F7_8805, &p.finish(), k_a, k_b, &sbox);
}
