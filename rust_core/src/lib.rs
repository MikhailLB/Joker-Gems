mod board;
mod crypto;
mod engine;
mod rng;
mod tables;
mod vm;

use engine::JokerEngine;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;

fn into_c_str(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => CString::new("{}").unwrap().into_raw(),
    }
}

fn with_engine(engine: *mut JokerEngine, f: impl FnOnce(&mut JokerEngine)) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_mut() }) else {
        return into_c_str("{}".to_string());
    };
    f(eng);
    into_c_str(eng.to_state_json())
}

#[no_mangle]
pub extern "C" fn jg_engine_create(sealed_profile_hex: *const c_char) -> *mut JokerEngine {
    let profile = if sealed_profile_hex.is_null() {
        None
    } else {
        unsafe { CStr::from_ptr(sealed_profile_hex).to_str().ok() }
    };
    Box::into_raw(Box::new(JokerEngine::new(profile)))
}

#[no_mangle]
pub extern "C" fn jg_engine_destroy(engine: *mut JokerEngine) {
    if !engine.is_null() {
        unsafe {
            drop(Box::from_raw(engine));
        }
    }
}

#[no_mangle]
pub extern "C" fn jg_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            drop(CString::from_raw(ptr));
        }
    }
}

#[no_mangle]
pub extern "C" fn jg_get_state_json(engine: *mut JokerEngine) -> *mut c_char {
    with_engine(engine, |_| {})
}

#[no_mangle]
pub extern "C" fn jg_export_sealed_profile(engine: *mut JokerEngine) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_ref() }) else {
        return into_c_str(String::new());
    };
    into_c_str(eng.export_sealed_profile())
}

#[no_mangle]
pub extern "C" fn jg_get_sealed_meta(engine: *mut JokerEngine, kind: u32) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_ref() }) else {
        return into_c_str(String::new());
    };
    into_c_str(eng.get_sealed_meta(kind))
}

#[no_mangle]
pub extern "C" fn jg_get_probability_tables_json(engine: *mut JokerEngine) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_ref() }) else {
        return into_c_str("{}".to_string());
    };
    into_c_str(eng.probability_tables_json())
}

#[no_mangle]
pub extern "C" fn jg_get_hint_json(engine: *mut JokerEngine) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_ref() }) else {
        return into_c_str("{}".to_string());
    };
    into_c_str(eng.hint_json())
}

#[no_mangle]
pub extern "C" fn jg_simulate_level(engine: *mut JokerEngine, level: u32, runs: u32) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_mut() }) else {
        return into_c_str("{}".to_string());
    };
    into_c_str(eng.simulate_level(level, runs))
}

#[no_mangle]
pub extern "C" fn jg_action_start_level(engine: *mut JokerEngine, level: u32) -> *mut c_char {
    with_engine(engine, |e| e.start_level(level))
}

#[no_mangle]
pub extern "C" fn jg_action_start_endless(engine: *mut JokerEngine, now_unix: u64) -> *mut c_char {
    with_engine(engine, |e| e.start_endless(now_unix))
}

/// Lightweight timer update; returns `{time_left_ms, ended}`. Fetch full state when `ended` is true.
#[no_mangle]
pub extern "C" fn jg_endless_tick(engine: *mut JokerEngine, elapsed_ms: u64) -> *mut c_char {
    let Some(eng) = (unsafe { engine.as_mut() }) else {
        return into_c_str("{}".to_string());
    };
    into_c_str(eng.tick(elapsed_ms))
}

#[no_mangle]
pub extern "C" fn jg_action_claim_achievement(engine: *mut JokerEngine, id: u32) -> *mut c_char {
    with_engine(engine, |e| e.claim_achievement(id))
}

#[no_mangle]
pub extern "C" fn jg_action_quit_level(engine: *mut JokerEngine) -> *mut c_char {
    with_engine(engine, |e| e.quit_level())
}

#[no_mangle]
pub extern "C" fn jg_action_swap(engine: *mut JokerEngine, a: u32, b: u32) -> *mut c_char {
    with_engine(engine, |e| e.swap(a, b))
}

#[no_mangle]
pub extern "C" fn jg_action_hammer(engine: *mut JokerEngine, cell: u32) -> *mut c_char {
    with_engine(engine, |e| e.use_hammer(cell))
}

#[no_mangle]
pub extern "C" fn jg_action_shuffle(engine: *mut JokerEngine) -> *mut c_char {
    with_engine(engine, |e| e.use_shuffle())
}

#[no_mangle]
pub extern "C" fn jg_action_extra_moves(engine: *mut JokerEngine) -> *mut c_char {
    with_engine(engine, |e| e.use_extra_moves())
}

#[no_mangle]
pub extern "C" fn jg_action_buy_booster(engine: *mut JokerEngine, kind: u32) -> *mut c_char {
    with_engine(engine, |e| e.buy_booster(kind))
}

#[no_mangle]
pub extern "C" fn jg_action_buy_upgrade(engine: *mut JokerEngine, track: u32) -> *mut c_char {
    with_engine(engine, |e| e.buy_upgrade(track))
}

#[no_mangle]
pub extern "C" fn jg_action_buy_theme(engine: *mut JokerEngine, id: u32) -> *mut c_char {
    with_engine(engine, |e| e.buy_theme(id))
}

#[no_mangle]
pub extern "C" fn jg_action_select_theme(engine: *mut JokerEngine, id: u32) -> *mut c_char {
    with_engine(engine, |e| e.select_theme(id))
}

#[no_mangle]
pub extern "C" fn jg_action_tutorial_seen(engine: *mut JokerEngine) -> *mut c_char {
    with_engine(engine, |e| e.mark_tutorial_seen())
}

#[no_mangle]
pub extern "C" fn jg_action_reset_progress(engine: *mut JokerEngine) -> *mut c_char {
    with_engine(engine, |e| e.reset_progress())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Board, Scoring, EMPTY, JOKER, N, SP_BOMB, SP_JOKER, SP_LINE_H, SP_NONE, W};
    use crate::engine::{simulate, Status};
    use crate::rng::GemRng;

    fn scoring() -> Scoring {
        Scoring { base: 20, line: 120, bomb: 160, joker: 300, combo_swap: 500, ice: 40, special_spawn_bps: 0, cascade_cap: 40 }
    }

    /// Board with a non-matching checker of 4 colors, to hand-place patterns on.
    fn blank_board() -> Board {
        let mut rng = GemRng::from_seed(7);
        let mut b = Board::generate(&[0, 1, 2, 3, 4], &[1000; 8], 0, 0, &mut rng);
        for i in 0..N {
            let (r, c) = (i / W, i % W);
            b.cells[i].kind = [0u8, 1, 2, 3][(r % 2) * 2 + (c % 2)];
            b.cells[i].kind = if (r / 2 + c / 2) % 2 == 0 { b.cells[i].kind } else { 3 - b.cells[i].kind };
            b.cells[i].special = SP_NONE;
        }
        b
    }

    #[test]
    fn sealed_meta_unseals() {
        let eng = JokerEngine::new(None);
        assert_eq!(eng.get_sealed_meta(1), "https://jokkergems.com/privacy-policy.html");
        assert_eq!(eng.get_sealed_meta(2), "https://jokkergems.com/support.html");
        assert_eq!(eng.get_sealed_meta(3), "com.studio.jokergems");
        assert_eq!(eng.get_sealed_meta(6), "Joker Gems!");
    }

    #[test]
    fn content_depth() {
        let eng = JokerEngine::new(None);
        assert_eq!(eng.cfg.levels.len(), 60);
        assert_eq!(eng.cfg.level_count, 60);
        assert_eq!(eng.cfg.xp_ranks.len(), 20);
        assert_eq!(eng.cfg.upgrades.len(), 3);
        assert_eq!(eng.cfg.upgrade_tiers, 20);
        assert_eq!(eng.cfg.themes.len(), 6);
        assert!(eng.cfg.achievements.len() >= 30 && eng.cfg.achievements.len() <= 64);
        for l in &eng.cfg.levels {
            for &(k, c) in &l.goals {
                assert!(c > 0);
                assert!(k == 8 || k == 9 || l.colors.contains(&k), "goal kind outside palette on level {}", l.number);
            }
        }
    }

    #[test]
    fn endless_timer_gain_and_records() {
        let mut eng = JokerEngine::new(None);
        eng.start_endless(1_800_000_000);
        assert!(eng.events.ok);
        let start = eng.session.as_ref().unwrap().endless.as_ref().unwrap().time_left_ms;
        assert_eq!(start, eng.cfg.endless.start_ms);
        let (a, b) = eng.hint().expect("endless board has a move");
        eng.swap(a as u32, b as u32);
        assert!(eng.events.ok);
        assert!(eng.events.time_gain_ms > 0, "a match must add time");
        let json = eng.to_state_json();
        assert!(json.contains("\"mode\":\"endless\""));

        let tick = eng.tick(5_000);
        assert!(tick.contains("\"ended\":false"));
        let mut guard = 0;
        while eng.session.as_ref().unwrap().status == Status::Playing && guard < 1_000 {
            guard += 1;
            eng.tick(1_000);
        }
        assert!(eng.events.endless_over);
        assert_eq!(eng.stats.endless_games, 1);
        assert_eq!(eng.records.len(), 1);
        assert_eq!(eng.events.record_rank, 1);
        assert!(eng.session.as_ref().unwrap().score > 0);

        let hex = eng.export_sealed_profile();
        let back = JokerEngine::new(Some(&hex));
        assert_eq!(back.records, eng.records);
        assert_eq!(back.stats.endless_best, eng.stats.endless_best);
    }

    #[test]
    fn quitting_endless_banks_the_record() {
        let mut eng = JokerEngine::new(None);
        eng.start_endless(1);
        eng.quit_level();
        assert!(eng.records.is_empty(), "empty run is not a record");
        assert_eq!(eng.stats.endless_games, 0);
        eng.start_endless(2);
        let (a, b) = eng.hint().unwrap();
        eng.swap(a as u32, b as u32);
        let coins = eng.coins;
        eng.quit_level();
        assert_eq!(eng.records.len(), 1);
        assert_eq!(eng.records[0].played_at, 2);
        assert_eq!(eng.stats.endless_games, 1);
        assert!(eng.coins >= coins);
        assert!(eng.session.is_none());
    }

    #[test]
    fn endless_stages_progress_for_greedy_bot() {
        let eng = JokerEngine::new(None);
        let mut stages = Vec::new();
        for seed in 0..6 {
            let (score, stage, moves) = crate::engine::simulate_endless(&eng.cfg, 99 + seed, 2_500);
            println!("endless seed {}: score {} stage {} moves {}", seed, score, stage, moves);
            stages.push(stage);
        }
        assert!(stages.iter().all(|&s| s >= 2), "bot should pass stage 1: {:?}", stages);
        assert!(stages.iter().all(|&s| s < 40), "run must end eventually: {:?}", stages);
    }

    #[test]
    fn achievements_claim_once() {
        let mut eng = JokerEngine::new(None);
        eng.claim_achievement(0);
        assert_eq!(eng.events.error, "not_ready");
        for i in 0..5 {
            eng.best_stars[i] = 1;
        }
        let coins = eng.coins;
        eng.claim_achievement(0);
        assert!(eng.events.ok);
        assert_eq!(eng.coins, coins + eng.cfg.achievements[0].reward);
        eng.claim_achievement(0);
        assert_eq!(eng.events.error, "claimed");
        let back = JokerEngine::new(Some(&eng.export_sealed_profile()));
        assert_eq!(back.achievements_claimed, 1);
    }

    #[test]
    fn blank_board_has_no_matches() {
        assert!(blank_board().find_groups().is_empty());
    }

    #[test]
    fn match_four_makes_line_and_five_makes_joker() {
        let mut b = blank_board();
        for c in 0..4 {
            b.cells[c].kind = 7;
        }
        let g = b.find_groups();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].special(), SP_LINE_H);
        b.cells[4].kind = 7;
        assert_eq!(b.find_groups()[0].special(), SP_JOKER);
    }

    #[test]
    fn l_shape_makes_bomb() {
        let mut b = blank_board();
        for c in 0..3 {
            b.cells[c].kind = 7;
        }
        b.cells[W].kind = 7;
        b.cells[2 * W].kind = 7;
        let g = b.find_groups();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].special(), SP_BOMB);
        assert_eq!(g[0].cells.len(), 5);
    }

    #[test]
    fn invalid_swap_is_rejected_and_restores_board() {
        let mut b = blank_board();
        let before = b.cells;
        let mut rng = GemRng::from_seed(1);
        assert!(b.try_swap(0, 1, &mut rng, &scoring()).is_none());
        assert_eq!(before, b.cells);
        assert!(b.try_swap(0, 9, &mut rng, &scoring()).is_none());
    }

    #[test]
    fn swap_resolves_and_refills_full_board() {
        let mut b = blank_board();
        b.cells[0].kind = 7;
        b.cells[1].kind = 7;
        b.cells[W + 2].kind = 7;
        let mut rng = GemRng::from_seed(3);
        let steps = b.try_swap(2, W + 2, &mut rng, &scoring()).expect("legal");
        assert!(!steps.is_empty());
        assert_eq!(steps[0].collected[7], 3);
        assert!(b.cells.iter().all(|c| c.kind != EMPTY));
    }

    #[test]
    fn joker_swap_clears_whole_color() {
        let mut b = blank_board();
        b.cells[0].kind = JOKER;
        b.cells[0].special = SP_JOKER;
        let target = b.cells[1].kind;
        let count = b.cells.iter().filter(|c| c.kind == target).count() as u32;
        let mut rng = GemRng::from_seed(5);
        let steps = b.try_swap(0, 1, &mut rng, &scoring()).expect("joker always legal");
        assert!(steps[0].collected[target as usize] >= count);
    }

    #[test]
    fn ice_is_damaged_by_clears() {
        let mut b = blank_board();
        b.cells[0].ice = 2;
        b.cells[0].special = SP_LINE_H;
        let mut rng = GemRng::from_seed(9);
        let steps = b.hammer(0, &mut rng, &scoring()).unwrap();
        assert_eq!(b.cells[0].ice, 1);
        assert_eq!(steps[0].ice_cleared, 0);
        assert!(steps[0].collected.iter().sum::<u32>() >= 8);
    }

    #[test]
    fn profile_roundtrip_and_tamper() {
        let mut eng = JokerEngine::new(None);
        eng.coins = 4321;
        eng.max_unlocked = 9;
        eng.best_stars[3] = 3;
        eng.upgrade_tiers = [4, 5, 6];
        eng.tutorial_seen = true;
        let hex = eng.export_sealed_profile();
        let back = JokerEngine::new(Some(&hex));
        assert_eq!(back.coins, 4321);
        assert_eq!(back.max_unlocked, 9);
        assert_eq!(back.best_stars[3], 3);
        assert_eq!(back.upgrade_tiers, [4, 5, 6]);
        assert!(back.tutorial_seen);

        let mut bad = hex.into_bytes();
        bad[24] = if bad[24] == b'a' { b'b' } else { b'a' };
        let tampered = JokerEngine::new(Some(std::str::from_utf8(&bad).unwrap()));
        assert_eq!(tampered.coins, 300);
        assert_eq!(tampered.max_unlocked, 1);
    }

    #[test]
    fn shop_tiers_and_prices() {
        let mut eng = JokerEngine::new(None);
        eng.coins = u64::MAX / 4;
        for t in 0..3 {
            let mut last = 0;
            for tier in 1..=20 {
                let price = eng.upgrade_price(t as usize);
                assert!(price > last);
                last = price;
                eng.buy_upgrade(t);
                assert!(eng.events.ok);
                assert_eq!(eng.upgrade_tiers[t as usize], tier);
            }
            eng.buy_upgrade(t);
            assert!(!eng.events.ok);
        }
        eng.coins = 0;
        eng.buy_booster(0);
        assert_eq!(eng.events.error, "not_enough_coins");
    }

    #[test]
    fn upgrade_effects_start_at_first_tier() {
        let mut eng = JokerEngine::new(None);
        assert_eq!(eng.extra_moves_for(0), 0);
        assert_eq!(eng.extra_moves_for(1), 1);
        assert_eq!(eng.extra_moves_for(20), 10);
        assert_eq!(eng.lucky_for(0), 0);
        assert_eq!(eng.lucky_for(1), 1);
        assert_eq!(eng.lucky_for(20), 5);
    }

    #[test]
    fn locked_levels_and_play_flow() {
        let mut eng = JokerEngine::new(None);
        eng.start_level(2);
        assert_eq!(eng.events.error, "locked");
        eng.start_level(1);
        assert!(eng.events.ok);
        let mut guard = 0;
        while eng.session.as_ref().unwrap().status == Status::Playing && guard < 200 {
            guard += 1;
            let (a, b) = eng.hint().expect("board always has a move");
            eng.swap(a as u32, b as u32);
            assert!(eng.events.ok, "hint must be a legal swap");
        }
        let json = eng.to_state_json();
        assert!(json.contains("\"session\":{\"mode\":\"campaign\",\"level\":1"));
        if eng.session.as_ref().unwrap().status == Status::Won {
            assert_eq!(eng.max_unlocked, 2);
            assert!(eng.coins > 300);
        }
    }

    #[test]
    fn every_level_is_winnable_by_greedy_bot() {
        let eng = JokerEngine::new(None);
        let mut report = Vec::new();
        let mut too_hard = Vec::new();
        for spec in &eng.cfg.levels {
            let r = simulate(&eng.cfg, spec, 60, 0, 0, 0xC0FFEE + spec.number as u64);
            let pct = r.wins * 100 / 60;
            report.push(format!("L{:02}:{:3}% stars {:.2}", spec.number, pct, r.total_stars as f64 / 60.0));
            if pct < 35 {
                too_hard.push(spec.number);
            }
        }
        println!("{}", report.join("\n"));
        assert!(too_hard.is_empty(), "too hard: {:?}", too_hard);
    }
}
