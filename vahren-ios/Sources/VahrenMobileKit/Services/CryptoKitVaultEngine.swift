import CommonCrypto
import CryptoKit
import Foundation
import Security

private struct EncryptedHeaderSlot: Codable, Sendable {
    let salt: Data          // 16 bytes
    let iterations: UInt32  // PBKDF2-HMAC-SHA256 iterations
    let wrappedRoot: Data   // ChaChaPoly combined (12B nonce + 32B root + 16B tag = 60 bytes)
}

private struct VaultPayload: Codable, Sendable {
    var entries: [JournalEntry]
    var presenceSlots: [String: Data]
    var relayURL: String?
    var secondaryRoot: Data?
    var icloudConfig: ICloudVaultSyncConfig?
    var pairingAuthKey: Data? = nil
    var companionId: String? = nil
}

private struct EncryptedVaultFile: Codable, Sendable {
    let version: Int
    var hasPassphrase: Bool? // nil on Build 1 vaults => treated as true for backward compatibility
    var realSlot: EncryptedHeaderSlot
    var decoySlot: EncryptedHeaderSlot
    var realPayload: Data   // ChaChaPoly combined ciphertext
    var decoyPayload: Data  // ChaChaPoly combined ciphertext or uniform random chaff
}

/// Persistent on-device encrypted vault backed by Apple CryptoKit (`ChaChaPoly`) and
/// PBKDF2-HMAC-SHA256 (310,000 iterations in production). Zero plaintext is ever written to disk.
public actor CryptoKitVaultEngine: VaultEngineProtocol {
    private let fileURL: URL
    private let kdfIterations: UInt32
    private var activeSlotMode: VaultMode?
    private var activeRootKey: Data?
    private var cachedPayload: VaultPayload?

    public init(fileURL: URL? = nil, kdfIterations: UInt32 = 310_000) {
        if let fileURL {
            self.fileURL = fileURL
        } else {
            let dir = KeychainKEKStore.defaultDirectory()
            self.fileURL = dir.appending(path: "vahren-ios-vault.vhrn")
        }
        self.kdfIterations = kdfIterations
    }

    public func isInitialized() async -> Bool {
        FileManager.default.fileExists(atPath: fileURL.path(percentEncoded: false))
    }

    public func hasPassphrase() async -> Bool {
        guard let container = try? readContainer() else { return false }
        return container.hasPassphrase ?? true
    }

    public func activeMode() async -> VaultMode? {
        activeSlotMode
    }

    public func createSanctuary(passphrase: String) async throws {
        guard passphrase.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        let realRoot = Self.randomBytes(count: 32)
        let realSlot = try Self.sealSlot(slotIndex: 0, passphrase: passphrase, iterations: kdfIterations, rootKey: realRoot)
        // Slot 1 starts as indistinguishable uniform random chaff until Travel Decoy is configured
        let decoyChaffSlot = EncryptedHeaderSlot(
            salt: Self.randomBytes(count: 16),
            iterations: kdfIterations,
            wrappedRoot: Self.randomBytes(count: 60)
        )

        let emptyPayload = VaultPayload(
            entries: [],
            presenceSlots: [:],
            relayURL: nil,
            secondaryRoot: Self.randomBytes(count: 32),
            icloudConfig: nil
        )
        let realCiphertext = try Self.encryptPayload(emptyPayload, rootKey: realRoot, mode: .real)
        let decoyChaffPayload = Self.randomBytes(count: max(128, realCiphertext.count))

        let container = EncryptedVaultFile(
            version: 1,
            hasPassphrase: true,
            realSlot: realSlot,
            decoySlot: decoyChaffSlot,
            realPayload: realCiphertext,
            decoyPayload: decoyChaffPayload
        )
        try writeContainer(container)

        activeSlotMode = .real
        activeRootKey = realRoot
        cachedPayload = emptyPayload
    }

    /// Creates a Face ID-first encrypted vault using a fresh CSPRNG 256-bit root key.
    /// Slot 0 starts as uniform random chaff (zero offline password attack surface) until the user
    /// adds a Backup Passphrase via `setInitialPassphrase(_:)`.
    public func createSanctuaryWithRandomRoot() async throws -> Data {
        let realRoot = Self.randomBytes(count: 32)
        let realChaffSlot = EncryptedHeaderSlot(
            salt: Self.randomBytes(count: 16),
            iterations: kdfIterations,
            wrappedRoot: Self.randomBytes(count: 60)
        )
        let decoyChaffSlot = EncryptedHeaderSlot(
            salt: Self.randomBytes(count: 16),
            iterations: kdfIterations,
            wrappedRoot: Self.randomBytes(count: 60)
        )

        let emptyPayload = VaultPayload(
            entries: [],
            presenceSlots: [:],
            relayURL: nil,
            secondaryRoot: Self.randomBytes(count: 32),
            icloudConfig: nil
        )
        let realCiphertext = try Self.encryptPayload(emptyPayload, rootKey: realRoot, mode: .real)
        let decoyChaffPayload = Self.randomBytes(count: max(128, realCiphertext.count))

        let container = EncryptedVaultFile(
            version: 1,
            hasPassphrase: false,
            realSlot: realChaffSlot,
            decoySlot: decoyChaffSlot,
            realPayload: realCiphertext,
            decoyPayload: decoyChaffPayload
        )
        try writeContainer(container)

        activeSlotMode = .real
        activeRootKey = realRoot
        cachedPayload = emptyPayload
        return realRoot
    }

    public func rollbackFailedCreation() async {
        activeSlotMode = nil
        activeRootKey = nil
        cachedPayload = nil
        try? FileManager.default.removeItem(at: fileURL)
    }

    /// Seals Header Slot 0 on a Face ID-first vault without re-encrypting entries or rotating the root key.
    public func setInitialPassphrase(_ updated: String) async throws {
        guard activeSlotMode == .real, let root = activeRootKey else {
            throw VaultEngineError.decoyRestricted
        }
        guard updated.trimmingCharacters(in: .whitespacesAndNewlines).count >= 8 else {
            throw VaultEngineError.passphraseTooShort
        }
        var container = try readContainer()
        guard (container.hasPassphrase ?? true) == false else {
            throw VaultEngineError.passphraseAlreadySet
        }
        container.realSlot = try Self.sealSlot(
            slotIndex: 0,
            passphrase: updated,
            iterations: kdfIterations,
            rootKey: root
        )
        container.hasPassphrase = true
        try writeContainer(container)
    }

    /// Initializes a new vault (or links an existing unlocked Real vault) using an imported 32-byte
    /// `primary_root`, preserving any pre-existing local entries by merging on `id` and `updatedAt`.
    public func importVault(
        rootKey: Data,
        entries: [JournalEntry],
        relayURL: String?,
        passphrase: String?
    ) async throws {
        let secRoot: Data
        if activeSlotMode == .real, let existingSec = cachedPayload?.secondaryRoot, existingSec.count == 32 {
            secRoot = existingSec
        } else {
            secRoot = Self.randomBytes(count: 32)
        }
        try await importVaultWithRoots(
            primaryRoot: rootKey,
            secondaryRoot: secRoot,
            entries: entries,
            relayURL: relayURL,
            passphrase: passphrase
        )
    }

    /// Initializes a new vault (or links an existing unlocked Real vault) using verified 64-byte
    /// `(primaryRoot, secondaryRoot)` keys (for example, unwrapped from `Vahren-Backup-Key.vahren-key`
    /// shared with macOS `Vahren.app`).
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
        var mergedById: [String: JournalEntry] = [:]
        var existingSlots: [String: Data] = [:]
        var existingRelay: String?
        var existingICloud: ICloudVaultSyncConfig?
        var existingPairingAuthKey: Data?
        var existingCompanionId: String?
        var existingContainerForSameRoot: EncryptedVaultFile?

        if activeSlotMode == .real, let existing = cachedPayload {
            for e in existing.entries {
                mergedById[e.id] = e
            }
            existingSlots = existing.presenceSlots
            existingRelay = existing.relayURL
            existingICloud = existing.icloudConfig
            existingPairingAuthKey = existing.pairingAuthKey
            existingCompanionId = existing.companionId
            if let existingContainer = try? readContainer(),
               (try? Self.decryptPayload(existingContainer.realPayload, rootKey: primaryRoot, mode: .real)) != nil {
                existingContainerForSameRoot = existingContainer
            }
        } else if FileManager.default.fileExists(atPath: fileURL.path(percentEncoded: false)),
                  let onDiskContainer = try? readContainer(),
                  let decryptedOnDisk = try? Self.decryptPayload(onDiskContainer.realPayload, rootKey: primaryRoot, mode: .real) {
            // Re-linking while locked with the EXACT SAME vault root: preserve all 2-of-2 PBEE
            // second-half slots, local notes, iCloud config, companion identity, passphrase slot,
            // and Travel Decoy so re-linking never orphans split notes on Mac!
            for e in decryptedOnDisk.entries {
                mergedById[e.id] = e
            }
            existingSlots = decryptedOnDisk.presenceSlots
            existingRelay = decryptedOnDisk.relayURL
            existingICloud = decryptedOnDisk.icloudConfig
            existingPairingAuthKey = decryptedOnDisk.pairingAuthKey
            existingCompanionId = decryptedOnDisk.companionId
            existingContainerForSameRoot = onDiskContainer
            ConnectionDiagnosticsLog.shared.record(
                category: "vault",
                level: .info,
                "importVaultWithRoots preserved locked on-disk vault slots=\(existingSlots.count) entries=\(decryptedOnDisk.entries.count)"
            )
        }
        for incoming in entries {
            if let current = mergedById[incoming.id], current.updatedAt > incoming.updatedAt {
                continue
            }
            mergedById[incoming.id] = incoming
        }
        let sortedEntries = mergedById.values.sorted { $0.updatedAt > $1.updatedAt }
        let trimmedRelay = relayURL?.trimmingCharacters(in: .whitespacesAndNewlines)
        let finalRelay = (trimmedRelay?.isEmpty == false) ? trimmedRelay : existingRelay

        let realSlot: EncryptedHeaderSlot
        let hasPw: Bool
        if let pw = passphrase, pw.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 {
            realSlot = try Self.sealSlot(slotIndex: 0, passphrase: pw, iterations: kdfIterations, rootKey: primaryRoot)
            hasPw = true
        } else if let prior = existingContainerForSameRoot, (prior.hasPassphrase ?? true) {
            realSlot = prior.realSlot
            hasPw = true
        } else {
            realSlot = EncryptedHeaderSlot(
                salt: Self.randomBytes(count: 16),
                iterations: kdfIterations,
                wrappedRoot: Self.randomBytes(count: 60)
            )
            hasPw = false
        }
        let decoySlot = existingContainerForSameRoot?.decoySlot ?? EncryptedHeaderSlot(
            salt: Self.randomBytes(count: 16),
            iterations: kdfIterations,
            wrappedRoot: Self.randomBytes(count: 60)
        )
        let payload = VaultPayload(
            entries: sortedEntries,
            presenceSlots: existingSlots,
            relayURL: finalRelay,
            secondaryRoot: secondaryRoot,
            icloudConfig: existingICloud,
            pairingAuthKey: existingPairingAuthKey,
            companionId: existingCompanionId
        )
        let realCiphertext = try Self.encryptPayload(payload, rootKey: primaryRoot, mode: .real)
        let decoyPayload = existingContainerForSameRoot?.decoyPayload ?? Self.randomBytes(count: max(128, realCiphertext.count))

        let container = EncryptedVaultFile(
            version: 1,
            hasPassphrase: hasPw,
            realSlot: realSlot,
            decoySlot: decoySlot,
            realPayload: realCiphertext,
            decoyPayload: decoyPayload
        )
        try writeContainer(container)

        activeSlotMode = .real
        activeRootKey = primaryRoot
        cachedPayload = payload
    }

    public func getRelayURL() async -> String? {
        guard activeSlotMode == .real else { return nil }
        return cachedPayload?.relayURL
    }

    public func setRelayURL(_ url: String?) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        let trimmed = url?.trimmingCharacters(in: .whitespacesAndNewlines)
        payload.relayURL = (trimmed?.isEmpty ?? true) ? nil : trimmed
        try persistActivePayload(payload)
    }

    public func unlock(passphrase: String) async throws {
        let container = try readContainer()
        if (container.hasPassphrase ?? true),
           let root = Self.tryUnsealSlot(container.realSlot, slotIndex: 0, passphrase: passphrase) {
            let payload = try Self.decryptPayload(container.realPayload, rootKey: root, mode: .real)
            activeSlotMode = .real
            activeRootKey = root
            cachedPayload = payload
            return
        }
        if let root = Self.tryUnsealSlot(container.decoySlot, slotIndex: 1, passphrase: passphrase) {
            let payload = try Self.decryptPayload(container.decoyPayload, rootKey: root, mode: .decoy)
            activeSlotMode = .decoy
            activeRootKey = root
            cachedPayload = payload
            return
        }
        throw VaultEngineError.incorrectPassphrase
    }

    public func unlockWithRootKey(_ rootKey: Data) async throws {
        guard rootKey.count == 32 else { throw VaultEngineError.incorrectPassphrase }
        let container = try readContainer()
        do {
            let payload = try Self.decryptPayload(container.realPayload, rootKey: rootKey, mode: .real)
            activeSlotMode = .real
            activeRootKey = rootKey
            cachedPayload = payload
        } catch {
            throw VaultEngineError.incorrectPassphrase
        }
    }

    public func exportRealRootKey() async throws -> Data {
        guard activeSlotMode == .real, let root = activeRootKey else {
            throw VaultEngineError.decoyRestricted
        }
        return root
    }

    public func exportRealSecondaryRootKey() async throws -> Data {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        if let existing = payload.secondaryRoot, existing.count == 32 {
            return existing
        }
        // Lazily initialize EstateRoot on vaults created before Build 7
        let fresh = Self.randomBytes(count: 32)
        payload.secondaryRoot = fresh
        try persistActivePayload(payload)
        return fresh
    }

    public func getICloudSyncConfig() async -> ICloudVaultSyncConfig {
        guard activeSlotMode == .real else { return ICloudVaultSyncConfig() }
        return cachedPayload?.icloudConfig ?? ICloudVaultSyncConfig()
    }

    public func saveICloudSyncConfig(_ config: ICloudVaultSyncConfig) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        payload.icloudConfig = config
        try persistActivePayload(payload)
    }

    public func changePassphrase(current: String, updated: String) async throws {
        guard activeSlotMode == .real, let root = activeRootKey else {
            throw VaultEngineError.decoyRestricted
        }
        guard updated.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        var container = try readContainer()
        guard let verifiedRoot = Self.tryUnsealSlot(container.realSlot, slotIndex: 0, passphrase: current),
              verifiedRoot == root else {
            throw VaultEngineError.incorrectPassphrase
        }
        if Self.tryUnsealSlot(container.decoySlot, slotIndex: 1, passphrase: updated) != nil {
            throw VaultEngineError.decoyMatchesReal
        }
        container.realSlot = try Self.sealSlot(slotIndex: 0, passphrase: updated, iterations: kdfIterations, rootKey: root)
        try writeContainer(container)
    }

    public func configureTravelDecoy(realPassphrase: String, decoyPassphrase: String) async throws {
        guard activeSlotMode == .real, let root = activeRootKey else {
            throw VaultEngineError.decoyRestricted
        }
        guard decoyPassphrase.trimmingCharacters(in: .whitespacesAndNewlines).count >= 6 else {
            throw VaultEngineError.passphraseTooShort
        }
        guard decoyPassphrase != realPassphrase else {
            throw VaultEngineError.decoyMatchesReal
        }
        var container = try readContainer()
        guard let verifiedRoot = Self.tryUnsealSlot(container.realSlot, slotIndex: 0, passphrase: realPassphrase),
              verifiedRoot == root else {
            throw VaultEngineError.incorrectPassphrase
        }

        let decoyRoot = Self.randomBytes(count: 32)
        let starterEntries = [
            JournalEntry(
                chamber: .myJournal,
                title: "Weekend Packing List",
                body: "Passport, boarding pass, USB-C cable, noise-canceling headphones, running shoes, light rain jacket.",
                tags: ["travel"]
            ),
            JournalEntry(
                chamber: .myJournal,
                title: "Coffee & Reading Notes",
                body: "Light roast pour-over ratio: 18g coffee to 300g water at 93C. Pick up novel before flight.",
                tags: ["notes"]
            ),
        ]
        let decoyPayload = VaultPayload(entries: starterEntries, presenceSlots: [:])
        container.decoySlot = try Self.sealSlot(slotIndex: 1, passphrase: decoyPassphrase, iterations: kdfIterations, rootKey: decoyRoot)
        container.decoyPayload = try Self.encryptPayload(decoyPayload, rootKey: decoyRoot, mode: .decoy)
        try writeContainer(container)
    }

    public func lock() async {
        activeSlotMode = nil
        activeRootKey = nil
        cachedPayload = nil
    }

    public func listEntries(in chamber: VaultChamber) async throws -> [JournalEntry] {
        guard let payload = cachedPayload else { throw VaultEngineError.vaultLocked }
        return payload.entries
            .filter { $0.chamber == chamber }
            .sorted { $0.updatedAt > $1.updatedAt }
    }

    public func saveEntry(_ entry: JournalEntry) async throws -> JournalEntry {
        guard var payload = cachedPayload else { throw VaultEngineError.vaultLocked }
        var updated = entry
        updated.updatedAt = Date()
        if let idx = payload.entries.firstIndex(where: { $0.id == updated.id }) {
            payload.entries[idx] = updated
        } else {
            payload.entries.append(updated)
        }
        if activeSlotMode == .real, var ic = payload.icloudConfig {
            ic.trashedEntryIds.removeValue(forKey: updated.id)
            payload.icloudConfig = ic
        }
        try persistActivePayload(payload)
        return updated
    }

    public func saveSyncedEntry(_ entry: JournalEntry) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        if let idx = payload.entries.firstIndex(where: { $0.id == entry.id }) {
            payload.entries[idx] = entry
        } else {
            payload.entries.append(entry)
        }
        if var ic = payload.icloudConfig {
            ic.trashedEntryIds.removeValue(forKey: entry.id)
            payload.icloudConfig = ic
        }
        try persistActivePayload(payload)
    }

    public func deleteEntry(id: String, in chamber: VaultChamber) async throws {
        guard var payload = cachedPayload else { throw VaultEngineError.vaultLocked }
        payload.entries.removeAll { $0.id == id && $0.chamber == chamber }
        if activeSlotMode == .real {
            var ic = payload.icloudConfig ?? ICloudVaultSyncConfig()
            ic.trashedEntryIds[id] = UInt64(max(0, Int64(Date().timeIntervalSince1970)))
            payload.icloudConfig = ic
        }
        try persistActivePayload(payload)
    }

    public func deleteSyncedEntry(id: String, in chamber: VaultChamber) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        payload.entries.removeAll { $0.id == id && $0.chamber == chamber }
        try persistActivePayload(payload)
    }

    public func putPresenceSlot(slotHex: String, tokenBlob: Data) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.vaultLocked
        }
        try ProximityPresenceKey.validateSlotHex(slotHex)
        try ProximityPresenceKey.validateTokenBlob(tokenBlob)
        payload.presenceSlots[slotHex.lowercased()] = tokenBlob
        try persistActivePayload(payload)
    }

    public func getPresenceSlot(slotHex: String) async throws -> Data? {
        guard activeSlotMode == .real, let payload = cachedPayload else {
            throw VaultEngineError.vaultLocked
        }
        try ProximityPresenceKey.validateSlotHex(slotHex)
        return payload.presenceSlots[slotHex.lowercased()]
    }

    public func deletePresenceSlot(slotHex: String) async throws -> Bool {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.vaultLocked
        }
        try ProximityPresenceKey.validateSlotHex(slotHex)
        let existed = payload.presenceSlots.removeValue(forKey: slotHex.lowercased()) != nil
        if existed {
            try persistActivePayload(payload)
        }
        return existed
    }

    public func presenceSlotCount() async -> Int {
        guard activeSlotMode == .real, let payload = cachedPayload else { return 0 }
        return payload.presenceSlots.count
    }

    public func getPairingAuthKey() async -> Data? {
        guard activeSlotMode == .real, let key = cachedPayload?.pairingAuthKey, key.count == 32 else {
            return nil
        }
        return key
    }

    public func setPairingAuthKey(_ key: Data?) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        if let key {
            guard key.count == 32 else { throw VaultEngineError.corruptVaultData }
            payload.pairingAuthKey = key
        } else {
            payload.pairingAuthKey = nil
        }
        try persistActivePayload(payload)
    }

    public func currentCompanionId() async -> String? {
        guard activeSlotMode == .real else { return nil }
        return cachedPayload?.companionId
    }

    public func setCompanionId(_ id: String) async throws {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        let clean = id.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !clean.isEmpty else { throw VaultEngineError.corruptVaultData }
        payload.companionId = clean
        try persistActivePayload(payload)
    }

    public func getOrCreateCompanionId() async throws -> String {
        guard activeSlotMode == .real, var payload = cachedPayload else {
            throw VaultEngineError.decoyRestricted
        }
        if let existing = payload.companionId, !existing.isEmpty {
            return existing
        }
        let generated = Self.randomBytes(count: 6).map { String(format: "%02x", $0) }.joined()
        payload.companionId = generated
        try persistActivePayload(payload)
        return generated
    }

    // MARK: - Persistence & Cryptography

    private func persistActivePayload(_ payload: VaultPayload) throws {
        guard let mode = activeSlotMode, let root = activeRootKey else {
            throw VaultEngineError.vaultLocked
        }
        var container = try readContainer()
        let ciphertext = try Self.encryptPayload(payload, rootKey: root, mode: mode)
        switch mode {
        case .real:
            container.realPayload = ciphertext
        case .decoy:
            container.decoyPayload = ciphertext
        }
        try writeContainer(container)
        cachedPayload = payload
    }

    private func readContainer() throws -> EncryptedVaultFile {
        let data = try Data(contentsOf: fileURL)
        do {
            return try JSONDecoder().decode(EncryptedVaultFile.self, from: data)
        } catch {
            throw VaultEngineError.corruptVaultData
        }
    }

    private func writeContainer(_ container: EncryptedVaultFile) throws {
        var dir = fileURL.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var dirValues = URLResourceValues()
        dirValues.isExcludedFromBackup = true
        try? dir.setResourceValues(dirValues)

        let encoded = try JSONEncoder().encode(container)
        try encoded.write(to: fileURL, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])

        var fileURLCopy = fileURL
        var fileValues = URLResourceValues()
        fileValues.isExcludedFromBackup = true
        try? fileURLCopy.setResourceValues(fileValues)
    }

    private static func randomBytes(count: Int) -> Data {
        var bytes = Data(count: count)
        let status = bytes.withUnsafeMutableBytes { ptr in
            SecRandomCopyBytes(kSecRandomDefault, count, ptr.baseAddress!)
        }
        precondition(status == errSecSuccess, "CSPRNG failure")
        return bytes
    }

    private static func deriveSlotKEK(passphrase: String, salt: Data, iterations: UInt32) -> SymmetricKey {
        let passData = Data(passphrase.utf8)
        var derived = Data(count: 32)
        let result = derived.withUnsafeMutableBytes { derivedPtr in
            salt.withUnsafeBytes { saltPtr in
                passData.withUnsafeBytes { passPtr in
                    CCKeyDerivationPBKDF(
                        CCPBKDFAlgorithm(kCCPBKDF2),
                        passPtr.bindMemory(to: Int8.self).baseAddress,
                        passData.count,
                        saltPtr.bindMemory(to: UInt8.self).baseAddress,
                        salt.count,
                        CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256),
                        iterations,
                        derivedPtr.bindMemory(to: UInt8.self).baseAddress,
                        32
                    )
                }
            }
        }
        precondition(result == kCCSuccess, "PBKDF2 derivation failed")
        return SymmetricKey(data: derived)
    }

    private static func sealSlot(
        slotIndex: Int,
        passphrase: String,
        iterations: UInt32,
        rootKey: Data
    ) throws -> EncryptedHeaderSlot {
        let salt = randomBytes(count: 16)
        let kek = deriveSlotKEK(passphrase: passphrase, salt: salt, iterations: iterations)
        let aad = Data("VAHREN-IOS-SLOT-v1|\(slotIndex)".utf8)
        let sealed = try ChaChaPoly.seal(rootKey, using: kek, authenticating: aad)
        return EncryptedHeaderSlot(salt: salt, iterations: iterations, wrappedRoot: sealed.combined)
    }

    private static func tryUnsealSlot(
        _ slot: EncryptedHeaderSlot,
        slotIndex: Int,
        passphrase: String
    ) -> Data? {
        guard slot.salt.count == 16, slot.iterations >= 1_000, slot.iterations <= 2_000_000 else {
            return nil
        }
        let kek = deriveSlotKEK(passphrase: passphrase, salt: slot.salt, iterations: slot.iterations)
        let aad = Data("VAHREN-IOS-SLOT-v1|\(slotIndex)".utf8)
        guard let box = try? ChaChaPoly.SealedBox(combined: slot.wrappedRoot),
              let root = try? ChaChaPoly.open(box, using: kek, authenticating: aad),
              root.count == 32 else {
            return nil
        }
        return root
    }

    private static func payloadKey(rootKey: Data, mode: VaultMode) -> SymmetricKey {
        HKDF<SHA256>.deriveKey(
            inputKeyMaterial: SymmetricKey(data: rootKey),
            salt: Data("VAHREN-IOS-HKDF-SALT-v1".utf8),
            info: Data("VAHREN-IOS-PAYLOAD|\(mode.rawValue)".utf8),
            outputByteCount: 32
        )
    }

    private static func encryptPayload(_ payload: VaultPayload, rootKey: Data, mode: VaultMode) throws -> Data {
        let plain = try JSONEncoder().encode(payload)
        let key = payloadKey(rootKey: rootKey, mode: mode)
        let aad = Data("VAHREN-IOS-VAULT-v1|\(mode.rawValue)".utf8)
        let sealed = try ChaChaPoly.seal(plain, using: key, authenticating: aad)
        return sealed.combined
    }

    private static func decryptPayload(_ ciphertext: Data, rootKey: Data, mode: VaultMode) throws -> VaultPayload {
        let key = payloadKey(rootKey: rootKey, mode: mode)
        let aad = Data("VAHREN-IOS-VAULT-v1|\(mode.rawValue)".utf8)
        let box = try ChaChaPoly.SealedBox(combined: ciphertext)
        let plain = try ChaChaPoly.open(box, using: key, authenticating: aad)
        return try JSONDecoder().decode(VaultPayload.self, from: plain)
    }
}
