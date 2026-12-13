import Foundation
import Observation

/// Observable MainActor coordinator powering the Vahren iOS app (encrypted vault, Face ID KEK,
/// Travel Decoy, and zero-dongle Mac Presence Bridge).
@Observable
@MainActor
public final class SanctuaryStore {
    public private(set) var isInitialized = false
    public private(set) var hasPassphrase = false
    public private(set) var isUnlocked = false
    public private(set) var isAuthenticating = false
    public private(set) var activeMode: VaultMode = .real
    public private(set) var journalEntries: [JournalEntry] = []
    public private(set) var familyEntries: [JournalEntry] = []
    public private(set) var syncStatus = SyncStatus()
    public private(set) var isFaceIdEnabled = false
    public private(set) var isMacBridgeRunning = false
    public private(set) var macBridgeURL: String?
    public private(set) var presenceSlotCount = 0
    public var relayURL = ""
    public private(set) var relayHealth: RelayHealthPayload?
    public private(set) var isProbingRelay = false
    public private(set) var isSyncingRelay = false
    private var syncedInnerSeq: UInt64 = 0
    private var syncedInnerHeadHash: [UInt8] = UniformSyncEnvelope.genesisChainHash
    private var pushedEntryFingerprints: [String: Date] = [:]
    public var searchQuery = ""
    public var statusMessage: String?
    public var errorMessage: String?

    private let engine: any VaultEngineProtocol
    private let keychain: KeychainKEKStore
    private let relayClient: RelaySyncClient
    private let presenceServer: LocalPresenceServer

    public init(
        engine: any VaultEngineProtocol = CryptoKitVaultEngine(),
        keychain: KeychainKEKStore = KeychainKEKStore(),
        relayClient: RelaySyncClient = RelaySyncClient()
    ) {
        self.engine = engine
        self.keychain = keychain
        self.relayClient = relayClient
        self.presenceServer = LocalPresenceServer(engine: engine)
        self.isFaceIdEnabled = keychain.isEnabled()
    }

    public var filteredVaultEntries: [JournalEntry] {
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return journalEntries }
        return journalEntries.filter { entry in
            entry.title.lowercased().contains(q)
                || entry.body.lowercased().contains(q)
                || entry.tags.contains(where: { $0.lowercased().contains(q) })
        }
    }

    public func refreshInitialization() async {
        isInitialized = await engine.isInitialized()
        hasPassphrase = await engine.hasPassphrase()
        isFaceIdEnabled = keychain.isEnabled()
    }

    public func createSanctuary(passphrase: String, enableBiometrics: Bool = false) async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            try await engine.createSanctuary(passphrase: passphrase)
            isInitialized = true
            hasPassphrase = true
            isUnlocked = true
            activeMode = .real
            if enableBiometrics {
                let rootKey = try await engine.exportRealRootKey()
                do {
                    try keychain.enableQuickUnlock(rootKey: rootKey)
                    isFaceIdEnabled = true
                } catch {
                    // Vault creation succeeded; surface non-fatal biometric enrollment note cleanly
                    isFaceIdEnabled = false
                }
            }
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    /// 1-tap Face ID / Touch ID first launch: verifies biometrics, creates a CSPRNG 256-bit
    /// encrypted vault with zero password slot on disk, and wraps the root key behind
    /// `.biometryCurrentSet`. Automatically rolls back if Keychain enrollment fails.
    public func createSanctuaryWithBiometrics(authenticator: BiometricAuthenticator = BiometricAuthenticator()) async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }

        let verified = await authenticator.authenticate(reason: "Create your private Vahren vault")
        guard verified else {
            errorMessage = "\(authenticator.biometryLabel()) verification was cancelled. Try again or create with a passphrase."
            return
        }

        do {
            let rootKey = try await engine.createSanctuaryWithRandomRoot()
            do {
                try keychain.enableQuickUnlock(rootKey: rootKey)
            } catch {
                await engine.rollbackFailedCreation()
                errorMessage = "Could not protect your vault key with \(authenticator.biometryLabel()): \(error.localizedDescription)"
                return
            }
            isInitialized = true
            hasPassphrase = false
            isFaceIdEnabled = true
            isUnlocked = true
            activeMode = .real
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    /// Seals a Backup Passphrase into Header Slot 0 on a Face ID-first vault so the user has
    /// offline recovery, Travel Decoy, and safe Emergency Lockdown.
    public func setInitialBackupPassphrase(_ passphrase: String) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            try await engine.setInitialPassphrase(passphrase)
            hasPassphrase = true
            statusMessage = "Backup Passphrase saved. You can now use Travel Decoy and Emergency Lockdown safely."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    public func unlock(passphrase: String) async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            try await engine.unlock(passphrase: passphrase)
            activeMode = await engine.activeMode() ?? .real
            hasPassphrase = await engine.hasPassphrase()
            isUnlocked = true
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func unlockWithBiometrics() async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            let rootKey = try keychain.unwrapRootKey(reason: "Unlock your private Vahren vault")
            try await engine.unlockWithRootKey(rootKey)
            activeMode = .real
            hasPassphrase = await engine.hasPassphrase()
            isUnlocked = true
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func enableBiometrics() async {
        errorMessage = nil
        statusMessage = nil
        do {
            let rootKey = try await engine.exportRealRootKey()
            try keychain.enableQuickUnlock(rootKey: rootKey)
            isFaceIdEnabled = true
            statusMessage = "Biometric quick-unlock enabled (hardware-gated Keychain)."
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func disableBiometrics() {
        guard hasPassphrase else {
            errorMessage = VaultEngineError.passphraseRequiredForAction.localizedDescription
            return
        }
        keychain.purgeAll()
        isFaceIdEnabled = false
        statusMessage = "Biometric quick-unlock removed. Passphrase required on next unlock."
    }

    public func lock() async {
        stopMacPresenceBridge()
        await engine.lock()
        isUnlocked = false
        activeMode = .real
        journalEntries = []
        familyEntries = []
        searchQuery = ""
        errorMessage = nil
    }

    /// Emergency Lockdown: immediately stops the Mac Presence Bridge, deletes the hardware-gated
    /// Keychain KEK (`SecItemDelete`), and locks the vault so only your memorized passphrase opens it.
    /// Refuses to wipe biometrics if no Backup Passphrase has been set yet (prevents permanent self-lockout).
    public func emergencyLockdown() async {
        guard hasPassphrase else {
            errorMessage = VaultEngineError.passphraseRequiredForAction.localizedDescription
            return
        }
        keychain.purgeAll()
        isFaceIdEnabled = false
        await lock()
        statusMessage = "Emergency Lockdown complete. Biometric key wiped."
    }

    public func changePassphrase(current: String, updated: String) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        do {
            try await engine.changePassphrase(current: current, updated: updated)
            statusMessage = "Password updated cleanly."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    public func configureTravelDecoy(realPassphrase: String, decoyPassphrase: String) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        do {
            try await engine.configureTravelDecoy(
                realPassphrase: realPassphrase,
                decoyPassphrase: decoyPassphrase
            )
            statusMessage = "Travel Decoy password saved."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    public func saveQuickEntry(
        in chamber: VaultChamber,
        title: String,
        body: String,
        tags: [String] = []
    ) async {
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedBody = body.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedTitle.isEmpty || !trimmedBody.isEmpty else { return }

        let entry = JournalEntry(
            chamber: chamber,
            title: trimmedTitle.isEmpty ? "Untitled Note" : trimmedTitle,
            body: trimmedBody,
            tags: tags
        )
        await saveEntry(entry)
    }

    public func saveEntry(_ entry: JournalEntry) async {
        errorMessage = nil
        do {
            _ = try await engine.saveEntry(entry)
            syncStatus.pendingEncryptedFrames += 1
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func deleteEntry(_ entry: JournalEntry) async {
        errorMessage = nil
        do {
            try await engine.deleteEntry(id: entry.id, in: entry.chamber)
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func reloadChambers() async {
        guard isUnlocked else { return }
        do {
            journalEntries = try await engine.listEntries(in: .myJournal)
            familyEntries = try await engine.listEntries(in: .familyFolder)
            presenceSlotCount = await engine.presenceSlotCount()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func startMacPresenceBridge(port: UInt16 = 18771) async {
        guard isUnlocked, activeMode == .real else {
            errorMessage = "Unlock your main vault before starting the Mac Presence Key."
            return
        }
        errorMessage = nil
        do {
            let boundPort = try await presenceServer.start(port: port, advertiseBonjour: true) { [weak self] in
                Task { @MainActor [weak self] in
                    await self?.refreshPresenceSlotCount()
                }
            }
            let ip = LocalPresenceServer.localWiFiIPv4Address()
            macBridgeURL = "http://\(ip):\(boundPort)"
            isMacBridgeRunning = true
            await refreshPresenceSlotCount()
        } catch {
            isMacBridgeRunning = false
            macBridgeURL = nil
            errorMessage = "Could not start local Mac Key bridge: \(error.localizedDescription)"
        }
    }

    public func stopMacPresenceBridge() {
        presenceServer.stop()
        isMacBridgeRunning = false
        macBridgeURL = nil
    }

    public func refreshPresenceSlotCount() async {
        presenceSlotCount = await engine.presenceSlotCount()
    }

    public func probeConfiguredRelay() async {
        errorMessage = nil
        isProbingRelay = true
        defer { isProbingRelay = false }
        do {
            relayHealth = try await relayClient.checkHealth(baseURL: relayURL)
        } catch {
            relayHealth = nil
            errorMessage = error.localizedDescription
        }
    }

    /// End-to-end encrypted blind-relay sync with a self-hosted `vahren-node` Home Box using
    /// byte-for-byte wire-compatible 4 KiB-padded `XChaCha20-Poly1305` `UniformSyncFrame`s.
    /// Travel Decoy vaults are structurally barred from syncing.
    public func syncWithHomeBox() async {
        guard isUnlocked, activeMode == .real else {
            errorMessage = "Unlock your main vault to sync with your Home Box."
            return
        }
        let target = relayURL.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !target.isEmpty else {
            errorMessage = "Enter your Home Box address first (e.g. http://192.168.1.50:18770)."
            return
        }
        errorMessage = nil
        statusMessage = nil
        isSyncingRelay = true
        defer { isSyncingRelay = false }

        do {
            let rootKey = try await engine.exportRealRootKey()
            let (syncKey, streamId) = try UniformSyncEnvelope.deriveInnerHearthStream(primaryRoot: rootKey)
            let streamHex = UniformSyncEnvelope.hexString(streamId)

            // 1. Pull and verify all new hash-chained frames from Home Box
            let pulledFrames = try await relayClient.pullFrames(
                baseURL: target,
                streamIdHex: streamHex,
                afterSeq: syncedInnerSeq
            )
            var expectedSeq = syncedInnerSeq + 1
            var expectedPrev = syncedInnerHeadHash
            var pulledCount = 0

            for frame in pulledFrames {
                let delta = try UniformSyncEnvelope.open(
                    frame: frame,
                    syncKey: syncKey,
                    expectedStreamId: streamId,
                    expectedSeq: expectedSeq,
                    expectedPrevHash: expectedPrev
                )
                expectedSeq += 1
                expectedPrev = frame.frameHash
                pulledCount += 1

                switch delta.op {
                case let .upsertEntry(title, body, tags, updatedAt):
                    let date = Date(timeIntervalSince1970: TimeInterval(updatedAt))
                    let merged = JournalEntry(
                        id: delta.recordId,
                        chamber: .myJournal,
                        title: title,
                        body: body,
                        tags: tags,
                        createdAt: date,
                        updatedAt: date
                    )
                    _ = try await engine.saveEntry(merged)
                    pushedEntryFingerprints[delta.recordId] = date
                case .softDelete:
                    try await engine.deleteEntry(id: delta.recordId, in: .myJournal)
                    pushedEntryFingerprints.removeValue(forKey: delta.recordId)
                }
            }
            syncedInnerSeq = expectedSeq - 1
            syncedInnerHeadHash = expectedPrev

            // 2. Push unsynced local notes as chained 4 KiB encrypted frames
            let localEntries = try await engine.listEntries(in: .myJournal)
            var pushedCount = 0
            for entry in localEntries {
                if pushedEntryFingerprints[entry.id] == entry.updatedAt {
                    continue
                }
                let nextSeq = syncedInnerSeq + 1
                let delta = SyncDeltaPayload(
                    deviceId: "vahren-ios",
                    recordId: entry.id,
                    lamportTs: nextSeq,
                    baseRevHash: nil,
                    op: .upsertEntry(
                        title: entry.title,
                        body: entry.body,
                        tags: entry.tags,
                        updatedAt: UInt64(max(0, Int64(entry.updatedAt.timeIntervalSince1970)))
                    )
                )
                let frame = try UniformSyncEnvelope.seal(
                    delta: delta,
                    syncKey: syncKey,
                    streamId: streamId,
                    seq: nextSeq,
                    prevFrameHash: syncedInnerHeadHash
                )
                _ = try await relayClient.pushFrame(baseURL: target, streamIdHex: streamHex, frame: frame)
                syncedInnerSeq = nextSeq
                syncedInnerHeadHash = frame.frameHash
                pushedEntryFingerprints[entry.id] = entry.updatedAt
                pushedCount += 1
            }

            syncStatus.lastSyncedAt = Date()
            syncStatus.pendingEncryptedFrames = 0
            relayHealth = try? await relayClient.checkHealth(baseURL: target)
            await reloadChambers()
            statusMessage = "Encrypted sync complete (pulled \(pulledCount), pushed \(pushedCount))."
        } catch {
            errorMessage = "Home Box sync failed: \(error.localizedDescription)"
        }
    }

    public func markdownExportText() -> String {
        var lines = ["# Vahren Export", ""]
        for entry in journalEntries {
            lines.append("## \(entry.title)")
            if !entry.tags.isEmpty {
                lines.append("Tags: " + entry.tags.map { "#\($0)" }.joined(separator: " "))
            }
            lines.append("Updated: \(entry.updatedAt.ISO8601Format())")
            lines.append("")
            lines.append(entry.body)
            lines.append("")
            lines.append("---")
            lines.append("")
        }
        return lines.joined(separator: "\n")
    }
}
