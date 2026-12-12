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
    let upgrades: [UpgradeDTO]
    let themes: [ThemeDTO]
    let stats: StatsDTO
    let session: SessionDTO?
    let events: EventsDTO
}

struct LevelDTO: Decodable, Identifiable {
    let n: Int
    let stars: Int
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
}

struct GoalDTO: Equatable {
    let kind: Int
    let target: Int
    let progress: Int
    var done: Bool { progress >= target }
}

struct SessionDTO: Decodable {
    let level: Int
    let status: String
    let movesLeft: Int
    let movesTotal: Int
    let score: Int
    let stars: Int
    let thresholds: [Int]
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
    let levels: [LevelInfoDTO]
    let ranks: [[Int]]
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
