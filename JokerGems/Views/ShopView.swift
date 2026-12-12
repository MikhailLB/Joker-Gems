import SwiftUI

struct TabStrip: View {
    @EnvironmentObject var app: AppState
    let titles: [String]
    @Binding var selection: Int

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                ForEach(Array(titles.enumerated()), id: \.offset) { i, title in
                    Button {
                        app.sound.playTap()
                        withAnimation(.easeInOut(duration: 0.2)) { selection = i }
                    } label: {
                        Text(title)
                            .font(.system(size: 14, weight: .heavy, design: .rounded))
                            .foregroundColor(selection == i ? .jgPurpleDeep : .white)
                            .padding(.horizontal, 14)
                            .padding(.vertical, 8)
                            .background(Capsule().fill(selection == i ? AnyShapeStyle(LinearGradient(colors: [.jgGold, .jgGoldDeep], startPoint: .top, endPoint: .bottom)) : AnyShapeStyle(Color.jgPurpleDeep.opacity(0.85))))
                            .overlay(Capsule().stroke(Color.jgGold, lineWidth: 1.5))
                    }
                    .buttonStyle(PressableStyle())
                }
            }
            .padding(.horizontal, 14)
        }
    }
}

struct PriceButton: View {
    @EnvironmentObject var app: AppState
    let price: Int
    var disabled = false
    let action: () -> Void

    var body: some View {
        Button {
            app.sound.playTap()
            action()
        } label: {
            HStack(spacing: 4) {
                Image("coin").resizable().frame(width: 20, height: 20)
                Text(price.formatted())
                    .font(.system(size: 15, weight: .black, design: .rounded))
                    .foregroundColor(.white)
                    .monospacedDigit()
            }
            .padding(.horizontal, 12)
            .frame(height: 36)
            .background(Capsule().fill(LinearGradient(colors: [.jgMagenta, Color.jgPurple], startPoint: .top, endPoint: .bottom)))
            .overlay(Capsule().stroke(Color.jgGold, lineWidth: 2))
        }
        .buttonStyle(PressableStyle())
        .disabled(disabled)
        .opacity(disabled ? 0.45 : 1)
    }
}

struct ShopView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var tab = DebugArgs.tab

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            ZStack {
                ScreenBackground(vertical: "bg_game_vertical", horizontal: "bg_game_horizontal")
                VStack(spacing: 10) {
                    ScreenHeader(title: loc.t("shop_title"))
                    TabStrip(titles: [loc.t("shop_tab_boosters"), loc.t("shop_tab_upgrades"), loc.t("shop_tab_themes")], selection: $tab)
                    Text(loc.t("shop_coins_note"))
                        .font(.system(size: 12, weight: .semibold, design: .rounded))
                        .foregroundColor(.white.opacity(0.75))
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 20)
                    ScrollView(showsIndicators: false) {
                        VStack(spacing: 12) {
                            switch tab {
                            case 0: boosters
                            case 1: upgrades
                            default: themes(columns: landscape ? 3 : 2)
                            }
                        }
                        .frame(maxWidth: 620)
                        .padding(.horizontal, 14)
                        .padding(.bottom, 24)
                    }
                }
            }
        }
    }

    private var boosters: some View {
        let items: [(String, String, String)] = [
            ("booster_hammer", "booster_hammer_name", "booster_hammer_desc"),
            ("booster_shuffle", "booster_shuffle_name", "booster_shuffle_desc"),
            ("booster_moves", "booster_moves_name", "booster_moves_desc"),
        ]
        return ForEach(Array(items.enumerated()), id: \.offset) { i, item in
            Panel(padding: 12) {
                HStack(spacing: 12) {
                    Image(item.0).resizable().scaledToFit().frame(width: 62, height: 62)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(loc.t(item.1)).font(.system(size: 17, weight: .black, design: .rounded)).foregroundColor(.jgGold)
                        Text(i == 2 ? loc.tf(item.2, app.state?.movesBoosterAmount ?? 5) : loc.t(item.2))
                            .font(.system(size: 13, weight: .medium, design: .rounded))
                            .foregroundColor(.white.opacity(0.88))
                            .fixedSize(horizontal: false, vertical: true)
                        Text(loc.tf("shop_owned_fmt", app.inventory(i)))
                            .font(.system(size: 12, weight: .bold, design: .rounded))
                            .foregroundColor(.jgCyan)
                    }
                    Spacer(minLength: 4)
                    PriceButton(price: app.boosterPrice(i), disabled: (app.state?.coins ?? 0) < app.boosterPrice(i)) { app.buyBooster(i) }
                }
            }
        }
    }

    private var upgrades: some View {
        let meta: [(String, String, String)] = [
            ("upgrade_magnet", "upgrade_magnet_name", "upgrade_magnet_fmt"),
            ("gem_6", "upgrade_time_name", "upgrade_time_fmt"),
            ("upgrade_crown", "upgrade_royal_name", "upgrade_royal_fmt"),
        ]
        return ForEach(app.state?.upgrades ?? []) { u in
            let m = meta[u.id]
            Panel(padding: 12) {
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 12) {
                        Image(m.0).resizable().scaledToFit().frame(width: 58, height: 58)
                        VStack(alignment: .leading, spacing: 3) {
                            Text(loc.t(m.1)).font(.system(size: 17, weight: .black, design: .rounded)).foregroundColor(.jgGold)
                            Text(loc.tf(m.2, u.value))
                                .font(.system(size: 13, weight: .semibold, design: .rounded))
                                .foregroundColor(.white)
                            if u.tier < u.max {
                                Text(loc.tf("upgrade_next_fmt", loc.tf(m.2, u.nextValue)))
                                    .font(.system(size: 12, weight: .medium, design: .rounded))
                                    .foregroundColor(.jgCyan)
                            }
                        }
                        Spacer(minLength: 4)
                        if u.tier < u.max {
                            PriceButton(price: u.price, disabled: (app.state?.coins ?? 0) < u.price) { app.buyUpgrade(u.id) }
                        } else {
                            Text(loc.t("shop_maxed"))
                                .font(.system(size: 14, weight: .black, design: .rounded))
                                .foregroundColor(.jgGold)
                        }
                    }
                    HStack(spacing: 3) {
                        ForEach(0..<u.max, id: \.self) { i in
                            RoundedRectangle(cornerRadius: 2)
                                .fill(i < u.tier ? AnyShapeStyle(LinearGradient(colors: [.jgGold, .jgGoldDeep], startPoint: .top, endPoint: .bottom)) : AnyShapeStyle(Color.black.opacity(0.4)))
                                .frame(height: 9)
                        }
                    }
                    Text(loc.tf("shop_tier_fmt", u.tier, u.max))
                        .font(.system(size: 11, weight: .bold, design: .rounded))
                        .foregroundColor(.white.opacity(0.7))
                }
            }
        }
    }

    private func themes(columns: Int) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 12), count: columns), spacing: 12) {
            ForEach(app.state?.themes ?? []) { theme in
                Panel(padding: 10) {
                    VStack(spacing: 8) {
                        ThemeSwatch(theme: theme.id)
                            .frame(height: 96)
                        Text(loc.t("theme_\(theme.id)"))
                            .font(.system(size: 14, weight: .black, design: .rounded))
                            .foregroundColor(.white)
                            .lineLimit(1)
                            .minimumScaleFactor(0.7)
                        if theme.selected {
                            Text(loc.t("shop_selected"))
                                .font(.system(size: 14, weight: .black, design: .rounded))
                                .foregroundColor(.jgGold)
                                .frame(height: 36)
                        } else if theme.owned {
                            PillButton(title: loc.t("shop_select"), height: 36, tint: .jgPurple) { app.themeAction(theme) }
                        } else {
                            PriceButton(price: theme.price, disabled: (app.state?.coins ?? 0) < theme.price) { app.themeAction(theme) }
                        }
                    }
                }
            }
        }
    }
}

struct ThemeSwatch: View {
    let theme: Int

    var body: some View {
        let t = BoardTheme.of(theme)
        GeometryReader { geo in
            let side = min(geo.size.width, geo.size.height)
            let cell = side / 4
            ZStack {
                RoundedRectangle(cornerRadius: 10).fill(Color(t.panel))
                VStack(spacing: 1) {
                    ForEach(0..<4, id: \.self) { r in
                        HStack(spacing: 1) {
                            ForEach(0..<4, id: \.self) { c in
                                RoundedRectangle(cornerRadius: 3)
                                    .fill(Color((r + c) % 2 == 0 ? t.tileA : t.tileB))
                                    .overlay(
                                        Image("gem_\((r * 3 + c * 5 + theme) % 8)")
                                            .resizable()
                                            .scaledToFit()
                                            .padding(3)
                                    )
                                    .frame(width: cell - 2, height: cell - 2)
                            }
                        }
                    }
                }
                RoundedRectangle(cornerRadius: 10).stroke(Color(t.rim), lineWidth: 2.5)
            }
            .frame(width: side, height: side)
            .frame(maxWidth: .infinity)
        }
    }
}
