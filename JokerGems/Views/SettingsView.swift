import SwiftUI

struct SettingsView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @EnvironmentObject var sound: SoundHapticsManager
    @Environment(\.openURL) private var openURL
    @State private var confirmReset = false

    var body: some View {
        ZStack {
            ScreenBackground(vertical: "bg_game_vertical", horizontal: "bg_game_horizontal")
            VStack(spacing: 10) {
                ScreenHeader(title: loc.t("settings_title"), showCoins: false)
                ScrollView(showsIndicators: false) {
                    VStack(spacing: 12) {
                        Panel(padding: 14) {
                            VStack(spacing: 12) {
                                HStack {
                                    label(loc.t("settings_sound"))
                                    Spacer()
                                    ImageButton(name: sound.soundEnabled ? "btn_sound_on" : "btn_sound_off", height: 50) {
                                        sound.soundEnabled.toggle()
                                    }
                                }
                                Toggle(isOn: $sound.hapticsEnabled) { label(loc.t("settings_haptics")) }
                                    .tint(.jgMagenta)
                            }
                        }
                        Panel(padding: 14) {
                            VStack(alignment: .leading, spacing: 10) {
                                label(loc.t("settings_language"))
                                LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                                    ForEach(AppLanguage.allCases) { lang in
                                        Button {
                                            app.sound.playTap()
                                            loc.language = lang
                                        } label: {
                                            Text(lang.displayName)
                                                .font(.system(size: 15, weight: .heavy, design: .rounded))
                                                .foregroundColor(loc.language == lang ? .jgPurpleDeep : .white)
                                                .frame(maxWidth: .infinity)
                                                .frame(height: 40)
                                                .background(Capsule().fill(loc.language == lang ? AnyShapeStyle(LinearGradient(colors: [.jgGold, .jgGoldDeep], startPoint: .top, endPoint: .bottom)) : AnyShapeStyle(Color.black.opacity(0.35))))
                                                .overlay(Capsule().stroke(Color.jgGold, lineWidth: 1.5))
                                        }
                                        .buttonStyle(PressableStyle())
                                    }
                                }
                            }
                        }
                        Panel(padding: 14) {
                            VStack(spacing: 4) {
                                SectionTitle(text: loc.t("settings_stats"))
                                if let s = app.state?.stats {
                                    TableRow(cells: [loc.t("stats_levels_won"), "\(s.levelsWon)"])
                                    TableRow(cells: [loc.t("stats_total_stars"), "\(s.totalStars)"])
                                    TableRow(cells: [loc.t("stats_gems"), s.gemsCleared.formatted()])
                                    TableRow(cells: [loc.t("stats_specials"), s.specialsMade.formatted()])
                                    TableRow(cells: [loc.t("stats_jokers"), s.jokersMade.formatted()])
                                    TableRow(cells: [loc.t("stats_best_score"), s.bestScore.formatted()])
                                }
                            }
                        }
                        Panel(padding: 14) {
                            VStack(spacing: 10) {
                                linkRow(loc.t("settings_privacy"), icon: "hand.raised.fill", meta: .privacyURL)
                                linkRow(loc.t("settings_support"), icon: "questionmark.bubble.fill", meta: .supportURL)
                                PillButton(title: loc.t("settings_reset"), height: 44, tint: Color(red: 0.75, green: 0.1, blue: 0.2)) {
                                    confirmReset = true
                                }
                            }
                        }
                        Text("\(app.meta(.appName)) v\(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "1.0")")
                            .font(.system(size: 12, weight: .medium, design: .rounded))
                            .foregroundColor(.white.opacity(0.6))
                    }
                    .frame(maxWidth: 560)
                    .padding(.horizontal, 14)
                    .padding(.bottom, 24)
                }
            }
        }
        .alert(loc.t("settings_reset_confirm_title"), isPresented: $confirmReset) {
            Button(loc.t("settings_reset_confirm"), role: .destructive) { app.resetProgress() }
            Button(loc.t("common_cancel"), role: .cancel) {}
        } message: {
            Text(loc.t("settings_reset_confirm_msg"))
        }
    }

    private func label(_ text: String) -> some View {
        Text(text)
            .font(.system(size: 17, weight: .heavy, design: .rounded))
            .foregroundColor(.white)
    }

    private func linkRow(_ title: String, icon: String, meta: RustBridge.MetaKind) -> some View {
        Button {
            app.sound.playTap()
            if let url = URL(string: app.meta(meta)) { openURL(url) }
        } label: {
            HStack {
                Image(systemName: icon).foregroundColor(.jgGold)
                label(title)
                Spacer()
                Image(systemName: "chevron.right").foregroundColor(.jgGold)
            }
            .padding(.vertical, 6)
        }
        .buttonStyle(PressableStyle())
    }
}
