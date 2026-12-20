import Foundation

/// Encrypted local sync metadata persisted strictly inside the iOS Real vault payload
/// (never stored in plaintext UserDefaults and never accessible in Travel Decoy mode).
public struct ICloudVaultSyncConfig: Codable, Sendable, Equatable {
    public var enabled: Bool
    public var lastSyncUTC: String?
    public var deviceCursors: [String: ICloudFolderPeerCursor]
    public var backupKeyMode: CloudBackupKeyMode?
    public var backupKeyId: String?
    public var backupKeyFingerprint: String?
    public var trashedEntryIds: [String: UInt64]

    public init(
        enabled: Bool = false,
        lastSyncUTC: String? = nil,
        deviceCursors: [String: ICloudFolderPeerCursor] = [:],
        backupKeyMode: CloudBackupKeyMode? = nil,
        backupKeyId: String? = nil,
        backupKeyFingerprint: String? = nil,
        trashedEntryIds: [String: UInt64] = [:]
    ) {
        self.enabled = enabled
        self.lastSyncUTC = lastSyncUTC
        self.deviceCursors = deviceCursors
        self.backupKeyMode = backupKeyMode
        self.backupKeyId = backupKeyId
        self.backupKeyFingerprint = backupKeyFingerprint
        self.trashedEntryIds = trashedEntryIds
    }
}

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
    func importVaultWithRoots(
        primaryRoot: Data,
        secondaryRoot: Data,
        entries: [JournalEntry],
        relayURL: String?,
        passphrase: String?
    ) async throws
    func getRelayURL() async -> String?
    func setRelayURL(_ url: String?) async throws
    func unlock(passphrase: String) async throws
    func unlockWithRootKey(_ rootKey: Data) async throws
    func exportRealRootKey() async throws -> Data
    func exportRealSecondaryRootKey() async throws -> Data
    func getICloudSyncConfig() async -> ICloudVaultSyncConfig
    func saveICloudSyncConfig(_ config: ICloudVaultSyncConfig) async throws
    func changePassphrase(current: String, updated: String) async throws
    func configureTravelDecoy(realPassphrase: String, decoyPassphrase: String) async throws
    func lock() async
    func listEntries(in chamber: VaultChamber) async throws -> [JournalEntry]
    func saveEntry(_ entry: JournalEntry) async throws -> JournalEntry
    func saveSyncedEntry(_ entry: JournalEntry) async throws
    func deleteEntry(id: String, in chamber: VaultChamber) async throws
    func deleteSyncedEntry(id: String, in chamber: VaultChamber) async throws
    func putPresenceSlot(slotHex: String, tokenBlob: Data) async throws
    func getPresenceSlot(slotHex: String) async throws -> Data?
    func deletePresenceSlot(slotHex: String) async throws -> Bool
    func presenceSlotCount() async -> Int
    func getPairingAuthKey() async -> Data?
    func setPairingAuthKey(_ key: Data?) async throws
    func currentCompanionId() async -> String?
    func setCompanionId(_ id: String) async throws
    func getOrCreateCompanionId() async throws -> String
}
