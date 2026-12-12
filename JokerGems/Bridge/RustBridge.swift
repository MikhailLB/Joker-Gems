import Foundation
import JokerCore

/// Thin Swift FFI bridge over the obfuscated Rust core (JokerCore / JesterVM).
/// Holds no game rules, no economy constants and no plaintext links.
final class RustBridge {
    private var handle: OpaquePointer?
    private let profileStorageKey = "jg_sealed_blob_v1"
    private let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()

    enum MetaKind: UInt32 {
        case privacyURL = 1
        case supportURL = 2
        case bundleID = 3
        case sku = 4
        case appleID = 5
        case appName = 6
        case subtitle = 7
    }

    init() {
        if let saved = UserDefaults.standard.string(forKey: profileStorageKey), !saved.isEmpty {
            handle = saved.withCString { jg_engine_create($0) }
        } else {
            handle = jg_engine_create(nil)
        }
    }

    deinit {
        if let handle {
            jg_engine_destroy(handle)
        }
    }

    private func takeString(_ ptr: UnsafeMutablePointer<CChar>?) -> String {
        guard let ptr else { return "" }
        defer { jg_string_free(ptr) }
        return String(cString: ptr)
    }

    private func decode<T: Decodable>(_ type: T.Type, _ json: String) -> T? {
        guard let data = json.data(using: .utf8) else { return nil }
        return try? decoder.decode(type, from: data)
    }

    private func persist() {
        guard let handle else { return }
        let hex = takeString(jg_export_sealed_profile(handle))
        if !hex.isEmpty {
            UserDefaults.standard.set(hex, forKey: profileStorageKey)
        }
    }

    private func act(_ call: (OpaquePointer) -> UnsafeMutablePointer<CChar>?) -> GameStateDTO? {
        guard let handle else { return nil }
        let state = decode(GameStateDTO.self, takeString(call(handle)))
        persist()
        return state
    }

    func fetchState() -> GameStateDTO? {
        guard let handle else { return nil }
        return decode(GameStateDTO.self, takeString(jg_get_state_json(handle)))
    }

    func meta(_ kind: MetaKind) -> String {
        guard let handle else { return "" }
        return takeString(jg_get_sealed_meta(handle, kind.rawValue))
    }

    func probabilityTables() -> ProbabilityTablesDTO? {
        guard let handle else { return nil }
        return decode(ProbabilityTablesDTO.self, takeString(jg_get_probability_tables_json(handle)))
    }

    func hint() -> (Int, Int)? {
        guard let handle, let h = decode(HintDTO.self, takeString(jg_get_hint_json(handle))),
              let a = h.a, let b = h.b else { return nil }
        return (a, b)
    }

    func simulate(level: Int, runs: Int) -> SimulationDTO? {
        guard let handle else { return nil }
        return decode(SimulationDTO.self, takeString(jg_simulate_level(handle, UInt32(level), UInt32(runs))))
    }

    /// Advances the endless timer; cheap call that does not persist the profile.
    func tick(elapsedMs: Int) -> TickDTO? {
        guard let handle else { return nil }
        return decode(TickDTO.self, takeString(jg_endless_tick(handle, UInt64(max(0, elapsedMs)))))
    }

    func syncState() -> GameStateDTO? { act { jg_get_state_json($0) } }
    func startEndless() -> GameStateDTO? {
        let now = UInt64(max(0, Date().timeIntervalSince1970))
        return act { jg_action_start_endless($0, now) }
    }
    func claimAchievement(_ id: Int) -> GameStateDTO? { act { jg_action_claim_achievement($0, UInt32(id)) } }
    func startLevel(_ n: Int) -> GameStateDTO? { act { jg_action_start_level($0, UInt32(max(0, n))) } }
    func quitLevel() -> GameStateDTO? { act { jg_action_quit_level($0) } }
    func swap(_ a: Int, _ b: Int) -> GameStateDTO? { act { jg_action_swap($0, UInt32(a), UInt32(b)) } }
    func hammer(_ cell: Int) -> GameStateDTO? { act { jg_action_hammer($0, UInt32(cell)) } }
    func shuffle() -> GameStateDTO? { act { jg_action_shuffle($0) } }
    func extraMoves() -> GameStateDTO? { act { jg_action_extra_moves($0) } }
    func buyBooster(_ kind: Int) -> GameStateDTO? { act { jg_action_buy_booster($0, UInt32(kind)) } }
    func buyUpgrade(_ track: Int) -> GameStateDTO? { act { jg_action_buy_upgrade($0, UInt32(track)) } }
    func buyTheme(_ id: Int) -> GameStateDTO? { act { jg_action_buy_theme($0, UInt32(id)) } }
    func selectTheme(_ id: Int) -> GameStateDTO? { act { jg_action_select_theme($0, UInt32(id)) } }
    func tutorialSeen() -> GameStateDTO? { act { jg_action_tutorial_seen($0) } }
    func resetProgress() -> GameStateDTO? { act { jg_action_reset_progress($0) } }
}
