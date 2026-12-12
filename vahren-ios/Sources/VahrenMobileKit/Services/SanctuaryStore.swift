import Foundation
import Observation

/// Observable MainActor state coordinator powering the Vahren iOS / iPadOS Companion App.
@Observable
@MainActor
public final class SanctuaryStore {
    public private(set) var isInitialized = false
    public private(set) var isUnlocked = false
    public private(set) var journalEntries: [JournalEntry] = []
    public private(set) var familyEntries: [JournalEntry] = []
    public private(set) var syncStatus = SyncStatus()
    public var relayURL = ""
    public private(set) var relayHealth: RelayHealthPayload?
    public private(set) var isProbingRelay = false
    public var errorMessage: String?

    private let engine: any VaultEngineProtocol
    private let relayClient: RelaySyncClient

    public init(
        engine: any VaultEngineProtocol = InMemoryVaultEngine(),
        relayClient: RelaySyncClient = RelaySyncClient()
    ) {
        self.engine = engine
        self.relayClient = relayClient
    }

    public func refreshInitialization() async {
        isInitialized = await engine.isInitialized()
    }

    public func createSanctuary(passphrase: String) async {
        errorMessage = nil
        do {
            try await engine.createSanctuary(passphrase: passphrase)
            isInitialized = true
            isUnlocked = true
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func unlock(passphrase: String) async {
        errorMessage = nil
        do {
            try await engine.unlock(passphrase: passphrase)
            isUnlocked = true
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func lock() async {
        await engine.lock()
        isUnlocked = false
        journalEntries = []
        familyEntries = []
        errorMessage = nil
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
            title: trimmedTitle.isEmpty ? "Quick Note" : trimmedTitle,
            body: trimmedBody,
            tags: tags
        )
        do {
            _ = try await engine.saveEntry(entry)
            syncStatus.pendingEncryptedFrames += 1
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
        } catch {
            errorMessage = error.localizedDescription
        }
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
}
