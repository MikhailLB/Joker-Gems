import SwiftUI

@MainActor
final class AppState: ObservableObject {
    enum Screen: Equatable {
        case loading, menu, levels, game, shop, info, settings, records
    }

    struct ResultInfo: Equatable {
        let won: Bool
        let endless: Bool
        let stage: Int
        let recordRank: Int
        let level: Int
        let stars: Int
        let score: Int
        let reward: Int
        let xp: Int
        let rankedUp: Bool
        let rankReward: Int
        let newBest: Bool
        let finale: Int
    }

    @Published var screen: Screen = .loading
    @Published private(set) var state: GameStateDTO?
    @Published private(set) var hud: SessionDTO?
    /// Coin balance shown in the game HUD; lags behind `state` until board animations finish.
    @Published private(set) var shownCoins = 0
    @Published var loadingProgress: Double = 0
    @Published var hammerArmed = false {
        didSet { scene.tapMode = hammerArmed }
    }
    @Published var paused = false {
        didSet { refreshInput() }
    }
    @Published var result: ResultInfo? {
        didSet { refreshInput() }
    }
    @Published var showTutorial = false
    /// Set by the overlay itself, so the board is only locked while the tutorial is really on screen.
    var tutorialVisible = false {
        didSet { refreshInput() }
    }
    @Published var toast: String?
    @Published var busy = false
    /// Endless timer shown in the HUD; driven by `timerTask`, authoritative value lives in Rust.
    @Published private(set) var endlessTimeMs = 0
    /// Last "+X.Xs" bonus, bumped with a fresh id so the HUD can animate each gain.
    @Published private(set) var timeGain: (id: Int, ms: Int) = (0, 0)
    @Published private(set) var stageBanner: Int?

    let bridge = RustBridge()
    let scene = BoardScene(size: CGSize(width: 360, height: 360))
    let sound: SoundHapticsManager
    let loc: LocalizationManager
    private(set) lazy var tables: ProbabilityTablesDTO? = bridge.probabilityTables()

    private var hintTask: Task<Void, Never>?
    private var toastTask: Task<Void, Never>?
    private var timerTask: Task<Void, Never>?
    private var loadingStarted = false

    init(sound: SoundHapticsManager, loc: LocalizationManager) {
        self.sound = sound
        self.loc = loc
        state = bridge.fetchState()
        shownCoins = state?.coins ?? 0
        wireScene()
    }

    var themeId: Int { state?.themes.first(where: { $0.selected })?.id ?? 0 }
    var nextLevelToPlay: Int {
        guard let s = state else { return 1 }
        return min(s.maxUnlocked, s.levels.count)
    }

    private func wireScene() {
        scene.comboFormat = loc.t("game_combo")
        scene.onSwap = { [weak self] a, b in self?.swap(a, b) }
        scene.onTapCell = { [weak self] i in self?.hammer(i) }
        scene.onStep = { [weak self] step in self?.stepSounds(step) }
    }

    // MARK: - Loading & navigation

    func runLoading() async {
        guard !loadingStarted else { return }
        loadingStarted = true
        let steps = 24
        for i in 1...steps {
            try? await Task.sleep(nanoseconds: 55_000_000)
            loadingProgress = Double(i) / Double(steps)
        }
        _ = tables
        #if DEBUG
        let args = ProcessInfo.processInfo.arguments
        if args.contains("-jgLandscape"),
           let scene = UIApplication.shared.connectedScenes.first as? UIWindowScene {
            scene.requestGeometryUpdate(.iOS(interfaceOrientations: .landscapeRight))
        }
        if let idx = args.firstIndex(of: "-jgLevel"), idx + 1 < args.count, let n = Int(args[idx + 1]) {
            startLevel(n)
            if args.contains("-jgAutoplay") {
                autoplay()
            }
            return
        }
        if args.contains("-jgTapPlay") {
            withAnimation(.easeInOut(duration: 0.35)) { screen = .menu }
            try? await Task.sleep(nanoseconds: 1_200_000_000)
            startLevel(nextLevelToPlay)
            return
        }
        if args.contains("-jgEndless") {
            startEndless()
            if args.contains("-jgAutoplay") {
                autoplay()
            }
            return
        }
        if let idx = args.firstIndex(of: "-jgScreen"), idx + 1 < args.count {
            let targets: [String: Screen] = ["levels": .levels, "shop": .shop, "info": .info, "settings": .settings, "records": .records]
            go(targets[args[idx + 1]] ?? .menu)
            return
        }
        #endif
        withAnimation(.easeInOut(duration: 0.35)) { screen = .menu }
    }

    #if DEBUG
    private func autoplay() {
        Task { [weak self] in
            try? await Task.sleep(nanoseconds: 1_200_000_000)
            self?.dismissTutorial()
            let started = Date()
            var leaveAfter = ProcessInfo.processInfo.arguments.contains("-jgThenRecords") ? 8.0 : .infinity
            var rotated = !ProcessInfo.processInfo.arguments.contains("-jgRotate")
            while let self, self.screen == .game {
                if !rotated, Date().timeIntervalSince(started) > 3,
                   let ws = UIApplication.shared.connectedScenes.first as? UIWindowScene {
                    rotated = true
                    ws.requestGeometryUpdate(.iOS(interfaceOrientations: .landscapeRight))
                }
                if Date().timeIntervalSince(started) > leaveAfter {
                    self.go(.records)
                    guard ProcessInfo.processInfo.arguments.contains("-jgReenter") else { return }
                    leaveAfter = .infinity
                    try? await Task.sleep(nanoseconds: 1_000_000_000)
                    self.startLevel(1)
                    continue
                }
                try? await Task.sleep(nanoseconds: 450_000_000)
                if let result = self.result {
                    if result.endless { return }
                    try? await Task.sleep(nanoseconds: 2_500_000_000)
                    if result.won { self.nextLevel() } else { self.restart() }
                    continue
                }
                guard !self.busy, self.hud?.isPlaying == true, let (a, b) = self.bridge.hint() else { continue }
                self.swap(a, b)
            }
        }
    }
    #endif

    func go(_ target: Screen) {
        if screen == .game, target != .game {
            hintTask?.cancel()
            timerTask?.cancel()
            stageBanner = nil
            busy = false
            showTutorial = false
            state = bridge.quitLevel()
            hud = nil
            result = nil
            paused = false
            hammerArmed = false
        }
        withAnimation(.easeInOut(duration: 0.25)) { screen = target }
    }

    func showToast(_ text: String) {
        toastTask?.cancel()
        withAnimation { toast = text }
        toastTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 1_800_000_000)
            guard !Task.isCancelled else { return }
            withAnimation { self?.toast = nil }
        }
    }

    private func apply(_ new: GameStateDTO?, deferCoins: Bool = false) -> GameStateDTO? {
        guard let new else { return nil }
        state = new
        if !deferCoins {
            shownCoins = new.coins
        }
        return new
    }

    private func errorText(_ code: String) -> String {
        switch code {
        case "not_enough_coins": return loc.t("err_not_enough_coins")
        case "max_tier": return loc.t("err_max_tier")
        case "locked": return loc.t("err_locked")
        case "no_booster": return loc.t("err_no_booster")
        case "claimed": return loc.t("err_claimed")
        default: return loc.t("err_generic")
        }
    }

    // MARK: - Level flow

    func startLevel(_ n: Int) {
        begin(bridge.startLevel(n))
    }

    func startEndless() {
        begin(bridge.startEndless())
    }

    private func begin(_ new: GameStateDTO?) {
        guard let s = apply(new) else { return }
        guard s.events.ok, let session = s.session else {
            showToast(errorText(s.events.error))
            return
        }
        hud = session
        busy = false
        result = nil
        paused = false
        hammerArmed = false
        stageBanner = nil
        endlessTimeMs = session.endless?.timeLeftMs ?? 0
        scene.load(cells: session.cells, theme: themeId, intro: true)
        if !s.events.lucky.isEmpty {
            scene.highlight(s.events.lucky)
        }
        withAnimation(.easeInOut(duration: 0.25)) { screen = .game }
        if !s.tutorialSeen {
            // Inserted after the screen transition: an overlay added mid-transition may never render.
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: 400_000_000)
                guard let self, self.screen == .game, self.state?.tutorialSeen == false else { return }
                self.showTutorial = true
            }
        }
        scheduleHint()
        if session.isEndless {
            runTimer()
        } else {
            timerTask?.cancel()
        }
    }

    func restart() {
        guard let h = hud else { return }
        if h.isEndless { startEndless() } else { startLevel(h.level) }
    }

    // MARK: - Endless timer

    private var timerRunning: Bool {
        screen == .game && hud?.isEndless == true && hud?.isPlaying == true
            && !paused && !tutorialVisible && !busy && result == nil
    }

    private func runTimer() {
        timerTask?.cancel()
        timerTask = Task { [weak self] in
            var last = Date()
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: 100_000_000)
                guard let self, !Task.isCancelled else { return }
                let now = Date()
                defer { last = now }
                guard self.timerRunning else { continue }
                let elapsed = Int(now.timeIntervalSince(last) * 1000)
                guard let tick = self.bridge.tick(elapsedMs: elapsed) else { continue }
                self.endlessTimeMs = tick.timeLeftMs
                if tick.ended {
                    self.endlessTimeUp()
                    return
                }
            }
        }
    }

    private func endlessTimeUp() {
        hintTask?.cancel()
        scene.clearHint()
        hammerArmed = false
        guard let s = apply(bridge.syncState()), let session = s.session else { return }
        hud = session
        settle(s)
    }

    func nextLevel() {
        guard let level = hud?.level, let s = state else { return }
        if level < s.levels.count {
            startLevel(level + 1)
        } else {
            go(.levels)
        }
    }

    func dismissTutorial() {
        _ = apply(bridge.tutorialSeen())
        showTutorial = false
    }

    private func refreshInput() {
        scene.inputEnabled = !paused && result == nil && !tutorialVisible && !busy
    }

    private func swap(_ a: Int, _ b: Int) {
        guard !busy, hud?.isPlaying == true else { return }
        guard let s = apply(bridge.swap(a, b), deferCoins: true) else { return }
        guard s.events.ok, let session = s.session else {
            if s.events.error == "invalid_swap" {
                sound.playInvalid()
                scene.playInvalid(a, b)
            }
            return
        }
        sound.playSwap()
        animate(s, final: session)
    }

    private func hammer(_ i: Int) {
        guard hammerArmed, !busy else { return }
        guard let s = apply(bridge.hammer(i), deferCoins: true) else { return }
        hammerArmed = false
        guard s.events.ok, let session = s.session else {
            showToast(errorText(s.events.error))
            return
        }
        sound.playBlast()
        animate(s, final: session)
    }

    private func animate(_ s: GameStateDTO, final session: SessionDTO) {
        busy = true
        refreshInput()
        hintTask?.cancel()
        scene.play(events: s.events, final: session.cells) { [weak self] in
            guard let self else { return }
            self.busy = false
            withAnimation(.spring(response: 0.3, dampingFraction: 0.75)) {
                self.hud = session
                self.shownCoins = s.coins
            }
            self.applyEndless(s.events, session: session)
            self.refreshInput()
            self.settle(s)
        }
    }

    private func applyEndless(_ e: EventsDTO, session: SessionDTO) {
        guard let endless = session.endless else { return }
        endlessTimeMs = endless.timeLeftMs
        if e.timeGainMs > 0 {
            timeGain = (timeGain.id + 1, e.timeGainMs)
        }
        if e.stageUp {
            sound.playWin()
            withAnimation(.spring(response: 0.4, dampingFraction: 0.7)) { stageBanner = endless.stage }
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: 1_600_000_000)
                withAnimation(.easeOut(duration: 0.3)) { self?.stageBanner = nil }
            }
        }
    }

    private func settle(_ s: GameStateDTO) {
        let e = s.events
        guard let session = s.session else { return }
        if e.wonNow || e.lostNow {
            let info = ResultInfo(won: e.wonNow, endless: e.endlessOver, stage: session.endless?.stage ?? 0, recordRank: e.recordRank,
                                  level: session.level, stars: e.stars, score: session.score, reward: e.reward,
                                  xp: e.xpGain, rankedUp: e.rankedUp, rankReward: e.rankReward, newBest: e.newBest, finale: e.finaleBonus)
            Task { [weak self] in
                try? await Task.sleep(nanoseconds: 350_000_000)
                guard let self else { return }
                guard self.screen == .game else { return }
                if info.won { self.sound.playWin() } else { self.sound.playLoss() }
                withAnimation(.spring(response: 0.45, dampingFraction: 0.75)) {
                    self.paused = false
                    self.result = info
                }
            }
        } else {
            if e.shuffled { showToast(loc.t("game_no_moves_shuffle")) }
            scheduleHint()
        }
    }

    private func stepSounds(_ step: StepDTO) {
        let specials = Set(step.blasts.compactMap { $0.count == 2 ? $0[1] : nil })
        if specials.contains(SpecialKind.joker) {
            sound.playJoker()
        } else if specials.contains(SpecialKind.bomb) {
            sound.playBlast()
        } else if !specials.isEmpty || !step.created.isEmpty {
            sound.playSpecial()
        } else {
            sound.playMatch(combo: max(1, step.combo))
        }
    }

    private func scheduleHint() {
        hintTask?.cancel()
        hintTask = Task { [weak self] in
            try? await Task.sleep(nanoseconds: 6_000_000_000)
            guard !Task.isCancelled, let self, self.screen == .game, !self.busy, !self.paused, self.result == nil,
                  self.hud?.isPlaying == true, let (a, b) = self.bridge.hint() else { return }
            self.scene.showHint(a, b)
        }
    }

    // MARK: - Boosters

    func inventory(_ kind: Int) -> Int { state?.inventory[safe: kind] ?? 0 }
    func boosterPrice(_ kind: Int) -> Int { state?.boosterPrices[safe: kind] ?? 0 }

    /// Uses a booster from inventory, buying one with coins first when the slot is empty.
    private func ensureBooster(_ kind: Int) -> Bool {
        if inventory(kind) > 0 { return true }
        guard let s = apply(bridge.buyBooster(kind)) else { return false }
        if !s.events.ok {
            showToast(errorText(s.events.error))
            return false
        }
        sound.playCoins()
        return true
    }

    func tapHammer() {
        guard !busy, hud?.isPlaying == true else { return }
        if hammerArmed {
            hammerArmed = false
            return
        }
        guard ensureBooster(0) else { return }
        hammerArmed = true
        showToast(loc.t("game_hammer_hint"))
    }

    func tapShuffle() {
        guard !busy, hud?.isPlaying == true, ensureBooster(1) else { return }
        guard let s = apply(bridge.shuffle()), s.events.ok, let session = s.session else { return }
        sound.playSpecial()
        animate(s, final: session)
    }

    func tapExtraMoves() {
        guard !busy, let h = hud, !h.isWon, !(h.isEndless && !h.isPlaying), ensureBooster(2) else { return }
        guard let s = apply(bridge.extraMoves()), s.events.ok, let session = s.session else { return }
        sound.playCoins()
        withAnimation(.spring(response: 0.4, dampingFraction: 0.7)) {
            hud = session
            result = nil
        }
        applyEndless(s.events, session: session)
        scene.sync(session.cells)
        scheduleHint()
    }

    // MARK: - Achievements

    func claimAchievement(_ id: Int) {
        guard let s = apply(bridge.claimAchievement(id)) else { return }
        if s.events.ok {
            sound.playCoins()
            showToast(String(format: loc.t("ach_claimed"), s.events.reward))
        } else {
            showToast(errorText(s.events.error))
        }
    }

    /// Pauses an active game when the app leaves the foreground so the endless clock cannot run out unseen.
    func appBecameInactive() {
        if screen == .game, hud?.isPlaying == true, result == nil {
            paused = true
        }
    }

    func appBecameActive() {
        scene.resume()
    }

    // MARK: - Shop & settings

    func buyUpgrade(_ track: Int) {
        guard let s = apply(bridge.buyUpgrade(track)) else { return }
        if s.events.ok { sound.playCoins() } else { showToast(errorText(s.events.error)) }
    }

    func buyBooster(_ kind: Int) {
        guard let s = apply(bridge.buyBooster(kind)) else { return }
        if s.events.ok { sound.playCoins() } else { showToast(errorText(s.events.error)) }
    }

    func themeAction(_ theme: ThemeDTO) {
        let s = theme.owned ? apply(bridge.selectTheme(theme.id)) : apply(bridge.buyTheme(theme.id))
        guard let s else { return }
        if s.events.ok {
            sound.playCoins()
            scene.setTheme(themeId)
        } else {
            showToast(errorText(s.events.error))
        }
    }

    func resetProgress() {
        _ = apply(bridge.resetProgress())
        scene.setTheme(themeId)
        showToast(loc.t("settings_reset_done"))
    }

    func languageChanged() {
        scene.comboFormat = loc.t("game_combo")
    }

    func simulate(level: Int, runs: Int) -> SimulationDTO? {
        bridge.simulate(level: level, runs: runs)
    }

    func meta(_ kind: RustBridge.MetaKind) -> String { bridge.meta(kind) }
}

enum DebugArgs {
    static var tab: Int {
        #if DEBUG
        let args = ProcessInfo.processInfo.arguments
        if let idx = args.firstIndex(of: "-jgTab"), idx + 1 < args.count, let n = Int(args[idx + 1]) {
            return n
        }
        #endif
        return 0
    }
}

extension Array {
    subscript(safe index: Int) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}
