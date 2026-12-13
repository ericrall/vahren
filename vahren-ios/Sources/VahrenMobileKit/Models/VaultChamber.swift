import Foundation

/// Isolated encrypted spaces inside a Vahren vault.
public enum VaultChamber: String, CaseIterable, Codable, Identifiable, Sendable {
    case myJournal = "inner-hearth"
    case familyFolder = "family-estate"

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .myJournal:
            "My Vault"
        case .familyFolder:
            "Shared Folder"
        }
    }

    public var subtitle: String {
        switch self {
        case .myJournal:
            "Private writing, records, and personal notes kept wholly on device"
        case .familyFolder:
            "Optional separate space kept isolated from your primary vault"
        }
    }

    public var systemImage: String {
        switch self {
        case .myJournal:
            "book.closed.fill"
        case .familyFolder:
            "folder.fill"
        }
    }
}
