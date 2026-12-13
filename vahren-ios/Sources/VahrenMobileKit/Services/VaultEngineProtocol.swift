import Foundation

/// Protocol for persistent or in-memory encrypted vault engines on iOS.
public protocol VaultEngineProtocol: Sendable {
    func isInitialized() async -> Bool
    func hasPassphrase() async -> Bool
    func activeMode() async -> VaultMode?
    func createSanctuary(passphrase: String) async throws
    func createSanctuaryWithRandomRoot() async throws -> Data
    func rollbackFailedCreation() async
    func setInitialPassphrase(_ updated: String) async throws
    func importVault(rootKey: Data, entries: [JournalEntry], relayURL: String?, passphrase: String?) async throws
    func getRelayURL() async -> String?
    func setRelayURL(_ url: String?) async throws
    func unlock(passphrase: String) async throws
    func unlockWithRootKey(_ rootKey: Data) async throws
    func exportRealRootKey() async throws -> Data
    func changePassphrase(current: String, updated: String) async throws
    func configureTravelDecoy(realPassphrase: String, decoyPassphrase: String) async throws
    func lock() async
    func listEntries(in chamber: VaultChamber) async throws -> [JournalEntry]
    func saveEntry(_ entry: JournalEntry) async throws -> JournalEntry
    func deleteEntry(id: String, in chamber: VaultChamber) async throws
    func putPresenceSlot(slotHex: String, tokenBlob: Data) async throws
    func getPresenceSlot(slotHex: String) async throws -> Data?
    func deletePresenceSlot(slotHex: String) async throws -> Bool
    func presenceSlotCount() async -> Int
}
