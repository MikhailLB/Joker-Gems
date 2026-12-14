import SwiftUI

@main
struct JokerGemsApp: App {
    @StateObject private var sound: SoundHapticsManager
    @StateObject private var loc: LocalizationManager
    @StateObject private var app: AppState

    init() {
        let sound = SoundHapticsManager()
        let loc = LocalizationManager()
        _sound = StateObject(wrappedValue: sound)
        _loc = StateObject(wrappedValue: loc)
        _app = StateObject(wrappedValue: AppState(sound: sound, loc: loc))
    }

    var body: some Scene {
        WindowGroup {
            RootView()
                .environmentObject(app)
                .environmentObject(loc)
                .environmentObject(sound)
                .preferredColorScheme(.dark)
                .statusBarHidden(true)
        }
    }
}

struct RootView: View {
    @EnvironmentObject var app: AppState
    @EnvironmentObject var loc: LocalizationManager
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        ZStack {
            switch app.screen {
            case .loading: LoadingView().transition(.opacity)
            case .menu: MainMenuView().transition(.opacity)
            case .levels: LevelSelectView().transition(.opacity)
            case .game: GameView().transition(.opacity)
            case .shop: ShopView().transition(.opacity)
            case .info: InfoView().transition(.opacity)
            case .settings: SettingsView().transition(.opacity)
            case .records: RecordsView().transition(.opacity)
            }
            if let toast = app.toast {
                VStack {
                    Spacer()
                    ToastView(text: toast).padding(.bottom, 40)
                }
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .allowsHitTesting(false)
                .zIndex(50)
            }
        }
        .onChange(of: loc.language) { _ in app.languageChanged() }
        .onChange(of: scenePhase) { phase in
            if phase == .active { app.appBecameActive() } else { app.appBecameInactive() }
        }
    }
}
