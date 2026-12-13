import Foundation
import Observation

/// Observable MainActor coordinator powering the Vahren iOS app (encrypted vault, Face ID KEK,
/// Travel Decoy, and zero-dongle Mac Presence Bridge).
@Observable
@MainActor
public final class SanctuaryStore {
    public private(set) var isInitialized = false
    public private(set) var isUnlocked = false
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
        isFaceIdEnabled = keychain.isEnabled()
    }

    public func createSanctuary(passphrase: String) async {
        errorMessage = nil
        statusMessage = nil
        do {
            try await engine.createSanctuary(passphrase: passphrase)
            isInitialized = true
            isUnlocked = true
            activeMode = .real
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func unlock(passphrase: String) async {
        errorMessage = nil
        statusMessage = nil
        do {
            try await engine.unlock(passphrase: passphrase)
            activeMode = await engine.activeMode() ?? .real
            isUnlocked = true
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func unlockWithBiometrics() async {
        errorMessage = nil
        statusMessage = nil
        do {
            let rootKey = try keychain.unwrapRootKey(reason: "Unlock your private Vahren vault")
            try await engine.unlockWithRootKey(rootKey)
            activeMode = .real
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
        keychain.purgeAll()
        isFaceIdEnabled = false
        statusMessage = "Biometric quick-unlock removed. Password required on next unlock."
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
    /// Keychain KEK (`SecItemDelete`), and locks the vault so only your memorized password opens it.
    public func emergencyLockdown() async {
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
