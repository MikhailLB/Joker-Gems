import Foundation

struct GameStateDTO: Decodable {
    let coins: Int
    let xp: Int
    let rank: Int
    let rankCount: Int
    let rankXpCurr: Int
    let rankXpNext: Int
    let tutorialSeen: Bool
    let maxUnlocked: Int
    let levels: [LevelDTO]
    let inventory: [Int]
    let boosterPrices: [Int]
    let movesBoosterAmount: Int
    let timeBoosterSec: Int
    let upgrades: [UpgradeDTO]
    let themes: [ThemeDTO]
    let achievements: [AchievementDTO]
    let achievementsReady: Int
    let records: [[Int]]
    let stats: StatsDTO
    let session: SessionDTO?
    let events: EventsDTO

    var recordList: [RecordDTO] {
        records.enumerated().compactMap { i, r in
            r.count == 3 ? RecordDTO(place: i + 1, score: r[0], stage: r[1], playedAt: r[2]) : nil
        }
    }
}

struct AchievementDTO: Decodable, Identifiable {
    let id: Int
    let metric: Int
    let threshold: Int
    let progress: Int
    let reward: Int
    let claimed: Bool
    var ready: Bool { !claimed && progress >= threshold }
}

struct RecordDTO: Identifiable {
    let place: Int
    let score: Int
    let stage: Int
    let playedAt: Int
    var id: Int { place }
    var date: Date { Date(timeIntervalSince1970: TimeInterval(playedAt)) }
}

struct LevelDTO: Decodable, Identifiable {
    let n: Int
    let stars: Int
    let best: Int
    let unlocked: Bool
    let moves: Int
    let colors: Int
    let ice: Bool
    let reward: Int
    let goals: [[Int]]
    var id: Int { n }
}

struct UpgradeDTO: Decodable, Identifiable {
    let id: Int
    let tier: Int
    let max: Int
    let price: Int
    let value: Int
    let nextValue: Int
}

struct ThemeDTO: Decodable, Identifiable {
    let id: Int
    let price: Int
    let owned: Bool
    let selected: Bool
}

struct StatsDTO: Decodable {
    let levelsWon: Int
    let levelsLost: Int
    let gemsCleared: Int
    let specialsMade: Int
    let jokersMade: Int
    let bestScore: Int
    let movesMade: Int
    let totalStars: Int
    let iceBroken: Int
    let bestCombo: Int
    let endlessGames: Int
    let endlessBest: Int
    let endlessBestStage: Int
    let boostersUsed: Int
}

struct EndlessDTO: Decodable, Equatable {
    let timeLeftMs: Int
    let timeMaxMs: Int
    let stage: Int
    let stageFrom: Int
    let stageTo: Int
    let gainPct: Int
    let best: Int
}

struct TickDTO: Decodable {
    let timeLeftMs: Int
    let ended: Bool
}

struct GoalDTO: Equatable {
    let kind: Int
    let target: Int
    let progress: Int
    var done: Bool { progress >= target }
}

struct SessionDTO: Decodable {
    let mode: String
    let level: Int
    let status: String
    let movesLeft: Int
    let movesTotal: Int
    let score: Int
    let stars: Int
    let maxCombo: Int
    let thresholds: [Int]
    var endless: EndlessDTO?
    let goals: [[Int]]
    let colors: [Int]
    let board: [[Int]]

    var goalList: [GoalDTO] {
        goals.compactMap { g in g.count == 3 ? GoalDTO(kind: g[0], target: g[1], progress: g[2]) : nil }
    }
    var cells: [BoardCell] {
        board.map { BoardCell(kind: $0[0], special: $0[1], ice: $0[2]) }
    }
    var isPlaying: Bool { status == "playing" }
    var isWon: Bool { status == "won" }
    var isLost: Bool { status == "lost" }
    var isEndless: Bool { mode == "endless" }
}

struct BoardCell: Equatable {
    var kind: Int
    var special: Int
    var ice: Int
}

struct StepDTO: Decodable {
    let blasts: [[Int]]
    let cleared: [Int]
    let created: [[Int]]
    let falls: [[Int]]
    let spawns: [[Int]]
    let ice: [[Int]]
    let gain: Int
    let combo: Int
}

struct EventsDTO: Decodable {
    let action: String
    let ok: Bool
    let error: String
    let shuffled: Bool
    let wonNow: Bool
    let lostNow: Bool
    let stars: Int
    let newBest: Bool
    let reward: Int
    let xpGain: Int
    let rankedUp: Bool
    let rankReward: Int
    let finaleBonus: Int
    let timeGainMs: Int
    let stageUp: Bool
    let endlessOver: Bool
    let recordRank: Int
    let swap: [Int]?
    let lucky: [Int]
    let steps: [StepDTO]
}

struct SpawnRowDTO: Decodable, Identifiable {
    let colors: Int
    let pctEach: Double
    var id: Int { colors }
}

struct ScoreTableDTO: Decodable {
    let gem: Int
    let line: Int
    let bomb: Int
    let joker: Int
    let comboSwap: Int
    let ice: Int
    let finalePerMove: Int
}

struct LevelInfoDTO: Decodable, Identifiable {
    let n: Int
    let moves: Int
    let colors: Int
    let goals: [[Int]]
    let iceCells: Int
    let iceLayers: Int
    let stars: [Int]
    let reward: Int
    var id: Int { n }
}

struct ProbabilityTablesDTO: Decodable {
    let spawn: [SpawnRowDTO]
    let specialSpawnPct: Double
    let luckyPct: [Double]
    let score: ScoreTableDTO
    let endless: EndlessTableDTO
    let levels: [LevelInfoDTO]
    let ranks: [[Int]]
}

struct EndlessTableDTO: Decodable {
    let startMs: Int
    let maxMs: Int
    let perMatchMs: Int
    let perExtraGemMs: Int
    let specialMs: Int
    let jokerMs: Int
    let cascadeMs: Int
    let boosterMs: Int
    let coinDiv: Int
    /// [stage, score_from, colors, time_gain_pct]
    let stages: [[Int]]
}

struct SimulationDTO: Decodable {
    let level: Int
    let runs: Int
    let wins: Int
    let winPct: Double
    let avgStars: Double
    let avgScore: Int
    let avgMovesLeft: Double
    let starDist: [Int]
}

struct HintDTO: Decodable {
    let a: Int?
    let b: Int?
}

enum GemKind {
    static let joker = 8
    static let empty = 255
    static let iceGoal = 8
    static let specialsGoal = 9

    static func assetName(_ kind: Int) -> String {
        kind == joker ? "joker_gem" : "gem_\(kind)"
    }
}

enum SpecialKind {
    static let none = 0
    static let lineH = 1
    static let lineV = 2
    static let bomb = 3
    static let joker = 4
}
