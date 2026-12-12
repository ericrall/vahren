import Foundation

/// Errors surfaced cleanly in plain English across the mobile vault boundary.
public enum VaultEngineError: LocalizedError, Equatable, Sendable {
    case passphraseTooShort
    case incorrectPassphrase
    case vaultLocked

    public var errorDescription: String? {
        switch self {
        case .passphraseTooShort:
            "Please choose a password with at least 6 characters."
        case .incorrectPassphrase:
            "That password didn't unlock your vault — please try again."
        case .vaultLocked:
            "Unlock Vahren to view or save notes."
        }
    }
}

/// Actor-isolated reference engine for SwiftUI Previews and automated SwiftPM tests.
/// Production iOS builds link `libvahren_ffi.a` implementing the identical `VaultEngineProtocol`.
public actor InMemoryVaultEngine: VaultEngineProtocol {
    private var storedPassphrase: String?
    private var unlocked = false
    private var entriesById: [String: JournalEntry] = [:]

    public init() {}

    public func isInitialized() async -> Bool {
        storedPassphrase != nil
    }

    public func createSanctuary(passphrase: String) async throws {
        guard passphrase.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        storedPassphrase = passphrase
        unlocked = true
    }

    public func unlock(passphrase: String) async throws {
        guard let stored = storedPassphrase, stored == passphrase else {
            throw VaultEngineError.incorrectPassphrase
        }
        unlocked = true
    }

    public func lock() async {
        unlocked = false
    }

    public func listEntries(in chamber: VaultChamber) async throws -> [JournalEntry] {
        guard unlocked else { throw VaultEngineError.vaultLocked }
        return entriesById.values
            .filter { $0.chamber == chamber }
            .sorted { $0.updatedAt > $1.updatedAt }
    }

    public func saveEntry(_ entry: JournalEntry) async throws -> JournalEntry {
        guard unlocked else { throw VaultEngineError.vaultLocked }
        var updated = entry
        updated.updatedAt = Date()
        entriesById[updated.id] = updated
        return updated
    }
}
