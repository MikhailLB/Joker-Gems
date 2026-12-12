import SwiftUI

struct RecordsView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var tab = DebugArgs.tab

    var body: some View {
        ZStack {
            ScreenBackground(vertical: "bg_game_vertical", horizontal: "bg_game_horizontal")
            VStack(spacing: 10) {
                ScreenHeader(title: loc.t("records_title"))
                TabStrip(titles: [loc.t("records_tab_endless"), achievementsTitle, loc.t("records_tab_stats")], selection: $tab)
                ScrollView(showsIndicators: false) {
                    VStack(spacing: 12) {
                        switch tab {
                        case 0: EndlessRecordsSection()
                        case 1: AchievementsSection()
                        default: StatsSection()
                        }
                    }
                    .frame(maxWidth: 640)
                    .padding(.horizontal, 14)
                    .padding(.bottom, 24)
                }
            }
        }
    }

    private var achievementsTitle: String {
        let ready = app.state?.achievementsReady ?? 0
        return ready > 0 ? "\(loc.t("records_tab_achievements")) (\(ready))" : loc.t("records_tab_achievements")
    }
}

struct EndlessRecordsSection: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        let stats = app.state?.stats
        let records = app.state?.recordList ?? []
        Panel {
            VStack(spacing: 12) {
                HStack(spacing: 14) {
                    statBox(loc.t("records_best_score"), (stats?.endlessBest ?? 0).formatted(), icon: "crown.fill")
                    statBox(loc.t("records_best_stage"), "\(stats?.endlessBestStage ?? 0)", icon: "flag.checkered")
                    statBox(loc.t("records_games"), "\(stats?.endlessGames ?? 0)", icon: "hourglass")
                }
                PillButton(title: loc.t("menu_endless"), height: 48, tint: .jgGoldDeep) { app.startEndless() }
            }
        }
        Panel {
            VStack(spacing: 4) {
                SectionTitle(text: loc.t("records_top10"))
                if records.isEmpty {
                    Text(loc.t("records_empty"))
                        .font(.system(size: 14, weight: .semibold, design: .rounded))
                        .foregroundColor(.white.opacity(0.8))
                        .multilineTextAlignment(.center)
                        .padding(.vertical, 18)
                } else {
                    TableRow(cells: ["#", loc.t("game_score"), loc.t("result_stage"), loc.t("records_date")], header: true)
                    ForEach(records) { r in
                        TableRow(cells: [medal(r.place), r.score.formatted(), "\(r.stage)",
                                         r.date.formatted(.dateTime.day().month(.abbreviated).hour().minute())],
                                 highlight: r.place == 1)
                    }
                }
            }
        }
    }

    private func medal(_ place: Int) -> String {
        switch place {
        case 1: return "🥇"
        case 2: return "🥈"
        case 3: return "🥉"
        default: return "\(place)"
        }
    }

    private func statBox(_ title: String, _ value: String, icon: String) -> some View {
        VStack(spacing: 4) {
            Image(systemName: icon)
                .font(.system(size: 20, weight: .black))
                .foregroundColor(.jgGold)
            Text(value)
                .font(.system(size: 20, weight: .black, design: .rounded))
                .foregroundColor(.white)
                .monospacedDigit()
                .lineLimit(1)
                .minimumScaleFactor(0.5)
            Text(title)
                .font(.system(size: 11, weight: .heavy, design: .rounded))
                .foregroundColor(.white.opacity(0.75))
                .multilineTextAlignment(.center)
                .lineLimit(2)
                .minimumScaleFactor(0.7)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 10)
        .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(0.3)))
    }
}

struct AchievementsSection: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        let list = app.state?.achievements ?? []
        let done = list.filter(\.claimed).count
        Panel(padding: 12) {
            VStack(spacing: 6) {
                HStack {
                    SectionTitle(text: loc.tf("records_ach_progress_fmt", done, list.count))
                }
                ProgressBarView(value: Double(done) / Double(max(1, list.count)), height: 10)
            }
        }
        ForEach(sorted(list)) { a in
            AchievementRow(achievement: a)
        }
    }

    /// Claimable first, then in progress, claimed last; config order inside each group.
    private func sorted(_ list: [AchievementDTO]) -> [AchievementDTO] {
        func group(_ a: AchievementDTO) -> Int { a.ready ? 0 : (a.claimed ? 2 : 1) }
        return list.sorted { (group($0), $0.id) < (group($1), $1.id) }
    }
}

struct AchievementRow: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    let achievement: AchievementDTO

    static let icons = ["checkmark.seal.fill", "star.fill", "diamond.fill", "bolt.fill", "theatermasks.fill", "snowflake",
                        "flame.fill", "hourglass", "crown.fill", "flag.checkered", "medal.fill", "arrow.up.circle.fill",
                        "paintpalette.fill", "hammer.fill"]

    var body: some View {
        let a = achievement
        HStack(spacing: 12) {
            ZStack {
                Circle()
                    .fill(a.claimed ? Color.jgGoldDeep.opacity(0.85) : Color.black.opacity(0.35))
                Image(systemName: Self.icons[safe: a.metric] ?? "star.fill")
                    .font(.system(size: 20, weight: .black))
                    .foregroundColor(a.claimed ? .white : (a.ready ? .jgGold : .white.opacity(0.6)))
            }
            .frame(width: 44, height: 44)
            .overlay(Circle().stroke(Color.jgGold, lineWidth: a.ready ? 2 : 1))

            VStack(alignment: .leading, spacing: 4) {
                Text(loc.tf("ach_m\(a.metric)_fmt", a.threshold.formatted()))
                    .font(.system(size: 14, weight: .heavy, design: .rounded))
                    .foregroundColor(.white)
                    .lineLimit(2)
                    .minimumScaleFactor(0.8)
                HStack(spacing: 6) {
                    ProgressBarView(value: Double(a.progress) / Double(max(1, a.threshold)), height: 8)
                    Text("\(a.progress.formatted())/\(a.threshold.formatted())")
                        .font(.system(size: 11, weight: .bold, design: .rounded))
                        .foregroundColor(.white.opacity(0.75))
                        .monospacedDigit()
                        .lineLimit(1)
                        .fixedSize()
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            if a.claimed {
                Image(systemName: "checkmark.circle.fill")
                    .font(.system(size: 26))
                    .foregroundStyle(.white, Color.green)
            } else if a.ready {
                PriceButton(price: a.reward) { app.claimAchievement(a.id) }
            } else {
                HStack(spacing: 3) {
                    Image("coin").resizable().frame(width: 18, height: 18)
                    Text(a.reward.formatted())
                        .font(.system(size: 13, weight: .heavy, design: .rounded))
                        .foregroundColor(.white.opacity(0.7))
                }
            }
        }
        .padding(10)
        .background(RoundedRectangle(cornerRadius: 16).fill(Color.jgPurpleDeep.opacity(a.ready ? 0.95 : 0.8)))
        .overlay(RoundedRectangle(cornerRadius: 16).stroke(a.ready ? Color.jgGold : Color.jgGold.opacity(0.35), lineWidth: a.ready ? 2 : 1))
    }
}

struct StatsSection: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        let s = app.state?.stats
        let levels = app.state?.levels ?? []
        let rows: [(String, String)] = [
            (loc.t("stats_levels_done"), "\(levels.filter { $0.stars > 0 }.count) / \(levels.count)"),
            (loc.t("stats_stars"), "\(s?.totalStars ?? 0) / \(levels.count * 3)"),
            (loc.t("stats_wins"), "\(s?.levelsWon ?? 0)"),
            (loc.t("stats_losses"), "\(s?.levelsLost ?? 0)"),
            (loc.t("stats_best_level_score"), (s?.bestScore ?? 0).formatted()),
            (loc.t("stats_moves"), (s?.movesMade ?? 0).formatted()),
            (loc.t("stats_gems"), (s?.gemsCleared ?? 0).formatted()),
            (loc.t("stats_specials"), (s?.specialsMade ?? 0).formatted()),
            (loc.t("stats_jokers"), (s?.jokersMade ?? 0).formatted()),
            (loc.t("stats_ice"), (s?.iceBroken ?? 0).formatted()),
            (loc.t("stats_combo"), "x\(s?.bestCombo ?? 0)"),
            (loc.t("stats_boosters"), (s?.boostersUsed ?? 0).formatted()),
            (loc.t("records_games"), "\(s?.endlessGames ?? 0)"),
            (loc.t("records_best_score"), (s?.endlessBest ?? 0).formatted()),
        ]
        Panel {
            VStack(spacing: 2) {
                ForEach(Array(rows.enumerated()), id: \.offset) { i, row in
                    HStack {
                        Text(row.0).foregroundColor(.white.opacity(0.85))
                        Spacer()
                        Text(row.1).foregroundColor(.jgGold).monospacedDigit()
                    }
                    .font(.system(size: 15, weight: .heavy, design: .rounded))
                    .padding(.vertical, 6)
                    .padding(.horizontal, 6)
                    .background(RoundedRectangle(cornerRadius: 8).fill(i % 2 == 0 ? Color.black.opacity(0.22) : .clear))
                }
            }
        }
    }
}
