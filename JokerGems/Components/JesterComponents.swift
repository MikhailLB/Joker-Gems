import SwiftUI

extension Color {
    static let jgGold = Color(red: 1.0, green: 0.84, blue: 0.36)
    static let jgGoldDeep = Color(red: 0.86, green: 0.58, blue: 0.12)
    static let jgPurple = Color(red: 0.24, green: 0.07, blue: 0.40)
    static let jgPurpleDeep = Color(red: 0.11, green: 0.03, blue: 0.20)
    static let jgMagenta = Color(red: 0.86, green: 0.18, blue: 0.62)
    static let jgCyan = Color(red: 0.55, green: 0.92, blue: 1.0)
}

struct PressableStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed ? 0.93 : 1)
            .brightness(configuration.isPressed ? -0.06 : 0)
            .animation(.spring(response: 0.22, dampingFraction: 0.6), value: configuration.isPressed)
    }
}

/// Artwork button (provided PLAY / LEVELS / MENU ... images).
struct ImageButton: View {
    @EnvironmentObject var app: AppState
    let name: String
    let height: CGFloat
    var disabled = false
    let action: () -> Void

    var body: some View {
        Button {
            app.sound.playTap()
            action()
        } label: {
            Image(name)
                .resizable()
                .scaledToFit()
                .frame(height: height)
                .shadow(color: .black.opacity(0.45), radius: 6, y: 4)
        }
        .buttonStyle(PressableStyle())
        .disabled(disabled)
        .opacity(disabled ? 0.45 : 1)
    }
}

/// Round purple + gold button for actions without provided artwork.
struct RoundIconButton: View {
    @EnvironmentObject var app: AppState
    let systemName: String
    var size: CGFloat = 56
    var badge: String? = nil
    let action: () -> Void

    var body: some View {
        Button {
            app.sound.playTap()
            action()
        } label: {
            ZStack {
                Circle()
                    .fill(RadialGradient(colors: [Color(red: 0.62, green: 0.25, blue: 0.9), .jgPurple], center: .init(x: 0.4, y: 0.3), startRadius: 2, endRadius: size * 0.7))
                Circle()
                    .strokeBorder(LinearGradient(colors: [.jgGold, .jgGoldDeep, .jgGold], startPoint: .top, endPoint: .bottom), lineWidth: size * 0.08)
                Image(systemName: systemName)
                    .font(.system(size: size * 0.4, weight: .black))
                    .foregroundStyle(LinearGradient(colors: [.white, .jgGold], startPoint: .top, endPoint: .bottom))
                    .shadow(color: .black.opacity(0.5), radius: 1, y: 1)
            }
            .frame(width: size, height: size)
            .overlay(alignment: .topTrailing) {
                if let badge {
                    Text(badge)
                        .font(.system(size: size * 0.24, weight: .black, design: .rounded))
                        .foregroundColor(.white)
                        .padding(.horizontal, 5)
                        .padding(.vertical, 1)
                        .background(Capsule().fill(Color.jgMagenta))
                        .overlay(Capsule().stroke(Color.jgGold, lineWidth: 1.5))
                        .offset(x: 4, y: -4)
                }
            }
            .shadow(color: .black.opacity(0.45), radius: 5, y: 3)
        }
        .buttonStyle(PressableStyle())
    }
}

/// Gold-rim pill used for primary localized actions.
struct PillButton: View {
    @EnvironmentObject var app: AppState
    let title: String
    var icon: String? = nil
    var height: CGFloat = 50
    var tint: Color = .jgMagenta
    var disabled = false
    let action: () -> Void

    var body: some View {
        Button {
            app.sound.playTap()
            action()
        } label: {
            HStack(spacing: 8) {
                if let icon {
                    Image(icon).resizable().scaledToFit().frame(height: height * 0.5)
                }
                OutlinedText(text: title, size: height * 0.36)
                    .lineLimit(1)
                    .minimumScaleFactor(0.6)
            }
            .padding(.horizontal, height * 0.45)
            .frame(height: height)
            .background(
                Capsule().fill(LinearGradient(colors: [tint.opacity(0.95), tint.opacity(0.65), Color.jgPurpleDeep], startPoint: .top, endPoint: .bottom))
            )
            .overlay(Capsule().strokeBorder(LinearGradient(colors: [.jgGold, .jgGoldDeep, .jgGold], startPoint: .top, endPoint: .bottom), lineWidth: 3))
            .shadow(color: .black.opacity(0.4), radius: 5, y: 3)
        }
        .buttonStyle(PressableStyle())
        .disabled(disabled)
        .opacity(disabled ? 0.5 : 1)
    }
}

struct OutlinedText: View {
    let text: String
    var size: CGFloat = 20
    var color: Color = .white

    var body: some View {
        Text(text)
            .font(.system(size: size, weight: .black, design: .rounded))
            .foregroundStyle(LinearGradient(colors: [color, color == .white ? Color.jgGold : color], startPoint: .top, endPoint: .bottom))
            .shadow(color: Color(red: 0.25, green: 0.02, blue: 0.3), radius: 0, x: 1.5, y: 1.5)
            .shadow(color: Color(red: 0.25, green: 0.02, blue: 0.3), radius: 0, x: -1, y: -1)
            .shadow(color: .black.opacity(0.4), radius: 3, y: 2)
    }
}

struct CoinPill: View {
    let amount: Int
    var height: CGFloat = 40

    var body: some View {
        ZStack {
            Image("pill_frame").resizable().frame(width: height * 3.6, height: height)
            HStack(spacing: 6) {
                Image("coin").resizable().scaledToFit().frame(height: height * 0.78)
                Text(amount.formatted())
                    .font(.system(size: height * 0.4, weight: .heavy, design: .rounded))
                    .foregroundColor(.white)
                    .lineLimit(1)
                    .minimumScaleFactor(0.5)
                    .shadow(color: .black.opacity(0.6), radius: 1, y: 1)
                Spacer(minLength: 0)
            }
            .padding(.leading, height * 0.12)
            .padding(.trailing, height * 0.3)
            .frame(width: height * 3.6)
        }
        .monospacedDigit()
    }
}

struct Panel<Content: View>: View {
    var padding: CGFloat = 16
    @ViewBuilder let content: Content

    var body: some View {
        content
            .padding(padding)
            .background(
                RoundedRectangle(cornerRadius: 22, style: .continuous)
                    .fill(LinearGradient(colors: [Color(red: 0.32, green: 0.1, blue: 0.52).opacity(0.94), Color.jgPurpleDeep.opacity(0.96)], startPoint: .top, endPoint: .bottom))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 22, style: .continuous)
                    .strokeBorder(LinearGradient(colors: [.jgGold, .jgGoldDeep, .jgGold.opacity(0.8)], startPoint: .top, endPoint: .bottom), lineWidth: 2.5)
            )
            .shadow(color: .black.opacity(0.5), radius: 10, y: 6)
    }
}

struct StarsRow: View {
    let count: Int
    var size: CGFloat = 22
    var spacing: CGFloat = 2

    var body: some View {
        HStack(spacing: spacing) {
            ForEach(0..<3, id: \.self) { i in
                Image("icon_star")
                    .resizable()
                    .scaledToFit()
                    .frame(width: size, height: size)
                    .saturation(i < count ? 1 : 0)
                    .brightness(i < count ? 0 : -0.35)
                    .opacity(i < count ? 1 : 0.55)
            }
        }
    }
}

struct GoalIcon: View {
    let kind: Int
    var size: CGFloat = 30

    var body: some View {
        if kind == GemKind.iceGoal {
            RoundedRectangle(cornerRadius: size * 0.2)
                .fill(Color.jgCyan.opacity(0.55))
                .overlay(RoundedRectangle(cornerRadius: size * 0.2).stroke(Color.white, lineWidth: 2))
                .overlay(Image(systemName: "snowflake").font(.system(size: size * 0.55, weight: .bold)).foregroundColor(.white))
                .frame(width: size * 0.86, height: size * 0.86)
                .frame(width: size, height: size)
        } else if kind == GemKind.specialsGoal {
            Image("gem_4").resizable().scaledToFit()
                .overlay(Rectangle().fill(.white.opacity(0.9)).frame(height: size * 0.12))
                .overlay(Image(systemName: "sparkles").font(.system(size: size * 0.4, weight: .black)).foregroundColor(.jgGold).offset(x: size * 0.3, y: -size * 0.3))
                .frame(width: size, height: size)
        } else {
            Image(GemKind.assetName(kind)).resizable().scaledToFit().frame(width: size, height: size)
        }
    }
}

struct GoalChip: View {
    let goal: GoalDTO
    var size: CGFloat = 34

    var body: some View {
        VStack(spacing: 2) {
            GoalIcon(kind: goal.kind, size: size)
                .overlay(alignment: .bottomTrailing) {
                    if goal.done {
                        Image(systemName: "checkmark.circle.fill")
                            .font(.system(size: size * 0.42, weight: .bold))
                            .foregroundStyle(.white, Color.green)
                            .offset(x: 4, y: 4)
                    }
                }
            Text(goal.done ? "✓" : "\(max(0, goal.target - goal.progress))")
                .font(.system(size: size * 0.42, weight: .heavy, design: .rounded))
                .foregroundColor(.white)
                .monospacedDigit()
                .shadow(color: .black, radius: 1)
        }
        .animation(.spring(response: 0.3, dampingFraction: 0.6), value: goal.progress)
    }
}

struct ScreenBackground: View {
    let vertical: String
    let horizontal: String
    var dim: Double = 0

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            Color.jgPurpleDeep
                .overlay(
                    Image(landscape ? horizontal : vertical)
                        .resizable()
                        .scaledToFill()
                        .frame(width: geo.size.width, height: geo.size.height)
                        .clipped()
                )
                .overlay(Color.black.opacity(dim))
        }
        .ignoresSafeArea()
    }
}

struct ScreenHeader: View {
    @EnvironmentObject var app: AppState
    let title: String
    var showCoins = true

    var body: some View {
        HStack(spacing: 10) {
            ImageButton(name: "btn_back", height: 40) { app.go(.menu) }
            Spacer(minLength: 4)
            OutlinedText(text: title, size: 26)
                .lineLimit(1)
                .minimumScaleFactor(0.6)
            Spacer(minLength: 4)
            if showCoins {
                CoinPill(amount: app.state?.coins ?? 0, height: 36)
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 6)
    }
}

struct ProgressBarView: View {
    let value: Double
    var height: CGFloat = 12
    var colors: [Color] = [.jgGold, .jgMagenta]

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .leading) {
                Capsule().fill(Color.black.opacity(0.45))
                Capsule()
                    .fill(LinearGradient(colors: colors, startPoint: .leading, endPoint: .trailing))
                    .frame(width: max(height, geo.size.width * min(1, max(0, value))))
            }
            .overlay(Capsule().stroke(Color.jgGold.opacity(0.85), lineWidth: 1.5))
        }
        .frame(height: height)
    }
}

struct ToastView: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.system(size: 15, weight: .bold, design: .rounded))
            .foregroundColor(.white)
            .padding(.horizontal, 18)
            .padding(.vertical, 10)
            .background(Capsule().fill(Color.jgPurpleDeep.opacity(0.95)))
            .overlay(Capsule().stroke(Color.jgGold, lineWidth: 2))
            .shadow(radius: 8)
    }
}
