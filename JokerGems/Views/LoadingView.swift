import SwiftUI

struct LoadingView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @State private var pulse = false

    var body: some View {
        GeometryReader { geo in
            let landscape = geo.size.width > geo.size.height
            ZStack {
                ScreenBackground(vertical: "loading_vertical", horizontal: "loading_horizontal")
                VStack(spacing: 18) {
                    Spacer()
                    Image("game_logo")
                        .resizable()
                        .scaledToFit()
                        .frame(width: min(geo.size.width * (landscape ? 0.34 : 0.74), 380))
                        .scaleEffect(pulse ? 1.04 : 0.98)
                        .shadow(color: .jgMagenta.opacity(0.6), radius: 20)
                    Spacer()
                    VStack(spacing: 10) {
                        OutlinedText(text: loc.t("loading_title"), size: 18)
                        ProgressBarView(value: app.loadingProgress, height: 16)
                            .frame(width: min(geo.size.width * 0.7, 360))
                        Text("\(Int(app.loadingProgress * 100))%")
                            .font(.system(size: 14, weight: .bold, design: .rounded))
                            .foregroundColor(.white.opacity(0.85))
                            .monospacedDigit()
                    }
                    .padding(.bottom, landscape ? 24 : 70)
                }
                .frame(maxWidth: .infinity)
            }
        }
        .task { await app.runLoading() }
        .onAppear {
            withAnimation(.easeInOut(duration: 1.1).repeatForever(autoreverses: true)) { pulse = true }
        }
    }
}
