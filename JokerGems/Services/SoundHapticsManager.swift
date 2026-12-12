import AVFoundation
import UIKit

/// Procedural sound synthesizer + haptics. All effects are generated at runtime, no audio files.
@MainActor
final class SoundHapticsManager: ObservableObject {
    @Published var soundEnabled: Bool {
        didSet { UserDefaults.standard.set(soundEnabled, forKey: "jg_sound_enabled") }
    }
    @Published var hapticsEnabled: Bool {
        didSet { UserDefaults.standard.set(hapticsEnabled, forKey: "jg_haptics_enabled") }
    }

    private var audioEngine: AVAudioEngine?
    private var playerNode: AVAudioPlayerNode?
    private let sampleRate: Double = 44100.0
    private var audioReady = false

    init() {
        soundEnabled = UserDefaults.standard.object(forKey: "jg_sound_enabled") as? Bool ?? true
        hapticsEnabled = UserDefaults.standard.object(forKey: "jg_haptics_enabled") as? Bool ?? true
        setupAudio()
    }

    private func setupAudio() {
        do {
            try AVAudioSession.sharedInstance().setCategory(.ambient, mode: .default, options: [.mixWithOthers])
            try AVAudioSession.sharedInstance().setActive(true)
            let engine = AVAudioEngine()
            let node = AVAudioPlayerNode()
            engine.attach(node)
            let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1)!
            engine.connect(node, to: engine.mainMixerNode, format: format)
            try engine.start()
            audioEngine = engine
            playerNode = node
            audioReady = true
        } catch {
            audioReady = false
        }
    }

    private func impact(_ style: UIImpactFeedbackGenerator.FeedbackStyle) {
        if hapticsEnabled {
            UIImpactFeedbackGenerator(style: style).impactOccurred()
        }
    }

    func playTap() {
        impact(.light)
        playTone(freqStart: 560, freqEnd: 740, duration: 0.045, volume: 0.13)
    }

    func playSwap() {
        impact(.light)
        playTone(freqStart: 320, freqEnd: 480, duration: 0.07, volume: 0.12)
    }

    func playInvalid() {
        impact(.rigid)
        playTone(freqStart: 240, freqEnd: 170, duration: 0.12, volume: 0.14)
    }

    func playMatch(combo: Int) {
        impact(.soft)
        let base = 660.0 * pow(1.12, Double(min(combo, 8) - 1))
        playTone(freqStart: base, freqEnd: base * 1.5, duration: 0.09, volume: 0.16)
    }

    func playSpecial() {
        impact(.medium)
        playArpeggio(freqs: [587.33, 880.0, 1174.66], stepDuration: 0.05, volume: 0.17)
    }

    func playBlast() {
        impact(.heavy)
        playTone(freqStart: 180, freqEnd: 70, duration: 0.22, volume: 0.24)
    }

    func playJoker() {
        impact(.heavy)
        playArpeggio(freqs: [523.25, 659.25, 783.99, 1046.50, 1318.51], stepDuration: 0.06, volume: 0.2)
    }

    func playCoins() {
        impact(.soft)
        playArpeggio(freqs: [1318.51, 1567.98], stepDuration: 0.05, volume: 0.15)
    }

    func playWin() {
        if hapticsEnabled {
            UINotificationFeedbackGenerator().notificationOccurred(.success)
        }
        playArpeggio(freqs: [523.25, 659.25, 783.99, 1046.50, 1318.51, 1567.98], stepDuration: 0.085, volume: 0.22)
    }

    func playLoss() {
        if hapticsEnabled {
            UINotificationFeedbackGenerator().notificationOccurred(.warning)
        }
        playArpeggio(freqs: [392.0, 349.23, 293.66], stepDuration: 0.11, volume: 0.18)
    }

    private func playTone(freqStart: Double, freqEnd: Double, duration: Double, volume: Float) {
        guard soundEnabled, audioReady, let node = playerNode,
              let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1) else { return }
        let frameCount = AVAudioFrameCount(sampleRate * duration)
        guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frameCount),
              let channel = buffer.floatChannelData?[0] else { return }
        buffer.frameLength = frameCount
        var phase = 0.0
        for i in 0..<Int(frameCount) {
            let t = Double(i) / Double(frameCount)
            let freq = freqStart + (freqEnd - freqStart) * t
            channel[i] = Float(sin(phase)) * volume * Float(sin(.pi * t))
            phase += 2.0 * .pi * freq / sampleRate
        }
        schedule(buffer, on: node)
    }

    private func playArpeggio(freqs: [Double], stepDuration: Double, volume: Float) {
        guard soundEnabled, audioReady, let node = playerNode,
              let format = AVAudioFormat(standardFormatWithSampleRate: sampleRate, channels: 1) else { return }
        let stepFrames = Int(sampleRate * stepDuration)
        let total = stepFrames * freqs.count
        guard let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(total)),
              let channel = buffer.floatChannelData?[0] else { return }
        buffer.frameLength = AVAudioFrameCount(total)
        for (step, freq) in freqs.enumerated() {
            for i in 0..<stepFrames {
                let t = Double(i) / Double(stepFrames)
                channel[step * stepFrames + i] = Float(sin(2.0 * .pi * freq * Double(i) / sampleRate)) * volume * Float(sin(.pi * t))
            }
        }
        schedule(buffer, on: node)
    }

    private func schedule(_ buffer: AVAudioPCMBuffer, on node: AVAudioPlayerNode) {
        if let engine = audioEngine, !engine.isRunning {
            try? engine.start()
        }
        node.scheduleBuffer(buffer, at: nil, options: [], completionHandler: nil)
        if !node.isPlaying {
            node.play()
        }
    }
}
