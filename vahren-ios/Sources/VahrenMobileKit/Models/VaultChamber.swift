import Foundation

/// Everyday spaces backed by isolated cryptographic roots (`InnerHearthRoot` vs `EstateRoot`).
public enum VaultChamber: String, CaseIterable, Identifiable, Sendable {
    case myJournal = "inner-hearth"
    case familyFolder = "family-estate"

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .myJournal:
            "My Journal"
        case .familyFolder:
            "Family Folder"
        }
    }

    public var subtitle: String {
        switch self {
        case .myJournal:
            "For your eyes only — excluded from family handoff forever"
        case .familyFolder:
            "Shared cleanly with loved ones via Family Envelopes"
        }
    }

    public var systemImage: String {
        switch self {
        case .myJournal:
            "book.closed.fill"
        case .familyFolder:
            "folder.badge.person.crop"
        }
    }
}
