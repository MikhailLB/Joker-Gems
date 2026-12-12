import SwiftUI

struct RankBadge: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager

    var body: some View {
        let s = app.state
        let curr = s?.rankXpCurr ?? 0
        let next = s?.rankXpNext ?? 1
        let progress = next > curr ? Double((s?.xp ?? 0) - curr) / Double(next - curr) : 1
        HStack(spacing: 8) {
            Image("upgrade_crown").resizable().scaledToFit().frame(width: 38, height: 38)
            VStack(alignment: .leading, spacing: 3) {
                Text(loc.tf("menu_rank_fmt", s?.rank ?? 1, s?.rankCount ?? 20))
                    .font(.system(size: 13, weight: .heavy, design: .rounded))
                    .foregroundColor(.white)
                ProgressBarView(value: progress, height: 9)
                    .frame(width: 96)
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
        .background(Capsule().fill(Color.jgPurpleDeep.opacity(0.85)))
        .overlay(Capsule().stroke(Color.jgGold, lineWidth: 2))
    }
}

struct MainMenuView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var float = false

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            ZStack {
                ScreenBackground(vertical: "loading_vertical", horizontal: "loading_horizontal", dim: 0.12)
                VStack(spacing: 0) {
                    HStack {
                        RankBadge()
                        Spacer()
                        CoinPill(amount: app.state?.coins ?? 0, height: 38)
                    }
                    .padding(.horizontal, 14)
                    .padding(.top, 8)

                    if landscape {
                        HStack(spacing: 30) {
                            logo(width: min(geo.size.width * 0.36, 360))
                            buttons(scale: min(1, geo.size.height / 420))
                        }
                        .frame(maxHeight: .infinity)
                    } else {
                        Spacer(minLength: 8)
                        logo(width: min(geo.size.width * 0.8, 400))
                        Spacer(minLength: 8)
                        buttons(scale: min(1.15, geo.size.width / 390))
                            .padding(.bottom, 40)
                    }
                }
            }
        }
        .onAppear {
            withAnimation(.easeInOut(duration: 2).repeatForever(autoreverses: true)) { float = true }
        }
    }

    private func logo(width: CGFloat) -> some View {
        Image("game_logo")
            .resizable()
            .scaledToFit()
            .frame(width: width)
            .offset(y: float ? -6 : 6)
            .shadow(color: .jgMagenta.opacity(0.55), radius: 22)
    }

    private func buttons(scale: CGFloat) -> some View {
        VStack(spacing: 14 * scale) {
            VStack(spacing: 4) {
                ImageButton(name: "btn_play", height: 74 * scale) { app.startLevel(app.nextLevelToPlay) }
                OutlinedText(text: loc.tf("menu_level_fmt", app.nextLevelToPlay), size: 15 * scale)
            }
            HStack(spacing: 12 * scale) {
                ImageButton(name: "btn_levels", height: 58 * scale) { app.go(.levels) }
                PillButton(title: loc.t("menu_endless"), icon: nil, height: 58 * scale) { app.startEndless() }
                    .overlay(alignment: .top) {
                        if let best = app.state?.stats.endlessBest, best > 0 {
                            Text(loc.tf("menu_best_fmt", best.formatted()))
                                .font(.system(size: 11 * scale, weight: .heavy, design: .rounded))
                                .foregroundColor(.white)
                                .padding(.horizontal, 6)
                                .background(Capsule().fill(Color.jgPurpleDeep))
                                .overlay(Capsule().stroke(Color.jgGold, lineWidth: 1))
                                .offset(y: -9)
                        }
                    }
            }
            HStack(spacing: 18 * scale) {
                RoundIconButton(systemName: "trophy.fill", size: 60 * scale,
                                badge: (app.state?.achievementsReady ?? 0) > 0 ? "\(app.state?.achievementsReady ?? 0)" : nil) { app.go(.records) }
                RoundIconButton(systemName: "cart.fill", size: 60 * scale) { app.go(.shop) }
                RoundIconButton(systemName: "chart.bar.doc.horizontal.fill", size: 60 * scale) { app.go(.info) }
                RoundIconButton(systemName: "gearshape.fill", size: 60 * scale) { app.go(.settings) }
            }
            .padding(.top, 4)
        }
    }
}
