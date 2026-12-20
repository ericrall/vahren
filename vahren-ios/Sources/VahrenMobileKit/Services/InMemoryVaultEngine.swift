import Foundation

/// Plain-English vault errors surfaced cleanly in the UI.
public enum VaultEngineError: LocalizedError, Equatable, Sendable {
    case passphraseTooShort
    case incorrectPassphrase
    case decoyMatchesReal
    case vaultLocked
    case decoyRestricted
    case corruptVaultData
    case invalidPresenceSlot
    case passphraseAlreadySet
    case passphraseRequiredForAction

    public var errorDescription: String? {
        switch self {
        case .passphraseTooShort:
            "Please choose a passphrase with at least 8 characters."
        case .incorrectPassphrase:
            "That passphrase did not unlock your vault. Please try again."
        case .decoyMatchesReal:
            "Your Travel Decoy passphrase must be different from your main passphrase."
        case .vaultLocked:
            "Unlock Vahren to view or save entries."
        case .decoyRestricted:
            "This setting is unavailable while Travel Decoy is active."
        case .corruptVaultData:
            "Vault integrity check failed. No data was modified."
        case .invalidPresenceSlot:
            "Presence share failed format validation."
        case .passphraseAlreadySet:
            "A backup passphrase is already configured. Use Change Passphrase instead."
        case .passphraseRequiredForAction:
            "Add a Backup Passphrase first so you cannot lock yourself out."
        }
    }
}

/// Actor-isolated in-memory reference engine for SwiftUI Previews and lightweight unit tests.
public actor InMemoryVaultEngine: VaultEngineProtocol {
    private var initialized = false
    private var realPassphrase: String?
    private var decoyPassphrase: String?
    private var mode: VaultMode?
    private var realEntries: [String: JournalEntry] = [:]
    private var decoyEntries: [String: JournalEntry] = [:]
    private var presenceSlots: [String: Data] = [:]
    private var storedRelayURL: String?
    private var syntheticRoot = Data(repeating: 0x5A, count: 32)
    private var syntheticSecondaryRoot = Data(repeating: 0x6B, count: 32)
    private var icloudConfig = ICloudVaultSyncConfig()
    private var pairingAuthKey: Data?
    private var companionId: String?

    public init() {}

    public func isInitialized() async -> Bool {
        initialized
    }

    public func hasPassphrase() async -> Bool {
        realPassphrase != nil
    }

    public func activeMode() async -> VaultMode? {
        mode
    }

    public func createSanctuary(passphrase: String) async throws {
        guard passphrase.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        initialized = true
        realPassphrase = passphrase
        mode = .real
    }

    public func createSanctuaryWithRandomRoot() async throws -> Data {
        initialized = true
        realPassphrase = nil
        mode = .real
        return syntheticRoot
    }

    public func rollbackFailedCreation() async {
        initialized = false
        realPassphrase = nil
        decoyPassphrase = nil
        mode = nil
        realEntries = [:]
        decoyEntries = [:]
        presenceSlots = [:]
    }

    public func setInitialPassphrase(_ updated: String) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        guard realPassphrase == nil else { throw VaultEngineError.passphraseAlreadySet }
        guard updated.trimmingCharacters(in: .whitespacesAndNewlines).count >= 8 else {
            throw VaultEngineError.passphraseTooShort
        }
        realPassphrase = updated
    }

    public func importVault(
        rootKey: Data,
        entries: [JournalEntry],
        relayURL: String?,
        passphrase: String?
    ) async throws {
        try await importVaultWithRoots(
            primaryRoot: rootKey,
            secondaryRoot: syntheticSecondaryRoot,
            entries: entries,
            relayURL: relayURL,
            passphrase: passphrase
        )
    }

    public func importVaultWithRoots(
        primaryRoot: Data,
        secondaryRoot: Data,
        entries: [JournalEntry],
        relayURL: String?,
        passphrase: String?
    ) async throws {
        guard primaryRoot.count == 32, secondaryRoot.count == 32 else {
            throw VaultEngineError.corruptVaultData
        }
        syntheticRoot = primaryRoot
        syntheticSecondaryRoot = secondaryRoot
        initialized = true
        mode = .real
        if let passphrase, !passphrase.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            realPassphrase = passphrase
        } else if realPassphrase == nil {
            realPassphrase = nil
        }
        if let relayURL, !relayURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            storedRelayURL = relayURL
        }
        for entry in entries {
            if let existing = realEntries[entry.id], existing.updatedAt > entry.updatedAt {
                continue
            }
            realEntries[entry.id] = entry
        }
    }

    public func getRelayURL() async -> String? {
        mode == .real ? storedRelayURL : nil
    }

    public func setRelayURL(_ url: String?) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        let trimmed = url?.trimmingCharacters(in: .whitespacesAndNewlines)
        storedRelayURL = (trimmed?.isEmpty ?? true) ? nil : trimmed
    }

    public func unlock(passphrase: String) async throws {
        if let real = realPassphrase, real == passphrase {
            mode = .real
            return
        }
        if let decoy = decoyPassphrase, decoy == passphrase {
            mode = .decoy
            return
        }
        throw VaultEngineError.incorrectPassphrase
    }

    public func unlockWithRootKey(_ rootKey: Data) async throws {
        guard initialized, rootKey == syntheticRoot else {
            throw VaultEngineError.incorrectPassphrase
        }
        mode = .real
    }

    public func exportRealRootKey() async throws -> Data {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        return syntheticRoot
    }

    public func exportRealSecondaryRootKey() async throws -> Data {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        return syntheticSecondaryRoot
    }

    public func getICloudSyncConfig() async -> ICloudVaultSyncConfig {
        mode == .real ? icloudConfig : ICloudVaultSyncConfig()
    }

    public func saveICloudSyncConfig(_ config: ICloudVaultSyncConfig) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        icloudConfig = config
    }

    public func changePassphrase(current: String, updated: String) async throws {
        guard mode == .real, realPassphrase == current else {
            throw VaultEngineError.incorrectPassphrase
        }
        guard updated.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        if let decoy = decoyPassphrase, decoy == updated {
            throw VaultEngineError.decoyMatchesReal
        }
        realPassphrase = updated
    }

    public func configureTravelDecoy(realPassphrase: String, decoyPassphrase: String) async throws {
        guard mode == .real, self.realPassphrase == realPassphrase else {
            throw VaultEngineError.incorrectPassphrase
        }
        guard decoyPassphrase.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        guard decoyPassphrase != realPassphrase else {
            throw VaultEngineError.decoyMatchesReal
        }
        self.decoyPassphrase = decoyPassphrase
        if decoyEntries.isEmpty {
            let starter = JournalEntry(
                chamber: .myJournal,
                title: "Weekend Packing List",
                body: "Chargers, headphones, jacket, running shoes, and boarding pass.",
                tags: ["travel"]
            )
            decoyEntries[starter.id] = starter
        }
    }

    public func lock() async {
        mode = nil
    }

    public func listEntries(in chamber: VaultChamber) async throws -> [JournalEntry] {
        guard let mode else { throw VaultEngineError.vaultLocked }
        let source = mode == .real ? realEntries : decoyEntries
        return source.values
            .filter { $0.chamber == chamber }
            .sorted { $0.updatedAt > $1.updatedAt }
    }

    public func saveEntry(_ entry: JournalEntry) async throws -> JournalEntry {
        guard let mode else { throw VaultEngineError.vaultLocked }
        var updated = entry
        updated.updatedAt = Date()
        if mode == .real {
            realEntries[updated.id] = updated
            icloudConfig.trashedEntryIds.removeValue(forKey: updated.id)
        } else {
            decoyEntries[updated.id] = updated
        }
        return updated
    }

    public func saveSyncedEntry(_ entry: JournalEntry) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        realEntries[entry.id] = entry
        icloudConfig.trashedEntryIds.removeValue(forKey: entry.id)
    }

    public func deleteEntry(id: String, in chamber: VaultChamber) async throws {
        guard let mode else { throw VaultEngineError.vaultLocked }
        if mode == .real {
            if realEntries[id]?.chamber == chamber {
                realEntries.removeValue(forKey: id)
                icloudConfig.trashedEntryIds[id] = UInt64(max(0, Int64(Date().timeIntervalSince1970)))
            }
        } else {
            if decoyEntries[id]?.chamber == chamber {
                decoyEntries.removeValue(forKey: id)
            }
        }
    }

    public func deleteSyncedEntry(id: String, in chamber: VaultChamber) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        if realEntries[id]?.chamber == chamber {
            realEntries.removeValue(forKey: id)
        }
    }

    public func putPresenceSlot(slotHex: String, tokenBlob: Data) async throws {
        guard mode == .real else { throw VaultEngineError.vaultLocked }
        try ProximityPresenceKey.validateSlotHex(slotHex)
        try ProximityPresenceKey.validateTokenBlob(tokenBlob)
        presenceSlots[slotHex.lowercased()] = tokenBlob
    }

    public func getPresenceSlot(slotHex: String) async throws -> Data? {
        guard mode == .real else { throw VaultEngineError.vaultLocked }
        try ProximityPresenceKey.validateSlotHex(slotHex)
        return presenceSlots[slotHex.lowercased()]
    }

    public func deletePresenceSlot(slotHex: String) async throws -> Bool {
        guard mode == .real else { throw VaultEngineError.vaultLocked }
        try ProximityPresenceKey.validateSlotHex(slotHex)
        return presenceSlots.removeValue(forKey: slotHex.lowercased()) != nil
    }

    public func presenceSlotCount() async -> Int {
        mode == .real ? presenceSlots.count : 0
    }

    public func getPairingAuthKey() async -> Data? {
        mode == .real ? pairingAuthKey : nil
    }

    public func setPairingAuthKey(_ key: Data?) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        if let key {
            guard key.count == 32 else { throw VaultEngineError.corruptVaultData }
            pairingAuthKey = key
        } else {
            pairingAuthKey = nil
        }
    }

    public func currentCompanionId() async -> String? {
        mode == .real ? companionId : nil
    }

    public func setCompanionId(_ id: String) async throws {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        let clean = id.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { throw VaultEngineError.corruptVaultData }
        companionId = clean
    }

    public func getOrCreateCompanionId() async throws -> String {
        guard mode == .real else { throw VaultEngineError.decoyRestricted }
        if let existing = companionId, !existing.isEmpty {
            return existing
        }
        let generated = String(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(12)).lowercased()
        companionId = generated
        return generated
    }
}
