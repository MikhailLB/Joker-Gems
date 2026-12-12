import SwiftUI

struct InfoView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var tab = DebugArgs.tab

    var body: some View {
        ZStack {
            ScreenBackground(vertical: "bg_game_vertical", horizontal: "bg_game_horizontal")
            VStack(spacing: 10) {
                ScreenHeader(title: loc.t("info_title"), showCoins: false)
                TabStrip(titles: [loc.t("info_tab_rules"), loc.t("info_tab_odds"), loc.t("info_tab_levels"), loc.t("info_tab_ranks"), loc.t("info_tab_sim")], selection: $tab)
                ScrollView(showsIndicators: false) {
                    VStack(spacing: 12) {
                        switch tab {
                        case 0: RulesSection()
                        case 1: OddsSection(tables: app.tables)
                        case 2: LevelsTableSection(tables: app.tables)
                        case 3: RanksSection(tables: app.tables)
                        default: SimulatorSection()
                        }
                    }
                    .frame(maxWidth: 640)
                    .padding(.horizontal, 14)
                    .padding(.bottom, 24)
                }
            }
        }
    }
}

struct SectionTitle: View {
    let text: String
    var body: some View {
        Text(text)
            .font(.system(size: 17, weight: .black, design: .rounded))
            .foregroundColor(.jgGold)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct TableRow: View {
    let cells: [String]
    var header = false
    var highlight = false

    var body: some View {
        HStack(spacing: 4) {
            ForEach(Array(cells.enumerated()), id: \.offset) { i, c in
                Text(c)
                    .font(.system(size: 13, weight: header ? .black : .semibold, design: .rounded))
                    .foregroundColor(header ? .jgGold : .white)
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
                    .frame(maxWidth: .infinity, alignment: i == 0 ? .leading : .center)
            }
        }
        .padding(.vertical, 5)
        .padding(.horizontal, 6)
        .background(RoundedRectangle(cornerRadius: 6).fill(highlight ? Color.jgMagenta.opacity(0.45) : (header ? Color.black.opacity(0.35) : Color.clear)))
    }
}

struct RulesSection: View {
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        Panel(padding: 14) {
            VStack(alignment: .leading, spacing: 12) {
                SectionTitle(text: loc.t("tutorial_title"))
                ForEach(TutorialRule.all, id: \.key) { rule in
                    HStack(spacing: 12) {
                        rule.icon.frame(width: 44, height: 44)
                        Text(loc.t(rule.key))
                            .font(.system(size: 14, weight: .semibold, design: .rounded))
                            .foregroundColor(.white)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                Text(loc.t("info_fair_note"))
                    .font(.system(size: 12, weight: .medium, design: .rounded))
                    .foregroundColor(.white.opacity(0.75))
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

struct OddsSection: View {
    @EnvironmentObject var loc: LocalizationManager
    let tables: ProbabilityTablesDTO?

    var body: some View {
        if let t = tables {
            Panel(padding: 12) {
                VStack(spacing: 4) {
                    SectionTitle(text: loc.t("odds_spawn_title"))
                    TableRow(cells: [loc.t("odds_col_palette"), loc.t("odds_col_each_gem")], header: true)
                    ForEach(t.spawn) { row in
                        TableRow(cells: [loc.tf("levels_colors_fmt", row.colors), String(format: "%.2f%%", row.pctEach)])
                    }
                    TableRow(cells: [loc.t("odds_special_spawn"), String(format: "%.2f%%", t.specialSpawnPct)])
                }
            }
            Panel(padding: 12) {
                VStack(spacing: 4) {
                    SectionTitle(text: loc.t("odds_specials_title"))
                    TableRow(cells: [loc.t("odds_col_pattern"), loc.t("odds_col_result")], header: true)
                    TableRow(cells: [loc.t("odds_pattern_3"), loc.t("odds_result_clear")])
                    TableRow(cells: [loc.t("odds_pattern_4"), loc.t("odds_result_line")])
                    TableRow(cells: [loc.t("odds_pattern_lt"), loc.t("odds_result_bomb")])
                    TableRow(cells: [loc.t("odds_pattern_5"), loc.t("odds_result_joker")])
                }
            }
            Panel(padding: 12) {
                VStack(spacing: 4) {
                    SectionTitle(text: loc.t("odds_lucky_title"))
                    TableRow(cells: [loc.t("odds_col_special"), loc.t("odds_col_chance")], header: true)
                    TableRow(cells: [loc.t("odds_line_h"), String(format: "%.1f%%", t.luckyPct[safe: 0] ?? 0)])
                    TableRow(cells: [loc.t("odds_line_v"), String(format: "%.1f%%", t.luckyPct[safe: 1] ?? 0)])
                    TableRow(cells: [loc.t("odds_bomb"), String(format: "%.1f%%", t.luckyPct[safe: 2] ?? 0)])
                }
            }
            Panel(padding: 12) {
                VStack(spacing: 4) {
                    SectionTitle(text: loc.t("odds_score_title"))
                    TableRow(cells: [loc.t("odds_col_action"), loc.t("odds_col_points")], header: true)
                    TableRow(cells: [loc.t("odds_score_gem"), "\(t.score.gem)"])
                    TableRow(cells: [loc.t("odds_score_line"), "+\(t.score.line)"])
                    TableRow(cells: [loc.t("odds_score_bomb"), "+\(t.score.bomb)"])
                    TableRow(cells: [loc.t("odds_score_joker"), "+\(t.score.joker)"])
                    TableRow(cells: [loc.t("odds_score_combo"), "+\(t.score.comboSwap)"])
                    TableRow(cells: [loc.t("odds_score_ice"), "+\(t.score.ice)"])
                    TableRow(cells: [loc.t("odds_score_finale"), "+\(t.score.finalePerMove)"])
                    TableRow(cells: [loc.t("odds_score_cascade"), "×2, ×3, ×4…"])
                }
            }
            EndlessTablesPanel(e: t.endless)
        }
    }
}

struct EndlessTablesPanel: View {
    @EnvironmentObject var loc: LocalizationManager
    let e: EndlessTableDTO

    private func sec(_ ms: Int) -> String { String(format: "%.1f s", Double(ms) / 1000) }

    var body: some View {
        Panel(padding: 12) {
            VStack(spacing: 4) {
                SectionTitle(text: loc.t("odds_endless_title"))
                TableRow(cells: [loc.t("odds_col_action"), loc.t("odds_col_time")], header: true)
                TableRow(cells: [loc.t("odds_endless_start"), sec(e.startMs)])
                TableRow(cells: [loc.t("odds_endless_max"), sec(e.maxMs)])
                TableRow(cells: [loc.t("odds_pattern_3"), "+" + sec(e.perMatchMs)])
                TableRow(cells: [loc.t("odds_endless_extra_gem"), "+" + sec(e.perExtraGemMs)])
                TableRow(cells: [loc.t("odds_endless_special"), "+" + sec(e.specialMs)])
                TableRow(cells: [loc.t("odds_endless_joker"), "+" + sec(e.jokerMs)])
                TableRow(cells: [loc.t("odds_endless_cascade"), "+" + sec(e.cascadeMs)])
                TableRow(cells: [loc.t("odds_endless_booster"), "+" + sec(e.boosterMs)])
                TableRow(cells: [loc.t("odds_endless_coins"), loc.tf("odds_endless_coins_fmt", e.coinDiv)])
            }
        }
        Panel(padding: 12) {
            VStack(spacing: 4) {
                SectionTitle(text: loc.t("odds_endless_stages_title"))
                TableRow(cells: [loc.t("result_stage"), loc.t("odds_col_score_from"), loc.t("levels_col_colors"), loc.t("odds_col_time_gain")], header: true)
                ForEach(Array(e.stages.enumerated()), id: \.offset) { _, s in
                    if s.count == 4 {
                        TableRow(cells: ["\(s[0])", s[1].formatted(), "\(s[2])", "\(s[3])%"])
                    }
                }
            }
        }
    }
}

struct LevelsTableSection: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    let tables: ProbabilityTablesDTO?

    var body: some View {
        if let t = tables {
            Panel(padding: 10) {
                VStack(spacing: 2) {
                    TableRow(cells: ["#", loc.t("game_moves"), loc.t("levels_col_colors"), loc.t("game_goals"), "★1", "★3", loc.t("levels_col_reward")], header: true)
                    ForEach(t.levels) { l in
                        HStack(spacing: 4) {
                            Text("\(l.n)").frame(maxWidth: .infinity, alignment: .leading)
                            Text("\(l.moves)").frame(maxWidth: .infinity)
                            Text("\(l.colors)").frame(maxWidth: .infinity)
                            HStack(spacing: 2) {
                                ForEach(Array(l.goals.enumerated()), id: \.offset) { _, g in
                                    GoalIcon(kind: g[0], size: 16)
                                    Text("\(g[1])")
                                }
                            }
                            .frame(maxWidth: .infinity)
                            Text(l.stars[safe: 0].map { "\($0)" } ?? "-").frame(maxWidth: .infinity)
                            Text(l.stars[safe: 2].map { "\($0)" } ?? "-").frame(maxWidth: .infinity)
                            Text("\(l.reward)").frame(maxWidth: .infinity)
                        }
                        .font(.system(size: 12, weight: .semibold, design: .rounded))
                        .foregroundColor(.white)
                        .lineLimit(1)
                        .minimumScaleFactor(0.55)
                        .padding(.vertical, 4)
                        .padding(.horizontal, 6)
                        .background(RoundedRectangle(cornerRadius: 6).fill(l.n == app.nextLevelToPlay ? Color.jgMagenta.opacity(0.4) : Color.clear))
                    }
                    Text(loc.t("levels_table_note"))
                        .font(.system(size: 11, weight: .medium, design: .rounded))
                        .foregroundColor(.white.opacity(0.7))
                        .padding(.top, 6)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}

struct RanksSection: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    let tables: ProbabilityTablesDTO?

    var body: some View {
        if let t = tables {
            Panel(padding: 10) {
                VStack(spacing: 2) {
                    SectionTitle(text: loc.t("ranks_title"))
                    Text(loc.t("ranks_note"))
                        .font(.system(size: 12, weight: .medium, design: .rounded))
                        .foregroundColor(.white.opacity(0.75))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.bottom, 6)
                    TableRow(cells: [loc.t("ranks_col_rank"), loc.t("ranks_col_xp"), loc.t("ranks_col_bonus")], header: true)
                    ForEach(t.ranks, id: \.self) { r in
                        TableRow(cells: [loc.tf("menu_rank_short_fmt", r[0]), r[1].formatted(), r[0] == 1 ? "—" : "+\(r[2])"],
                                 highlight: r[0] == app.state?.rank)
                    }
                }
            }
        }
    }
}

struct SimulatorSection: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var level = 1
    @State private var result: SimulationDTO?
    @State private var running = false
    private let runs = 100

    var body: some View {
        Panel(padding: 14) {
            VStack(spacing: 12) {
                SectionTitle(text: loc.t("sim_title"))
                Text(loc.tf("sim_desc_fmt", runs))
                    .font(.system(size: 13, weight: .medium, design: .rounded))
                    .foregroundColor(.white.opacity(0.85))
                    .fixedSize(horizontal: false, vertical: true)
                HStack(spacing: 16) {
                    ImageButton(name: "btn_minus", height: 48, disabled: level <= 1) { level -= 1; result = nil }
                    OutlinedText(text: loc.tf("game_level_fmt", level), size: 22)
                        .frame(minWidth: 130)
                    ImageButton(name: "btn_plus", height: 48, disabled: level >= (app.state?.levels.count ?? 30)) { level += 1; result = nil }
                }
                PillButton(title: running ? loc.t("sim_running") : loc.t("sim_run"), height: 46, disabled: running) {
                    running = true
                    Task { @MainActor in
                        try? await Task.sleep(nanoseconds: 50_000_000)
                        result = app.simulate(level: level, runs: runs)
                        running = false
                    }
                }
                if let r = result {
                    VStack(spacing: 4) {
                        TableRow(cells: [loc.t("sim_win_rate"), String(format: "%.1f%%", r.winPct)])
                        TableRow(cells: [loc.t("sim_avg_stars"), String(format: "%.2f", r.avgStars)])
                        TableRow(cells: [loc.t("sim_avg_score"), r.avgScore.formatted()])
                        TableRow(cells: [loc.t("sim_moves_left"), String(format: "%.1f", r.avgMovesLeft)])
                        HStack(alignment: .bottom, spacing: 10) {
                            ForEach(0..<4, id: \.self) { s in
                                let v = r.starDist[safe: s] ?? 0
                                VStack(spacing: 3) {
                                    Text("\(v)").font(.system(size: 11, weight: .bold)).foregroundColor(.white)
                                    RoundedRectangle(cornerRadius: 4)
                                        .fill(LinearGradient(colors: [.jgGold, .jgMagenta], startPoint: .top, endPoint: .bottom))
                                        .frame(height: max(4, CGFloat(v) / CGFloat(max(1, r.runs)) * 90))
                                    Text(s == 0 ? loc.t("sim_failed") : String(repeating: "★", count: s))
                                        .font(.system(size: 11, weight: .bold))
                                        .foregroundColor(.jgGold)
                                }
                                .frame(maxWidth: .infinity)
                            }
                        }
                        .frame(height: 130)
                        .padding(.top, 6)
                    }
                }
            }
        }
        .onAppear { level = app.nextLevelToPlay }
    }
}
