import SwiftUI

struct GameView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            ZStack {
                ScreenBackground(vertical: "bg_game_vertical", horizontal: "bg_game_horizontal")
                if landscape {
                    landscapeLayout(geo.size)
                } else {
                    portraitLayout(geo.size)
                }
                if let stage = app.stageBanner {
                    StageBanner(stage: stage)
                        .transition(.scale(scale: 0.4).combined(with: .opacity))
                        .allowsHitTesting(false)
                        .zIndex(4)
                }
                if app.paused, app.result == nil {
                    PauseOverlay().transition(.opacity).zIndex(5)
                }
                if let result = app.result {
                    ResultOverlay(info: result).transition(.opacity).zIndex(6)
                }
                if app.showTutorial {
                    TutorialOverlay()
                        .zIndex(7)
                        .onAppear { app.tutorialVisible = true }
                        .onDisappear { app.tutorialVisible = false }
                }
            }
        }
    }

    private func portraitLayout(_ size: CGSize) -> some View {
        let boardSide = min(size.width - 12, size.height * 0.56)
        return VStack(spacing: 10) {
            topBar
            HudPanel(compact: false)
                .padding(.horizontal, 12)
            Spacer(minLength: 0)
            BoardView(scene: app.scene)
                .frame(width: boardSide, height: boardSide)
            Spacer(minLength: 0)
            BoosterBar(vertical: false)
                .padding(.bottom, 14)
        }
        .padding(.top, 4)
    }

    private func landscapeLayout(_ size: CGSize) -> some View {
        let boardSide = min(size.height - 16, size.width * 0.56)
        return HStack(spacing: 14) {
            VStack(spacing: 10) {
                topBar
                HudPanel(compact: true)
                Spacer(minLength: 0)
                BoosterBar(vertical: false)
                    .padding(.bottom, 6)
            }
            .frame(maxWidth: .infinity)
            BoardView(scene: app.scene)
                .frame(width: boardSide, height: boardSide)
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 8)
    }

    private var topBar: some View {
        HStack {
            ImageButton(name: "btn_pause", height: 46) {
                withAnimation { app.paused = true }
            }
            Spacer()
            OutlinedText(text: app.hud?.isEndless == true ? loc.t("game_endless_title") : loc.tf("game_level_fmt", app.hud?.level ?? 1), size: 24)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
                .layoutPriority(1)
            Spacer()
            CoinPill(amount: app.shownCoins, height: 34)
        }
        .padding(.horizontal, 12)
    }
}

struct HudPanel: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    let compact: Bool

    var body: some View {
        if let endless = app.hud?.endless {
            EndlessHud(endless: endless, score: app.hud?.score ?? 0)
        } else {
            campaignHud
        }
    }

    private var campaignHud: some View {
        let hud = app.hud
        return Panel(padding: 12) {
            VStack(spacing: 10) {
                HStack(alignment: .center, spacing: 14) {
                    VStack(spacing: 0) {
                        Text("\(hud?.movesLeft ?? 0)")
                            .font(.system(size: 34, weight: .black, design: .rounded))
                            .foregroundStyle(LinearGradient(colors: [.white, (hud?.movesLeft ?? 9) <= 3 ? .red : .jgGold], startPoint: .top, endPoint: .bottom))
                            .monospacedDigit()
                            .contentTransition(.numericText())
                        Text(loc.t("game_moves"))
                            .font(.system(size: 11, weight: .heavy, design: .rounded))
                            .foregroundColor(.white.opacity(0.8))
                            .textCase(.uppercase)
                    }
                    .frame(minWidth: 70)
                    .padding(.vertical, 4)
                    .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(0.35)))

                    VStack(spacing: 4) {
                        Text(loc.t("game_goals"))
                            .font(.system(size: 11, weight: .heavy, design: .rounded))
                            .foregroundColor(.white.opacity(0.8))
                            .textCase(.uppercase)
                        HStack(spacing: 16) {
                            ForEach(Array((hud?.goalList ?? []).enumerated()), id: \.offset) { _, goal in
                                GoalChip(goal: goal, size: compact ? 34 : 38)
                            }
                        }
                    }
                    .frame(maxWidth: .infinity)
                }
                ScoreStarsBar(score: hud?.score ?? 0, thresholds: hud?.thresholds ?? [1, 2, 3])
            }
        }
    }
}

struct EndlessHud: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    let endless: EndlessDTO
    let score: Int
    @State private var popup: (id: Int, ms: Int)?

    var body: some View {
        let timeMs = app.endlessTimeMs
        let low = timeMs < 10_000
        let span = max(1, endless.stageTo - endless.stageFrom)
        Panel(padding: 12) {
            VStack(spacing: 9) {
                HStack(alignment: .center, spacing: 12) {
                    VStack(spacing: 0) {
                        Text(String(format: "%.1f", Double(timeMs) / 1000))
                            .font(.system(size: 32, weight: .black, design: .rounded))
                            .foregroundStyle(LinearGradient(colors: [.white, low ? .red : .jgCyan], startPoint: .top, endPoint: .bottom))
                            .monospacedDigit()
                        Text(loc.t("game_time"))
                            .font(.system(size: 11, weight: .heavy, design: .rounded))
                            .foregroundColor(.white.opacity(0.8))
                            .textCase(.uppercase)
                    }
                    .frame(minWidth: 84)
                    .padding(.vertical, 4)
                    .background(RoundedRectangle(cornerRadius: 14).fill(Color.black.opacity(0.35)))
                    .overlay(alignment: .top) {
                        if let popup {
                            Text(String(format: "+%.1fs", Double(popup.ms) / 1000))
                                .font(.system(size: 18, weight: .black, design: .rounded))
                                .foregroundColor(.green)
                                .shadow(color: .black, radius: 2)
                                .id(popup.id)
                                .transition(.asymmetric(insertion: .move(edge: .bottom).combined(with: .opacity), removal: .opacity))
                                .offset(y: -20)
                        }
                    }

                    VStack(spacing: 5) {
                        HStack {
                            Text(loc.tf("game_stage_fmt", endless.stage))
                                .font(.system(size: 16, weight: .black, design: .rounded))
                                .foregroundColor(.jgGold)
                            Spacer()
                            Text(loc.tf("game_time_bonus_fmt", endless.gainPct))
                                .font(.system(size: 11, weight: .heavy, design: .rounded))
                                .foregroundColor(.white.opacity(0.75))
                        }
                        ProgressBarView(value: Double(timeMs) / Double(max(1, endless.timeMaxMs)), height: 12,
                                        colors: low ? [.red, .orange] : [.jgCyan, .green])
                        HStack {
                            Text(loc.tf("game_best_fmt", max(endless.best, score).formatted()))
                                .font(.system(size: 11, weight: .heavy, design: .rounded))
                                .foregroundColor(score > endless.best && endless.best > 0 ? .jgGold : .white.opacity(0.75))
                            Spacer()
                        }
                    }
                    .frame(maxWidth: .infinity)
                }
                VStack(spacing: 4) {
                    HStack {
                        Text(loc.t("game_score"))
                            .font(.system(size: 12, weight: .heavy, design: .rounded))
                            .foregroundColor(.white.opacity(0.8))
                        Spacer()
                        Text(score.formatted())
                            .font(.system(size: 16, weight: .black, design: .rounded))
                            .foregroundColor(.jgGold)
                            .monospacedDigit()
                    }
                    ProgressBarView(value: Double(score - endless.stageFrom) / Double(span), height: 10)
                }
            }
        }
        .animation(.easeOut(duration: 0.3), value: score)
        .onChange(of: app.timeGain.id) { _ in
            let gain = app.timeGain
            withAnimation(.spring(response: 0.3, dampingFraction: 0.6)) { popup = gain }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.1) {
                if popup?.id == gain.id {
                    withAnimation(.easeOut(duration: 0.3)) { popup = nil }
                }
            }
        }
    }
}

struct StageBanner: View {
    @EnvironmentObject var loc: LocalizationManager
    let stage: Int

    var body: some View {
        VStack(spacing: 4) {
            OutlinedText(text: loc.tf("game_stage_fmt", stage), size: 44)
            Text(loc.t("game_stage_up"))
                .font(.system(size: 16, weight: .heavy, design: .rounded))
                .foregroundColor(.white)
        }
        .padding(.horizontal, 28)
        .padding(.vertical, 14)
        .background(Capsule().fill(Color.jgPurpleDeep.opacity(0.88)))
        .overlay(Capsule().stroke(Color.jgGold, lineWidth: 3))
        .shadow(color: .jgMagenta.opacity(0.7), radius: 20)
    }
}

struct ScoreStarsBar: View {
    @EnvironmentObject var loc: LocalizationManager
    let score: Int
    let thresholds: [Int]

    var body: some View {
        let top = Double(max(1, thresholds.last ?? 1))
        VStack(spacing: 4) {
            HStack {
                Text(loc.t("game_score"))
                    .font(.system(size: 12, weight: .heavy, design: .rounded))
                    .foregroundColor(.white.opacity(0.8))
                Spacer()
                Text(score.formatted())
                    .font(.system(size: 16, weight: .black, design: .rounded))
                    .foregroundColor(.jgGold)
                    .monospacedDigit()
            }
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    ProgressBarView(value: Double(score) / top, height: 12)
                    ForEach(Array(thresholds.enumerated()), id: \.offset) { _, t in
                        Image("icon_star")
                            .resizable()
                            .frame(width: 20, height: 20)
                            .saturation(score >= t ? 1 : 0)
                            .opacity(score >= t ? 1 : 0.7)
                            .position(x: geo.size.width * CGFloat(Double(t) / top) - 8, y: 6)
                    }
                }
            }
            .frame(height: 14)
        }
        .animation(.easeOut(duration: 0.4), value: score)
    }
}

struct BoosterBar: View {
    @EnvironmentObject var app: AppState
    let vertical: Bool

    var body: some View {
        HStack(spacing: 22) {
            BoosterButton(image: "booster_hammer", kind: 0, active: app.hammerArmed) { app.tapHammer() }
            BoosterButton(image: "booster_shuffle", kind: 1, active: false) { app.tapShuffle() }
            BoosterButton(image: "booster_moves", kind: 2, active: false,
                          faceLabel: app.hud?.isEndless == true ? "+\(app.state?.timeBoosterSec ?? 10)s" : nil) { app.tapExtraMoves() }
        }
    }
}

struct BoosterButton: View {
    @EnvironmentObject var app: AppState
    let image: String
    let kind: Int
    let active: Bool
    /// Replaces the number baked into the artwork (the +moves booster grants time in Endless).
    var faceLabel: String? = nil
    let action: () -> Void
    @State private var glow = false

    var body: some View {
        let count = app.inventory(kind)
        Button {
            app.sound.playTap()
            action()
        } label: {
            Image(image)
                .resizable()
                .scaledToFit()
                .frame(width: 64, height: 64)
                .overlay {
                    if let faceLabel {
                        Circle()
                            .fill(RadialGradient(colors: [Color(red: 0.55, green: 0.2, blue: 0.85), .jgPurpleDeep], center: .center, startRadius: 1, endRadius: 24))
                            .frame(width: 46, height: 46)
                            .overlay(
                                Text(faceLabel)
                                    .font(.system(size: 17, weight: .black, design: .rounded))
                                    .foregroundStyle(LinearGradient(colors: [.white, .jgGold], startPoint: .top, endPoint: .bottom))
                                    .minimumScaleFactor(0.6)
                                    .padding(3)
                            )
                    }
                }
                .shadow(color: active ? .jgGold : .black.opacity(0.5), radius: active ? 14 : 4)
                .scaleEffect(active && glow ? 1.08 : 1)
                .overlay(alignment: .bottomTrailing) {
                    Group {
                        if count > 0 {
                            Text("\(count)")
                                .font(.system(size: 14, weight: .black, design: .rounded))
                                .frame(minWidth: 22, minHeight: 22)
                        } else {
                            HStack(spacing: 2) {
                                Image("coin").resizable().frame(width: 14, height: 14)
                                Text("\(app.boosterPrice(kind))")
                                    .font(.system(size: 12, weight: .black, design: .rounded))
                            }
                            .padding(.horizontal, 5)
                            .frame(minHeight: 22)
                        }
                    }
                    .foregroundColor(.white)
                    .background(Capsule().fill(Color.jgMagenta))
                    .overlay(Capsule().stroke(Color.jgGold, lineWidth: 1.5))
                    .offset(x: 6, y: 4)
                }
        }
        .buttonStyle(PressableStyle())
        .opacity(app.busy ? 0.6 : 1)
        .onAppear {
            withAnimation(.easeInOut(duration: 0.5).repeatForever(autoreverses: true)) { glow = true }
        }
    }
}

struct PauseOverlay: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @EnvironmentObject var sound: SoundHapticsManager

    var body: some View {
        ZStack {
            Color.black.opacity(0.6).ignoresSafeArea()
            Panel(padding: 22) {
                VStack(spacing: 16) {
                    OutlinedText(text: loc.t("pause_title"), size: 30)
                    HStack(spacing: 20) {
                        ImageButton(name: sound.soundEnabled ? "btn_sound_on" : "btn_sound_off", height: 64) {
                            sound.soundEnabled.toggle()
                        }
                        ImageButton(name: "btn_play_round", height: 84) {
                            withAnimation { app.paused = false }
                        }
                        RoundIconButton(systemName: "questionmark", size: 64) {
                            app.showTutorial = true
                        }
                    }
                    ImageButton(name: "btn_restart", height: 54) { app.restart() }
                    ImageButton(name: "btn_levels", height: 54) { app.go(.levels) }
                    ImageButton(name: "btn_menu", height: 54) { app.go(.menu) }
                }
                .frame(width: 270)
            }
        }
    }
}

struct ResultOverlay: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    let info: AppState.ResultInfo
    @State private var shownStars = 0
    @State private var appear = false

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            ZStack {
                Color.black.opacity(0.62).ignoresSafeArea()
                VStack(spacing: landscape ? 6 : 14) {
                    if info.endless {
                        VStack(spacing: 2) {
                            Image(systemName: "hourglass")
                                .font(.system(size: landscape ? 34 : 48, weight: .black))
                                .foregroundStyle(LinearGradient(colors: [.white, .jgGold], startPoint: .top, endPoint: .bottom))
                            OutlinedText(text: loc.t("result_time_up"), size: landscape ? 34 : 44)
                        }
                        .scaleEffect(appear ? 1 : 0.4)
                    } else {
                        Image(info.won ? "banner_success" : "banner_defeat")
                            .resizable()
                            .scaledToFit()
                            .frame(width: min(geo.size.width * 0.86, landscape ? 340 : 420))
                            .scaleEffect(appear ? 1 : 0.4)
                    }
                    Panel(padding: landscape ? 12 : 18) {
                        VStack(spacing: landscape ? 8 : 12) {
                            if info.endless {
                                endlessBody(landscape: landscape)
                            } else if info.won {
                                StarsRow(count: shownStars, size: landscape ? 40 : 54, spacing: 8)
                                if info.newBest {
                                    Text(loc.t("result_new_best"))
                                        .font(.system(size: 14, weight: .black, design: .rounded))
                                        .foregroundColor(.jgGold)
                                }
                            } else {
                                Text(loc.t("result_out_of_moves"))
                                    .font(.system(size: 17, weight: .bold, design: .rounded))
                                    .foregroundColor(.white)
                                    .multilineTextAlignment(.center)
                            }
                            if !info.endless {
                                row(loc.t("game_score"), value: info.score.formatted())
                            }
                            if info.finale > 0 {
                                row(loc.t("result_finale"), value: "+\(info.finale.formatted())")
                            }
                            if info.won || info.endless {
                                HStack {
                                    Text(loc.t("result_reward")).foregroundColor(.white.opacity(0.85))
                                    Spacer()
                                    Image("coin").resizable().frame(width: 24, height: 24)
                                    Text("+\(info.reward)").foregroundColor(.jgGold)
                                }
                                .font(.system(size: 17, weight: .heavy, design: .rounded))
                            }
                            row(loc.t("result_xp"), value: "+\(info.xp)")
                            if info.rankedUp {
                                Text(loc.tf("result_rank_up_fmt", app.state?.rank ?? 1, info.rankReward))
                                    .font(.system(size: 14, weight: .black, design: .rounded))
                                    .foregroundColor(.jgCyan)
                                    .multilineTextAlignment(.center)
                            }
                            buttons(landscape: landscape)
                        }
                        .frame(width: landscape ? 360 : 290)
                    }
                }
            }
        }
        .onAppear {
            withAnimation(.spring(response: 0.5, dampingFraction: 0.6)) { appear = true }
            for i in 0..<info.stars {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.35 + Double(i) * 0.3) {
                    withAnimation(.spring(response: 0.3, dampingFraction: 0.5)) { shownStars = i + 1 }
                    app.sound.playCoins()
                }
            }
        }
    }

    private func row(_ title: String, value: String) -> some View {
        HStack {
            Text(title).foregroundColor(.white.opacity(0.85))
            Spacer()
            Text(value).foregroundColor(.white).monospacedDigit()
        }
        .font(.system(size: 17, weight: .heavy, design: .rounded))
    }

    @ViewBuilder
    private func endlessBody(landscape: Bool) -> some View {
        Text(info.score.formatted())
            .font(.system(size: landscape ? 34 : 44, weight: .black, design: .rounded))
            .foregroundStyle(LinearGradient(colors: [.white, .jgGold], startPoint: .top, endPoint: .bottom))
            .monospacedDigit()
        if info.newBest {
            Text(loc.t("result_new_record"))
                .font(.system(size: 15, weight: .black, design: .rounded))
                .foregroundColor(.jgGold)
        } else if info.recordRank > 0 {
            Text(loc.tf("result_record_place_fmt", info.recordRank))
                .font(.system(size: 14, weight: .heavy, design: .rounded))
                .foregroundColor(.jgCyan)
        }
        row(loc.t("result_stage"), value: "\(info.stage)")
        row(loc.t("result_best"), value: (app.state?.stats.endlessBest ?? info.score).formatted())
    }

    @ViewBuilder
    private func buttons(landscape: Bool) -> some View {
        let h: CGFloat = landscape ? 44 : 52
        if info.endless {
            PillButton(title: loc.t("result_play_again"), height: h + 4) { app.restart() }
            HStack(spacing: 10) {
                RoundIconButton(systemName: "trophy.fill", size: h) { app.go(.records) }
                ImageButton(name: "btn_menu", height: h) { app.go(.menu) }
            }
        } else if info.won {
            if info.level < (app.state?.levels.count ?? 30) {
                ImageButton(name: "btn_next_level", height: h + 6) { app.nextLevel() }
            }
            HStack(spacing: 10) {
                ImageButton(name: "btn_restart", height: h) { app.restart() }
                ImageButton(name: "btn_menu", height: h) { app.go(.menu) }
            }
        } else {
            let count = app.inventory(2)
            let amount = app.state?.movesBoosterAmount ?? 5
            PillButton(title: count > 0 ? loc.tf("result_continue_owned_fmt", amount, count) : loc.tf("result_continue_fmt", amount, app.boosterPrice(2)),
                       icon: count > 0 ? nil : "coin", height: h) {
                app.tapExtraMoves()
            }
            HStack(spacing: 10) {
                ImageButton(name: "btn_restart", height: h) { app.restart() }
                ImageButton(name: "btn_menu", height: h) { app.go(.menu) }
            }
        }
    }
}

struct TutorialOverlay: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            ZStack {
                Color.black.opacity(0.65).ignoresSafeArea()
                Panel(padding: 18) {
                    VStack(spacing: landscape ? 8 : 12) {
                        OutlinedText(text: loc.t("tutorial_title"), size: 24)
                        ScrollView(showsIndicators: false) {
                            VStack(alignment: .leading, spacing: 10) {
                                ForEach(TutorialRule.all, id: \.key) { rule in
                                    HStack(spacing: 12) {
                                        rule.icon.frame(width: 44, height: 44)
                                        Text(loc.t(rule.key))
                                            .font(.system(size: 14, weight: .semibold, design: .rounded))
                                            .foregroundColor(.white)
                                            .fixedSize(horizontal: false, vertical: true)
                                    }
                                }
                            }
                        }
                        .frame(maxHeight: geo.size.height * (landscape ? 0.6 : 0.68))
                        PillButton(title: loc.t("tutorial_ok"), height: 48) {
                            if app.state?.tutorialSeen == true {
                                app.showTutorial = false
                            } else {
                                app.dismissTutorial()
                            }
                        }
                    }
                    .frame(width: min(geo.size.width * 0.86, 380))
                }
            }
        }
    }
}

struct TutorialRule {
    let key: String
    let icon: AnyView

    static let all: [TutorialRule] = [
        TutorialRule(key: "tutorial_swap", icon: AnyView(HStack(spacing: -10) { gem(0); gem(0); gem(0) })),
        TutorialRule(key: "tutorial_line", icon: AnyView(gem(4).overlay(Rectangle().fill(.white.opacity(0.9)).frame(height: 5)))),
        TutorialRule(key: "tutorial_bomb", icon: AnyView(gem(5).overlay(Circle().stroke(Color.jgGold, lineWidth: 3)))),
        TutorialRule(key: "tutorial_joker", icon: AnyView(Image("joker_gem").resizable().scaledToFit())),
        TutorialRule(key: "tutorial_ice", icon: AnyView(GoalIcon(kind: GemKind.iceGoal, size: 40))),
        TutorialRule(key: "tutorial_specials_goal", icon: AnyView(GoalIcon(kind: GemKind.specialsGoal, size: 40))),
        TutorialRule(key: "tutorial_endless", icon: AnyView(Image(systemName: "hourglass").font(.system(size: 30, weight: .black)).foregroundColor(.jgGold))),
        TutorialRule(key: "tutorial_goals", icon: AnyView(Image("icon_star").resizable().scaledToFit())),
        TutorialRule(key: "tutorial_boosters", icon: AnyView(Image("booster_hammer").resizable().scaledToFit())),
    ]

    private static func gem(_ k: Int) -> some View {
        Image("gem_\(k)").resizable().scaledToFit().frame(width: 30, height: 30)
    }
}
