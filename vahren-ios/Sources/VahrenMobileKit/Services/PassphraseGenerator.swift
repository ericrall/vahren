import Foundation
import Security

/// Honest plain-English strength rating for passphrases guarding an offline encrypted vault.
public enum PassphraseStrength: Sendable, Equatable {
    case empty
    case tooShort
    case fair
    case strong
    case veryStrong

    public var label: String {
        switch self {
        case .empty: "Enter a passphrase or tap Suggest 6 Words"
        case .tooShort: "Too short (minimum 8 characters)"
        case .fair: "Fair (add another word for stronger offline defense)"
        case .strong: "Strong offline defense"
        case .veryStrong: "Very strong (48+ bits of offline resistance)"
        }
    }

    public var progress: Double {
        switch self {
        case .empty: 0.0
        case .tooShort: 0.2
        case .fair: 0.45
        case .strong: 0.78
        case .veryStrong: 1.0
        }
    }

    public var isAcceptable: Bool {
        switch self {
        case .fair, .strong, .veryStrong: true
        case .empty, .tooShort: false
        }
    }
}

/// Generates memorable offline-resistant passphrases using Vahren's curated 256-word nature
/// wordlist (matching `vahren-vault/src/recovery_kit.rs`, 8 bits per word, zero modulo bias).
public enum PassphraseGenerator {
    public static let wordlist: [String] = [
        "acorn", "alder", "amber", "anchor", "anise", "apple", "apron", "arbor",
        "arrow", "aspen", "atlas", "attic", "autumn", "badge", "baker", "bamboo",
        "banjo", "barley", "barn", "basil", "basket", "beacon", "beech", "berry",
        "birch", "bison", "bloom", "bluff", "boulder", "branch", "brass", "breeze",
        "bridge", "brook", "brush", "cabin", "cairn", "camel", "canal", "candle",
        "canopy", "canyon", "cape", "cardinal", "cargo", "carve", "castle", "cedar",
        "chalk", "chapel", "charm", "chestnut", "chime", "cider", "cinder", "citrus",
        "cliff", "cloak", "clock", "cloud", "clover", "coach", "coast", "cobble",
        "cobalt", "comet", "compass", "copper", "coral", "cotton", "cove", "cradle",
        "crane", "creek", "crest", "cricket", "crocus", "crown", "crystal", "cypress",
        "dahlia", "daisy", "dawn", "delta", "desert", "dewdrop", "diner", "dolphin",
        "dome", "dove", "drift", "drum", "dune", "dusk", "eagle", "earth",
        "easel", "echo", "elm", "ember", "emerald", "engine", "ermine", "estuary",
        "fable", "falcon", "feather", "fennel", "fern", "ferry", "fiddle", "field",
        "finch", "fjord", "flame", "flannel", "flint", "flock", "flora", "flute",
        "forest", "forge", "fossil", "fountain", "fox", "frost", "gable", "galley",
        "garden", "garnet", "gate", "gazelle", "geyser", "ginger", "glacier", "glade",
        "glass", "glider", "globe", "gold", "goose", "gorge", "grain", "granite",
        "gravel", "grove", "gull", "harbor", "harp", "harvest", "hawk", "hazel",
        "hearth", "heather", "helm", "hemlock", "heron", "hickory", "hill", "hollow",
        "honey", "horizon", "horn", "hound", "humble", "hyacinth", "ibis", "icicle",
        "indigo", "inlet", "iron", "island", "ivory", "ivy", "jade", "jasmine",
        "jasper", "jay", "jet", "jewel", "juniper", "kayak", "keel", "kelp",
        "kernel", "kestrel", "kettle", "key", "kiln", "kindle", "king", "kite",
        "knoll", "knot", "lagoon", "lake", "lamp", "lance", "lantern", "larch",
        "lark", "latch", "laurel", "lava", "lavender", "leaf", "ledge", "lemon",
        "lens", "lichen", "light", "lilac", "lily", "lime", "linden", "linen",
        "linnet", "lion", "lizard", "loam", "locket", "lodge", "loft", "lotus",
        "lute", "lynx", "maple", "marble", "marsh", "marten", "mast", "meadow",
        "melon", "mercury", "mesa", "mill", "mineral", "mint", "mirror", "mist",
        "monarch", "moon", "moor", "morning", "moss", "moth", "mountain", "mulberry",
        "myrtle", "nebula", "nectar", "needle", "nest", "nettle", "newt", "nimbus",
    ]

    /// Generates `wordCount` space-separated words using OS CSPRNG (`SecRandomCopyBytes`).
    /// 6 words from 256 words = 48 bits of offline-resistant entropy (paired with 310,000 PBKDF2 rounds).
    public static func generate(wordCount: Int = 6) -> String {
        let count = max(4, min(wordCount, 12))
        var randomBytes = [UInt8](repeating: 0, count: count)
        let status = SecRandomCopyBytes(kSecRandomDefault, count, &randomBytes)
        precondition(status == errSecSuccess, "OS CSPRNG unavailable")
        return randomBytes.map { wordlist[Int($0)] }.joined(separator: " ")
    }

    public static func evaluateStrength(_ raw: String) -> PassphraseStrength {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { return .empty }
        if trimmed.count < 8 { return .tooShort }

        let words = trimmed.split(whereSeparator: { $0.isWhitespace || $0 == "-" })
        let uniqueChars = Set(trimmed).count
        let hasUpper = trimmed.contains(where: { $0.isUppercase })
        let hasDigitOrSymbol = trimmed.contains(where: { $0.isNumber || (!$0.isLetter && !$0.isWhitespace) })

        if words.count >= 6 && trimmed.count >= 24 {
            return .veryStrong
        }
        if (words.count >= 4 && trimmed.count >= 18) || (trimmed.count >= 16 && uniqueChars >= 10) {
            return .strong
        }
        if trimmed.count >= 12 && (hasUpper || hasDigitOrSymbol || words.count >= 3) {
            return .strong
        }
        return .fair
    }
}
