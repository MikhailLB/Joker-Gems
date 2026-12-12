import SwiftUI

struct LevelSelectView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var preview: LevelDTO?

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            let columns = landscape ? 8 : 5
            let cell = min(92, (geo.size.width - 40) / CGFloat(columns) - 8)
            ZStack {
                ScreenBackground(vertical: "bg_game_vertical", horizontal: "bg_game_horizontal")
                VStack(spacing: 8) {
                    ScreenHeader(title: loc.t("levels_title"))
                    HStack(spacing: 6) {
                        Image("icon_star").resizable().frame(width: 22, height: 22)
                        Text("\(app.state?.stats.totalStars ?? 0) / \((app.state?.levels.count ?? 30) * 3)")
                            .font(.system(size: 16, weight: .heavy, design: .rounded))
                            .foregroundColor(.white)
                            .monospacedDigit()
                    }
                    ScrollView(showsIndicators: false) {
                        LazyVGrid(columns: Array(repeating: GridItem(.fixed(cell), spacing: 8), count: columns), spacing: 12) {
                            ForEach(app.state?.levels ?? []) { level in
                                LevelTile(level: level, size: cell) {
                                    if level.unlocked {
                                        app.sound.playTap()
                                        withAnimation(.spring(response: 0.35, dampingFraction: 0.8)) { preview = level }
                                    } else {
                                        app.sound.playInvalid()
                                        app.showToast(loc.t("err_locked"))
                                    }
                                }
                            }
                        }
                        .padding(.vertical, 10)
                        .padding(.horizontal, landscape ? 60 : 16)
                    }
                }
                if let level = preview {
                    Color.black.opacity(0.55).ignoresSafeArea()
                        .onTapGesture { withAnimation { preview = nil } }
                    LevelPreviewCard(level: level) {
                        preview = nil
                        app.startLevel(level.n)
                    } close: {
                        withAnimation { preview = nil }
                    }
                    .transition(.scale.combined(with: .opacity))
                    .zIndex(2)
                }
            }
        }
    }
}

struct LevelTile: View {
    let level: LevelDTO
    let size: CGFloat
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            VStack(spacing: 2) {
                ZStack {
                    Image("level_button").resizable().scaledToFit()
                        .saturation(level.unlocked ? 1 : 0.15)
                        .brightness(level.unlocked ? 0 : -0.15)
                    if level.unlocked {
                        OutlinedText(text: "\(level.n)", size: size * 0.36)
                    } else {
                        Image("icon_lock").resizable().scaledToFit().frame(width: size * 0.42)
                    }
                    if level.ice && level.unlocked {
                        Image(systemName: "snowflake")
                            .font(.system(size: size * 0.16, weight: .black))
                            .foregroundColor(.jgCyan)
                            .offset(x: size * 0.3, y: -size * 0.3)
                    }
                }
                .frame(width: size, height: size)
                StarsRow(count: level.stars, size: size * 0.24, spacing: 0)
                    .opacity(level.unlocked ? 1 : 0.4)
            }
        }
        .buttonStyle(PressableStyle())
    }
}

struct LevelPreviewCard: View {
    @EnvironmentObject var loc: LocalizationManager
    let level: LevelDTO
    let play: () -> Void
    let close: () -> Void

    var body: some View {
        Panel(padding: 20) {
            VStack(spacing: 14) {
                HStack {
                    Spacer()
                    OutlinedText(text: loc.tf("game_level_fmt", level.n), size: 28)
                    Spacer()
                }
                .overlay(alignment: .trailing) {
                    Button(action: close) {
                        Image(systemName: "xmark.circle.fill").font(.system(size: 28)).foregroundStyle(.white, Color.jgMagenta)
                    }
                }
                StarsRow(count: level.stars, size: 34)
                if level.best > 0 {
                    Text(loc.tf("game_best_fmt", level.best.formatted()))
                        .font(.system(size: 14, weight: .heavy, design: .rounded))
                        .foregroundColor(.jgGold)
                }
                OutlinedText(text: loc.t("game_goals"), size: 16)
                HStack(spacing: 18) {
                    ForEach(Array(level.goals.enumerated()), id: \.offset) { _, g in
                        VStack(spacing: 4) {
                            GoalIcon(kind: g[0], size: 46)
                            Text("\(g[1])")
                                .font(.system(size: 18, weight: .heavy, design: .rounded))
                                .foregroundColor(.white)
                        }
                    }
                }
                HStack(spacing: 18) {
                    infoChip(icon: "hand.draw.fill", text: loc.tf("levels_moves_fmt", level.moves))
                    infoChip(icon: "circle.hexagongrid.fill", text: loc.tf("levels_colors_fmt", level.colors))
                }
                HStack(spacing: 6) {
                    Text(loc.t("levels_reward"))
                        .font(.system(size: 15, weight: .bold, design: .rounded))
                        .foregroundColor(.white.opacity(0.85))
                    Image("coin").resizable().frame(width: 22, height: 22)
                    Text("\(level.reward)+")
                        .font(.system(size: 17, weight: .heavy, design: .rounded))
                        .foregroundColor(.jgGold)
                }
                ImageButton(name: "btn_play", height: 64, action: play)
            }
            .frame(width: 290)
        }
    }

    private func infoChip(icon: String, text: String) -> some View {
        HStack(spacing: 5) {
            Image(systemName: icon).foregroundColor(.jgGold)
            Text(text).foregroundColor(.white)
        }
        .font(.system(size: 14, weight: .bold, design: .rounded))
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
        .background(Capsule().fill(Color.black.opacity(0.35)))
    }
}
