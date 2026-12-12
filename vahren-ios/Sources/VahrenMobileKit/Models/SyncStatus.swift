import Foundation

/// Represents zero-knowledge encrypted sync readiness between iPhone and Mac.
public struct SyncStatus: Equatable, Sendable {
    public var modeLabel: String
    public var pendingEncryptedFrames: Int
    public var lastSyncedAt: Date?
    public var zeroKnowledgeVerified: Bool

    public init(
        modeLabel: String = "Local-Only (Offline)",
        pendingEncryptedFrames: Int = 0,
        lastSyncedAt: Date? = nil,
        zeroKnowledgeVerified: Bool = true
    ) {
        self.modeLabel = modeLabel
        self.pendingEncryptedFrames = pendingEncryptedFrames
        self.lastSyncedAt = lastSyncedAt
        self.zeroKnowledgeVerified = zeroKnowledgeVerified
    }
}
