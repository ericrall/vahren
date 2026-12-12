import Foundation

/// Decrypted journal or family entry held strictly in volatile memory while unlocked.
public struct JournalEntry: Identifiable, Equatable, Hashable, Sendable {
    public let id: String
    public let chamber: VaultChamber
    public var title: String
    public var body: String
    public var tags: [String]
    public let createdAt: Date
    public var updatedAt: Date

    public init(
        id: String = UUID().uuidString,
        chamber: VaultChamber,
        title: String,
        body: String,
        tags: [String] = [],
        createdAt: Date = Date(),
        updatedAt: Date = Date()
    ) {
        self.id = id
        self.chamber = chamber
        self.title = title
        self.body = body
        self.tags = tags
        self.createdAt = createdAt
        self.updatedAt = updatedAt
    }
}
