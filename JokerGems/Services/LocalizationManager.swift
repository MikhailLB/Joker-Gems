import Foundation
import SwiftUI

enum AppLanguage: String, CaseIterable, Identifiable {
    case en = "en"
    case ru = "ru"
    case es = "es"
    case de = "de"

    var id: String { rawValue }

    var displayName: String {
        switch self {
        case .en: return "English"
        case .ru: return "Русский"
        case .es: return "Español"
        case .de: return "Deutsch"
        }
    }

    var shortCode: String {
        rawValue.uppercased()
    }
}

@MainActor
final class LocalizationManager: ObservableObject {
    @Published var language: AppLanguage {
        didSet {
            UserDefaults.standard.set(language.rawValue, forKey: storageKey)
        }
    }

    private let storageKey = "jg_app_language_v1"

    init() {
        if let saved = UserDefaults.standard.string(forKey: storageKey),
           let parsed = AppLanguage(rawValue: saved) {
            self.language = parsed
        } else {
            // English is the primary default language per product requirements
            let preferred = Locale.preferredLanguages.first?.prefix(2).lowercased() ?? "en"
            if let detected = AppLanguage(rawValue: String(preferred)) {
                self.language = detected
            } else {
                self.language = .en
            }
        }
    }

    func t(_ key: String) -> String {
        if let path = Bundle.main.path(forResource: language.rawValue, ofType: "lproj"),
           let bundle = Bundle(path: path) {
            let value = bundle.localizedString(forKey: key, value: nil, table: nil)
            if value != key {
                return value
            }
        }
        // Fallback to primary English bundle
        if let path = Bundle.main.path(forResource: "en", ofType: "lproj"),
           let bundle = Bundle(path: path) {
            return bundle.localizedString(forKey: key, value: key, table: nil)
        }
        return NSLocalizedString(key, comment: "")
    }

    func tf(_ key: String, _ args: CVarArg...) -> String {
        let format = t(key)
        return String(format: format, arguments: args)
    }
}
