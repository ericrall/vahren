import Foundation

/// Abstraction over the Rust `vahren-ffi` (`libvahren_ffi.a`) encrypted SQLite + sync engine.
public protocol VaultEngineProtocol: Sendable {
    func isInitialized() async -> Bool
    func createSanctuary(passphrase: String) async throws
    func unlock(passphrase: String) async throws
    func lock() async
    func listEntries(in chamber: VaultChamber) async throws -> [JournalEntry]
    func saveEntry(_ entry: JournalEntry) async throws -> JournalEntry
}
