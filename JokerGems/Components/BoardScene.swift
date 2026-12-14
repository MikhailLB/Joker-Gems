import SpriteKit
import SwiftUI
import UIKit

struct BoardTheme {
    let tileA: UIColor
    let tileB: UIColor
    let panel: UIColor
    let rim: UIColor

    static func of(_ id: Int) -> BoardTheme {
        switch id {
        case 1: return BoardTheme(tileA: UIColor(hex: 0x5A1028), tileB: UIColor(hex: 0x6E1734), panel: UIColor(hex: 0x2A0712), rim: UIColor(hex: 0xF5C542))
        case 2: return BoardTheme(tileA: UIColor(hex: 0x0F4A35), tileB: UIColor(hex: 0x15603F), panel: UIColor(hex: 0x06261B), rim: UIColor(hex: 0xE9D27A))
        case 3: return BoardTheme(tileA: UIColor(hex: 0x14306B), tileB: UIColor(hex: 0x1C3F86), panel: UIColor(hex: 0x081638), rim: UIColor(hex: 0x9FD8FF))
        case 4: return BoardTheme(tileA: UIColor(hex: 0x6A4A12), tileB: UIColor(hex: 0x82601A), panel: UIColor(hex: 0x2F1F05), rim: UIColor(hex: 0xFFE38A))
        case 5: return BoardTheme(tileA: UIColor(hex: 0x1D1D2E), tileB: UIColor(hex: 0x2A2A42), panel: UIColor(hex: 0x0B0B14), rim: UIColor(hex: 0xD86BFF))
        default: return BoardTheme(tileA: UIColor(hex: 0x3B1466), tileB: UIColor(hex: 0x4A1C7E), panel: UIColor(hex: 0x1C0833), rim: UIColor(hex: 0xF5C542))
        }
    }
}

enum GemPalette {
    static func color(_ kind: Int) -> UIColor {
        switch kind {
        case 0: return UIColor(hex: 0xFF3D7F)
        case 1: return UIColor(hex: 0xD13BFF)
        case 2: return UIColor(hex: 0x9B5CFF)
        case 3: return UIColor(hex: 0xFF4040)
        case 4: return UIColor(hex: 0x3FE0FF)
        case 5: return UIColor(hex: 0xFF9A1F)
        case 6: return UIColor(hex: 0x4F8BFF)
        case 7: return UIColor(hex: 0x4FE36A)
        default: return UIColor(hex: 0xFFD54A)
        }
    }
}

extension SKAction {
    private func timed(_ mode: SKActionTimingMode) -> SKAction {
        timingMode = mode
        return self
    }
    func easeIn() -> SKAction { timed(.easeIn) }
    func easeOut() -> SKAction { timed(.easeOut) }
    func easeInOut() -> SKAction { timed(.easeInEaseOut) }
}

extension UIColor {
    convenience init(hex: UInt32, alpha: CGFloat = 1) {
        self.init(red: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
                  blue: CGFloat(hex & 0xFF) / 255, alpha: alpha)
    }
}

final class GemNode: SKNode {
    let kind: Int
    let special: Int

    init(kind: Int, special: Int, size: CGFloat, texture: SKTexture) {
        self.kind = kind
        self.special = special
        super.init()
        let sprite = SKSpriteNode(texture: texture, size: CGSize(width: size * 0.86, height: size * 0.86))
        sprite.zPosition = 0.2
        addChild(sprite)
        decorate(size: size)
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    private func decorate(size: CGFloat) {
        switch special {
        case SpecialKind.lineH, SpecialKind.lineV:
            let horizontal = special == SpecialKind.lineH
            for offset in [-0.13, 0.13] {
                let bar = SKShapeNode(rectOf: horizontal ? CGSize(width: size * 0.84, height: size * 0.09) : CGSize(width: size * 0.09, height: size * 0.84),
                                      cornerRadius: size * 0.04)
                bar.fillColor = UIColor.white.withAlphaComponent(0.9)
                bar.strokeColor = UIColor(hex: 0xFFF2B0)
                bar.glowWidth = 2
                bar.lineWidth = 1
                bar.position = horizontal ? CGPoint(x: 0, y: size * offset) : CGPoint(x: size * offset, y: 0)
                bar.zPosition = 0.3
                addChild(bar)
                bar.run(.repeatForever(.sequence([.fadeAlpha(to: 0.45, duration: 0.5), .fadeAlpha(to: 1, duration: 0.5)])))
            }
        case SpecialKind.bomb:
            let ring = SKShapeNode(circleOfRadius: size * 0.44)
            ring.strokeColor = UIColor(hex: 0xFFD54A)
            ring.lineWidth = max(2, size * 0.06)
            ring.glowWidth = size * 0.08
            ring.fillColor = UIColor(hex: 0xFFB300, alpha: 0.14)
            ring.zPosition = 0.1
            addChild(ring)
            ring.run(.repeatForever(.sequence([.scale(to: 1.08, duration: 0.45), .scale(to: 0.94, duration: 0.45)])))
        case SpecialKind.joker:
            let ring = SKShapeNode(circleOfRadius: size * 0.46)
            ring.strokeColor = UIColor(hex: 0xFF5CF0)
            ring.lineWidth = max(2, size * 0.05)
            ring.glowWidth = size * 0.1
            ring.zPosition = 0.1
            addChild(ring)
            let colors: [UIColor] = [UIColor(hex: 0xFF5CF0), UIColor(hex: 0x5CE1FF), UIColor(hex: 0xFFE14D), UIColor(hex: 0x6BFF7A)]
            var idx = 0
            ring.run(.repeatForever(.sequence([.wait(forDuration: 0.25), .run { idx = (idx + 1) % colors.count; ring.strokeColor = colors[idx] }])))
            run(.repeatForever(.sequence([.rotate(byAngle: 0.12, duration: 0.6), .rotate(byAngle: -0.12, duration: 0.6)])))
        default:
            break
        }
    }
}

final class BoardScene: SKScene {
    static let cols = 8
    static let rows = 8

    var onSwap: ((Int, Int) -> Void)?
    var onTapCell: ((Int) -> Void)?
    var onStep: ((StepDTO) -> Void)?
    var tapMode = false { didSet { clearSelection() } }
    var inputEnabled = true
    var comboFormat = "Combo x%d"
    private(set) var isAnimating = false
    private var lockToken = 0
    private var playToken = 0
    private var playing = false

    private let boardNode = SKNode()
    private let tileLayer = SKNode()
    private let cropNode = SKCropNode()
    private let gemLayer = SKNode()
    private let iceLayer = SKNode()
    private let fxLayer = SKNode()
    private var gems: [GemNode?] = Array(repeating: nil, count: 64)
    private var iceNodes: [SKShapeNode?] = Array(repeating: nil, count: 64)
    private var cells: [BoardCell] = []
    private var themeId = 0
    private var cellSize: CGFloat = 40
    private var textures: [String: SKTexture] = [:]
    private var touchStart: (cell: Int, point: CGPoint)?
    private var selected: Int?
    private var selectionNode: SKShapeNode?
    private var hintPair: (Int, Int)?

    override init(size: CGSize) {
        super.init(size: size)
        scaleMode = .resizeFill
        backgroundColor = .clear
        anchorPoint = CGPoint(x: 0.5, y: 0.5)
        addChild(boardNode)
        boardNode.addChild(tileLayer)
        cropNode.zPosition = 1
        boardNode.addChild(cropNode)
        iceLayer.zPosition = 0
        gemLayer.zPosition = 1
        cropNode.addChild(iceLayer)
        cropNode.addChild(gemLayer)
        fxLayer.zPosition = 5
        boardNode.addChild(fxLayer)
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func didMove(to view: SKView) {
        layoutBoard()
    }

    /// Unfreezes rendering after the app returns to the foreground.
    func resume() {
        view?.isPaused = false
        isPaused = false
    }

    override func didChangeSize(_ oldSize: CGSize) {
        layoutBoard()
    }

    // MARK: - Geometry

    private func position(of i: Int) -> CGPoint {
        let r = i / Self.cols, c = i % Self.cols
        return CGPoint(x: (CGFloat(c) - 3.5) * cellSize, y: (3.5 - CGFloat(r)) * cellSize)
    }

    private func cell(at p: CGPoint) -> Int? {
        let local = convert(p, to: boardNode)
        let c = Int(floor(local.x / cellSize + 4))
        let r = Int(floor(4 - local.y / cellSize))
        guard (0..<Self.cols).contains(c), (0..<Self.rows).contains(r) else { return nil }
        return r * Self.cols + c
    }

    private func texture(_ name: String) -> SKTexture {
        if let t = textures[name] { return t }
        let t = SKTexture(imageNamed: name)
        textures[name] = t
        return t
    }

    private func layoutBoard() {
        guard size.width > 10, size.height > 10 else { return }
        let side = min(size.width, size.height) * 0.96
        cellSize = floor(side / CGFloat(Self.cols))
        drawTiles()
        let mask = SKSpriteNode(color: .white, size: CGSize(width: cellSize * 8, height: cellSize * 8))
        cropNode.maskNode = mask
        rebuildNodes()
    }

    private func drawTiles() {
        tileLayer.removeAllChildren()
        let theme = BoardTheme.of(themeId)
        let total = cellSize * 8
        let panel = SKShapeNode(rectOf: CGSize(width: total + cellSize * 0.32, height: total + cellSize * 0.32), cornerRadius: cellSize * 0.32)
        panel.fillColor = theme.panel.withAlphaComponent(0.86)
        panel.strokeColor = theme.rim
        panel.lineWidth = max(2, cellSize * 0.07)
        panel.glowWidth = cellSize * 0.06
        panel.zPosition = -1
        tileLayer.addChild(panel)
        for i in 0..<64 {
            let r = i / 8, c = i % 8
            let tile = SKShapeNode(rectOf: CGSize(width: cellSize - 2, height: cellSize - 2), cornerRadius: cellSize * 0.14)
            tile.fillColor = ((r + c) % 2 == 0 ? theme.tileA : theme.tileB).withAlphaComponent(0.92)
            tile.strokeColor = .clear
            tile.position = position(of: i)
            tileLayer.addChild(tile)
        }
    }

    // MARK: - Board state

    func load(cells newCells: [BoardCell], theme: Int, intro: Bool) {
        playToken += 1
        playing = false
        isAnimating = false
        removeAllActions()
        fxLayer.removeAllChildren()
        resume()
        clearHint()
        clearSelection()
        cells = newCells
        if theme != themeId {
            themeId = theme
            drawTiles()
        }
        rebuildNodes()
        guard intro else { return }
        for (i, node) in gems.enumerated() {
            guard let node else { continue }
            let target = position(of: i)
            node.position = CGPoint(x: target.x, y: target.y + cellSize * 9)
            let delay = Double(7 - i / 8) * 0.045 + Double(i % 8) * 0.012
            node.run(.sequence([.wait(forDuration: delay), .move(to: target, duration: 0.32).easeIn(), bounce()]))
        }
        lockInput(for: 0.8)
    }

    /// Blocks touches for a short time on the wall clock, so a stalled scene can never lock input for good.
    private func lockInput(for seconds: TimeInterval) {
        lockToken += 1
        let token = lockToken
        isAnimating = true
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            guard let self, self.lockToken == token, !self.playing else { return }
            self.isAnimating = false
        }
    }

    func setTheme(_ theme: Int) {
        guard theme != themeId else { return }
        themeId = theme
        drawTiles()
    }

    private func rebuildNodes() {
        gemLayer.removeAllChildren()
        iceLayer.removeAllChildren()
        gems = Array(repeating: nil, count: 64)
        iceNodes = Array(repeating: nil, count: 64)
        guard cells.count == 64 else { return }
        for i in 0..<64 {
            setIce(i, layers: cells[i].ice, animated: false)
            if cells[i].kind != GemKind.empty {
                let node = makeGem(kind: cells[i].kind, special: cells[i].special)
                node.position = position(of: i)
                gemLayer.addChild(node)
                gems[i] = node
            }
        }
    }

    private func makeGem(kind: Int, special: Int) -> GemNode {
        GemNode(kind: kind, special: special, size: cellSize, texture: texture(GemKind.assetName(kind)))
    }

    private func setIce(_ i: Int, layers: Int, animated: Bool) {
        if let old = iceNodes[i] {
            iceNodes[i] = nil
            if animated {
                old.run(.sequence([.group([.scale(to: 1.25, duration: 0.18), .fadeOut(withDuration: 0.18)]), .removeFromParent()]))
            } else {
                old.removeFromParent()
            }
        }
        guard layers > 0 else { return }
        let ice = SKShapeNode(rectOf: CGSize(width: cellSize - 4, height: cellSize - 4), cornerRadius: cellSize * 0.16)
        ice.fillColor = UIColor(hex: 0xBFEFFF, alpha: layers >= 2 ? 0.62 : 0.38)
        ice.strokeColor = UIColor(hex: 0xE8FBFF, alpha: 0.95)
        ice.lineWidth = layers >= 2 ? 3 : 1.5
        ice.glowWidth = 1.5
        ice.position = position(of: i)
        let crack = SKShapeNode()
        let path = CGMutablePath()
        let s = cellSize * 0.3
        path.move(to: CGPoint(x: -s, y: s * 0.6))
        path.addLine(to: CGPoint(x: -s * 0.1, y: s * 0.1))
        path.addLine(to: CGPoint(x: s * 0.2, y: s * 0.7))
        path.move(to: CGPoint(x: -s * 0.1, y: s * 0.1))
        path.addLine(to: CGPoint(x: s * 0.6, y: -s * 0.8))
        crack.path = path
        crack.strokeColor = UIColor.white.withAlphaComponent(0.7)
        crack.lineWidth = 1.2
        ice.addChild(crack)
        iceLayer.addChild(ice)
        iceNodes[i] = ice
    }

    private func bounce() -> SKAction {
        .sequence([.scaleY(to: 0.9, duration: 0.05), .scaleY(to: 1, duration: 0.07)])
    }

    // MARK: - Input

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard inputEnabled, !isAnimating, let t = touches.first else { return }
        let p = t.location(in: self)
        guard let c = cell(at: p) else { return }
        touchStart = (c, p)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard inputEnabled, !isAnimating, !tapMode, let start = touchStart, let t = touches.first else { return }
        let p = t.location(in: self)
        let dx = p.x - start.point.x, dy = p.y - start.point.y
        guard max(abs(dx), abs(dy)) > cellSize * 0.35 else { return }
        touchStart = nil
        let r = start.cell / 8, c = start.cell % 8
        var target: Int?
        if abs(dx) > abs(dy) {
            if dx > 0, c < 7 { target = start.cell + 1 }
            if dx < 0, c > 0 { target = start.cell - 1 }
        } else {
            if dy > 0, r > 0 { target = start.cell - 8 }
            if dy < 0, r < 7 { target = start.cell + 8 }
        }
        clearSelection()
        if let target { requestSwap(start.cell, target) }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        defer { touchStart = nil }
        guard inputEnabled, !isAnimating, let start = touchStart else { return }
        if tapMode {
            onTapCell?(start.cell)
            return
        }
        if let sel = selected {
            if sel == start.cell {
                clearSelection()
            } else if isAdjacent(sel, start.cell) {
                clearSelection()
                requestSwap(sel, start.cell)
            } else {
                select(start.cell)
            }
        } else {
            select(start.cell)
        }
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        touchStart = nil
    }

    private func isAdjacent(_ a: Int, _ b: Int) -> Bool {
        let (ra, ca, rb, cb) = (a / 8, a % 8, b / 8, b % 8)
        return (ra == rb && abs(ca - cb) == 1) || (ca == cb && abs(ra - rb) == 1)
    }

    private func select(_ i: Int) {
        clearSelection()
        selected = i
        let ring = SKShapeNode(rectOf: CGSize(width: cellSize - 3, height: cellSize - 3), cornerRadius: cellSize * 0.18)
        ring.strokeColor = UIColor(hex: 0xFFE38A)
        ring.lineWidth = 3
        ring.glowWidth = 4
        ring.position = position(of: i)
        ring.zPosition = 4
        ring.run(.repeatForever(.sequence([.fadeAlpha(to: 0.5, duration: 0.35), .fadeAlpha(to: 1, duration: 0.35)])))
        fxLayer.addChild(ring)
        selectionNode = ring
    }

    private func clearSelection() {
        selected = nil
        selectionNode?.removeFromParent()
        selectionNode = nil
    }

    private func requestSwap(_ a: Int, _ b: Int) {
        clearHint()
        onSwap?(a, b)
    }

    // MARK: - Hint

    func showHint(_ a: Int, _ b: Int) {
        guard !isAnimating, hintPair == nil else { return }
        hintPair = (a, b)
        for i in [a, b] {
            gems[i]?.run(.repeatForever(.sequence([.scale(to: 1.14, duration: 0.32), .scale(to: 1, duration: 0.32)])), withKey: "hint")
        }
    }

    func clearHint() {
        guard let (a, b) = hintPair else { return }
        hintPair = nil
        for i in [a, b] {
            gems[i]?.removeAction(forKey: "hint")
            gems[i]?.setScale(1)
        }
    }

    // MARK: - Event playback

    func playInvalid(_ a: Int, _ b: Int) {
        guard let na = gems[a], let nb = gems[b] else { return }
        lockInput(for: 0.28)
        let pa = position(of: a), pb = position(of: b)
        na.zPosition = 2
        na.run(.sequence([.move(to: pb, duration: 0.13), .move(to: pa, duration: 0.13)]))
        nb.run(.sequence([.move(to: pa, duration: 0.13), .move(to: pb, duration: 0.13)])) {
            na.zPosition = 0
        }
    }

    /// Plays a resolved move. `completion` runs exactly once: when the animation ends, or after a
    /// wall-clock timeout if the scene stalls (paused or detached view), snapping the board to `final`.
    func play(events: EventsDTO, final: [BoardCell], completion: @escaping () -> Void) {
        clearHint()
        clearSelection()
        resume()
        playToken += 1
        let token = playToken
        playing = true
        isAnimating = true
        let finish: () -> Void = { [weak self] in
            guard let self, self.playToken == token, self.playing else { return }
            self.playing = false
            self.sync(final)
            self.isAnimating = false
            completion()
        }
        let timeout = min(20, 1.5 + Double(events.steps.count) * 1.4 + (events.shuffled ? 1 : 0))
        DispatchQueue.main.asyncAfter(deadline: .now() + timeout) { [weak self] in
            guard let self, self.playToken == token, self.playing else { return }
            self.removeAllActions()
            self.fxLayer.removeAllChildren()
            for node in self.gemLayer.children { node.removeAllActions() }
            self.rebuildAfterStall(final)
            finish()
        }
        let afterSwap: () -> Void = { [weak self] in
            self?.runSteps(events.steps, index: 0) {
                guard let self else { return }
                if events.shuffled {
                    self.playShuffle(final, completion: finish)
                } else {
                    finish()
                }
            }
        }
        if events.action == "swap", let pair = events.swap, pair.count == 2 {
            animateSwap(pair[0], pair[1], completion: afterSwap)
        } else if events.action == "shuffle" {
            playShuffle(final, completion: finish)
        } else {
            afterSwap()
        }
    }

    private func animateSwap(_ a: Int, _ b: Int, completion: @escaping () -> Void) {
        let na = gems[a], nb = gems[b]
        let pa = position(of: a), pb = position(of: b)
        na?.zPosition = 2
        na?.run(.move(to: pb, duration: 0.15).easeInOut())
        nb?.run(.move(to: pa, duration: 0.15).easeInOut())
        gems[a] = nb
        gems[b] = na
        run(.wait(forDuration: 0.16)) {
            na?.zPosition = 0
            completion()
        }
    }

    private func runSteps(_ steps: [StepDTO], index: Int, completion: @escaping () -> Void) {
        guard index < steps.count else {
            completion()
            return
        }
        animateStep(steps[index]) { [weak self] in
            self?.runSteps(steps, index: index + 1, completion: completion)
        }
    }

    private func animateStep(_ s: StepDTO, done: @escaping () -> Void) {
        onStep?(s)
        var t: TimeInterval = 0
        for b in s.blasts where b.count == 2 {
            blastFX(at: b[0], special: b[1])
        }
        if !s.blasts.isEmpty { t = 0.12 }

        var center = CGPoint.zero
        for i in s.cleared {
            center.x += position(of: i).x
            center.y += position(of: i).y
            guard let node = gems[i] else { continue }
            gems[i] = nil
            let color = GemPalette.color(node.kind)
            node.run(.sequence([.wait(forDuration: t), .group([.scale(to: 0.15, duration: 0.17), .fadeOut(withDuration: 0.17)]), .removeFromParent()]))
            sparkle(at: position(of: i), color: color, delay: t)
        }
        for ice in s.ice where ice.count == 2 {
            let i = ice[0], left = ice[1]
            run(.wait(forDuration: t)) { [weak self] in self?.setIce(i, layers: left, animated: true) }
        }
        if !s.cleared.isEmpty, s.gain > 0 {
            let n = CGFloat(s.cleared.count)
            scorePopup("+\(s.gain)", at: CGPoint(x: center.x / n, y: center.y / n), delay: t)
        }
        if s.combo >= 2 {
            comboBanner(String(format: comboFormat, s.combo), delay: t)
        }
        t += 0.19

        for c in s.created where c.count == 3 {
            let i = c[0]
            let old = gems[i]
            let node = makeGem(kind: c[1], special: c[2])
            node.position = position(of: i)
            node.setScale(0.1)
            node.alpha = 0
            gemLayer.addChild(node)
            gems[i] = node
            old?.run(.sequence([.wait(forDuration: t - 0.05), .removeFromParent()]))
            node.run(.sequence([.wait(forDuration: t - 0.05), .group([.fadeIn(withDuration: 0.1), .scale(to: 1.25, duration: 0.14)]), .scale(to: 1, duration: 0.1)]))
            sparkle(at: position(of: i), color: UIColor(hex: 0xFFE38A), delay: t)
        }
        if !s.created.isEmpty { t += 0.18 }

        var end = t
        for f in s.falls where f.count == 2 {
            let from = f[0], to = f[1]
            guard let node = gems[from] else { continue }
            gems[from] = nil
            gems[to] = node
            let rows = Double((to - from) / 8)
            let dur = 0.08 + 0.045 * rows
            node.run(.sequence([.wait(forDuration: t), .move(to: position(of: to), duration: dur).easeIn(), bounce()]))
            end = max(end, t + dur + 0.12)
        }
        for sp in s.spawns where sp.count == 4 {
            let i = sp[0], drop = CGFloat(sp[3])
            let node = makeGem(kind: sp[1], special: sp[2])
            let target = position(of: i)
            node.position = CGPoint(x: target.x, y: target.y + drop * cellSize)
            gemLayer.addChild(node)
            gems[i]?.removeFromParent()
            gems[i] = node
            let dur = 0.08 + 0.045 * Double(drop)
            node.run(.sequence([.wait(forDuration: t), .move(to: target, duration: dur).easeIn(), bounce()]))
            end = max(end, t + dur + 0.12)
        }
        run(.wait(forDuration: end + 0.03), completion: done)
    }

    private func playShuffle(_ final: [BoardCell], completion: @escaping () -> Void) {
        for node in gems.compactMap({ $0 }) {
            node.run(.group([.scale(to: 0.1, duration: 0.22), .rotate(byAngle: .pi, duration: 0.22), .fadeOut(withDuration: 0.22)]))
        }
        run(.wait(forDuration: 0.25)) { [weak self] in
            guard let self else { return }
            self.cells = final
            self.rebuildNodes()
            for node in self.gems.compactMap({ $0 }) {
                node.setScale(0.1)
                node.run(.scale(to: 1, duration: 0.24).easeOut())
            }
            self.run(.wait(forDuration: 0.26), completion: completion)
        }
    }

    private func rebuildAfterStall(_ final: [BoardCell]) {
        guard final.count == 64 else { return }
        cells = final
        rebuildNodes()
    }

    /// Reconciles nodes with the authoritative board from Rust.
    func sync(_ final: [BoardCell]) {
        guard final.count == 64 else { return }
        for i in 0..<64 {
            let want = final[i]
            if let node = gems[i], node.kind == want.kind, node.special == want.special {
                node.position = position(of: i)
                node.setScale(1)
                node.alpha = 1
            } else {
                gems[i]?.removeFromParent()
                gems[i] = nil
                if want.kind != GemKind.empty {
                    let node = makeGem(kind: want.kind, special: want.special)
                    node.position = position(of: i)
                    gemLayer.addChild(node)
                    gems[i] = node
                }
            }
            if cells.count == 64, cells[i].ice != want.ice || (want.ice > 0) != (iceNodes[i] != nil) {
                setIce(i, layers: want.ice, animated: false)
            }
        }
        cells = final
        for child in gemLayer.children where !(gems.contains { $0 === child }) {
            child.removeFromParent()
        }
    }

    func highlight(_ indices: [Int]) {
        for i in indices {
            sparkle(at: position(of: i), color: UIColor(hex: 0xFFE38A), delay: 0.6)
        }
    }

    // MARK: - FX

    private func blastFX(at i: Int, special: Int) {
        let p = position(of: i)
        let total = cellSize * 8
        switch special {
        case SpecialKind.lineH, SpecialKind.lineV:
            let horizontal = special == SpecialKind.lineH
            let beam = SKSpriteNode(color: UIColor(hex: 0xFFF6C8), size: horizontal ? CGSize(width: total, height: cellSize * 0.5) : CGSize(width: cellSize * 0.5, height: total))
            beam.position = horizontal ? CGPoint(x: 0, y: p.y) : CGPoint(x: p.x, y: 0)
            beam.blendMode = .add
            beam.alpha = 0.95
            if horizontal { beam.yScale = 0.1 } else { beam.xScale = 0.1 }
            fxLayer.addChild(beam)
            let grow: SKAction = horizontal ? .scaleY(to: 1, duration: 0.08) : .scaleX(to: 1, duration: 0.08)
            beam.run(.sequence([grow, .fadeOut(withDuration: 0.25), .removeFromParent()]))
        case SpecialKind.bomb:
            for (k, color) in [UIColor(hex: 0xFFD54A), UIColor(hex: 0xFF7A1F)].enumerated() {
                let ring = SKShapeNode(circleOfRadius: cellSize * 1.6)
                ring.strokeColor = color
                ring.lineWidth = cellSize * 0.18
                ring.glowWidth = cellSize * 0.2
                ring.position = p
                ring.setScale(0.15)
                fxLayer.addChild(ring)
                ring.run(.sequence([.wait(forDuration: Double(k) * 0.05), .group([.scale(to: 1, duration: 0.26), .fadeOut(withDuration: 0.3)]), .removeFromParent()]))
            }
        case SpecialKind.joker:
            let flash = SKShapeNode(circleOfRadius: total * 0.75)
            flash.fillColor = UIColor(hex: 0xFFE6FF, alpha: 0.5)
            flash.strokeColor = UIColor(hex: 0xFF5CF0)
            flash.lineWidth = cellSize * 0.2
            flash.glowWidth = cellSize * 0.4
            flash.position = p
            flash.setScale(0.05)
            fxLayer.addChild(flash)
            flash.run(.sequence([.group([.scale(to: 1, duration: 0.32), .fadeOut(withDuration: 0.36)]), .removeFromParent()]))
            for k in 0..<12 {
                sparkle(at: p, color: GemPalette.color(k % 8), delay: Double(k) * 0.01)
            }
        default:
            break
        }
    }

    private func sparkle(at p: CGPoint, color: UIColor, delay: TimeInterval) {
        for k in 0..<5 {
            let dot = SKShapeNode(circleOfRadius: cellSize * 0.07)
            dot.fillColor = color
            dot.strokeColor = .white
            dot.lineWidth = 0.5
            dot.glowWidth = 2
            dot.position = p
            dot.alpha = 0
            fxLayer.addChild(dot)
            let angle = Double(k) / 5 * 2 * .pi + Double.random(in: 0...0.8)
            let dist = cellSize * CGFloat.random(in: 0.45...0.8)
            let move = SKAction.moveBy(x: cos(angle) * dist, y: sin(angle) * dist, duration: 0.3)
            move.timingMode = .easeOut
            dot.run(.sequence([.wait(forDuration: delay), .fadeIn(withDuration: 0.01), .group([move, .fadeOut(withDuration: 0.3), .scale(to: 0.3, duration: 0.3)]), .removeFromParent()]))
        }
    }

    private func scorePopup(_ text: String, at p: CGPoint, delay: TimeInterval) {
        let label = SKLabelNode()
        label.attributedText = NSAttributedString(string: text, attributes: [
            .font: UIFont.systemFont(ofSize: max(14, cellSize * 0.42), weight: .black),
            .foregroundColor: UIColor(hex: 0xFFE38A),
            .strokeColor: UIColor(hex: 0x4A1060),
            .strokeWidth: -4,
        ])
        label.verticalAlignmentMode = .center
        label.position = p
        label.zPosition = 10
        label.alpha = 0
        fxLayer.addChild(label)
        label.run(.sequence([.wait(forDuration: delay), .fadeIn(withDuration: 0.05),
                             .group([.moveBy(x: 0, y: cellSize * 0.9, duration: 0.6), .sequence([.wait(forDuration: 0.35), .fadeOut(withDuration: 0.25)])]),
                             .removeFromParent()]))
    }

    private func comboBanner(_ text: String, delay: TimeInterval) {
        let label = SKLabelNode()
        label.attributedText = NSAttributedString(string: text, attributes: [
            .font: UIFont.systemFont(ofSize: max(20, cellSize * 0.7), weight: .black),
            .foregroundColor: UIColor.white,
            .strokeColor: UIColor(hex: 0xC2187A),
            .strokeWidth: -5,
        ])
        label.verticalAlignmentMode = .center
        label.zPosition = 12
        label.setScale(0.3)
        label.alpha = 0
        fxLayer.addChild(label)
        label.run(.sequence([.wait(forDuration: delay), .group([.fadeIn(withDuration: 0.08), .scale(to: 1.1, duration: 0.16)]), .scale(to: 1, duration: 0.08),
                             .wait(forDuration: 0.35), .fadeOut(withDuration: 0.2), .removeFromParent()]))
    }
}

/// Hosts the app-wide SKView. Presenting one scene in two SKViews (SwiftUI rebuilds the board on rotation
/// or layout changes) leaves the scene frozen once the old view is torn down, so the view is re-parented instead.
final class BoardHostView: UIView {
    static let shared: SKView = {
        let view = SKView()
        view.allowsTransparency = true
        view.backgroundColor = .clear
        view.ignoresSiblingOrder = false
        view.preferredFramesPerSecond = 60
        view.isMultipleTouchEnabled = false
        return view
    }()

    let scene: BoardScene

    init(scene: BoardScene) {
        self.scene = scene
        super.init(frame: .zero)
        backgroundColor = .clear
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard window != nil else { return }
        attach()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        if Self.shared.superview === self {
            Self.shared.frame = bounds
        }
    }

    func attach() {
        let view = Self.shared
        if view.superview !== self {
            view.removeFromSuperview()
            view.frame = bounds
            view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
            addSubview(view)
        }
        if view.scene !== scene {
            view.presentScene(scene)
        }
        view.isPaused = false
        scene.isPaused = false
    }
}

struct BoardView: UIViewRepresentable {
    let scene: BoardScene

    func makeUIView(context: Context) -> BoardHostView {
        BoardHostView(scene: scene)
    }

    func updateUIView(_ view: BoardHostView, context: Context) {}
}
