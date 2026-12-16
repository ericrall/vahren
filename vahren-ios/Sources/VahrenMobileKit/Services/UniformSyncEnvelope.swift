import Foundation
import Security

/// Wire-compatible `vahren_sync::envelope::SyncDelta` JSON payload shared between macOS and iOS.
public struct SyncDeltaPayload: Codable, Sendable, Equatable {
    public let deviceId: String
    public let recordId: String
    public let lamportTs: UInt64
    public let baseRevHash: String?
    public let op: SyncDeltaOp

    enum CodingKeys: String, CodingKey {
        case deviceId = "device_id"
        case recordId = "record_id"
        case lamportTs = "lamport_ts"
        case baseRevHash = "base_rev_hash"
        case op
    }

    public init(
        deviceId: String,
        recordId: String,
        lamportTs: UInt64,
        baseRevHash: String? = nil,
        op: SyncDeltaOp
    ) {
        self.deviceId = deviceId
        self.recordId = recordId
        self.lamportTs = lamportTs
        self.baseRevHash = baseRevHash
        self.op = op
    }
}

public enum SyncDeltaOp: Codable, Sendable, Equatable {
    case upsertEntry(title: String, body: String, tags: [String], updatedAt: UInt64)
    case softDelete(deletedAt: UInt64)

    private enum CodingKeys: String, CodingKey {
        case kind
        case title
        case body
        case tags
        case updatedAt = "updated_at"
        case deletedAt = "deleted_at"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try c.decode(String.self, forKey: .kind)
        switch kind {
        case "upsert_entry":
            self = .upsertEntry(
                title: try c.decode(String.self, forKey: .title),
                body: try c.decode(String.self, forKey: .body),
                tags: try c.decode([String].self, forKey: .tags),
                updatedAt: try c.decode(UInt64.self, forKey: .updatedAt)
            )
        case "soft_delete":
            self = .softDelete(deletedAt: try c.decode(UInt64.self, forKey: .deletedAt))
        default:
            throw DecodingError.dataCorruptedError(
                forKey: .kind,
                in: c,
                debugDescription: "Unknown SyncDeltaOp kind: \(kind)"
            )
        }
    }

    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        switch self {
        case let .upsertEntry(title, body, tags, updatedAt):
            try c.encode("upsert_entry", forKey: .kind)
            try c.encode(title, forKey: .title)
            try c.encode(body, forKey: .body)
            try c.encode(tags, forKey: .tags)
            try c.encode(updatedAt, forKey: .updatedAt)
        case let .softDelete(deletedAt):
            try c.encode("soft_delete", forKey: .kind)
            try c.encode(deletedAt, forKey: .deletedAt)
        }
    }
}

public enum UniformSyncError: Error, LocalizedError, Sendable {
    case invalidChainLink(expectedSeq: UInt64, gotSeq: UInt64)
    case parentHashMismatch
    case frameHashMismatch
    case invalidPadding
    case invalidKeyLength

    public var errorDescription: String? {
        switch self {
        case let .invalidChainLink(e, g):
            return "Sync stream sequence mismatch (expected \(e), got \(g))."
        case .parentHashMismatch:
            return "Sync stream parent hash mismatch (possible relay tampering)."
        case .frameHashMismatch:
            return "Sync frame BLAKE3 hash verification failed."
        case .invalidPadding:
            return "Corrupt 4 KiB sync frame padding."
        case .invalidKeyLength:
            return "Sync root key must be exactly 32 bytes."
        }
    }
}

/// Byte-for-byte wire-compatible implementation of Rust `vahren_sync::envelope::UniformSyncFrame`:
/// - 4 KiB bucket-padded `[u32 BE len][JSON][CSPRNG pad]`
/// - `XChaCha20-Poly1305` AEAD with AAD `"vahren-sync-frame-v1" || stream_id || seq_be64 || prev_frame_hash`
/// - Hash-chained BLAKE3 `"VAHREN-SYNC-HASH-v1|" || stream_id || seq_be64 || prev_frame_hash || nonce || ciphertext`
public enum UniformSyncEnvelope {
    public static let bucketSize = 4096
    public static let genesisChainHash = [UInt8](repeating: 0, count: 32)

    public static func deriveInnerHearthStream(primaryRoot: Data) throws -> (syncKey: Data, streamId: Data) {
        guard primaryRoot.count == 32 else { throw UniformSyncError.invalidKeyLength }
        let key = Blake3.keyedHash(key: primaryRoot, data: Data("VAHREN-SYNC-KEY-v1|inner-hearth".utf8))
        let sid = Blake3.keyedHash(key: primaryRoot, data: Data("VAHREN-SYNC-STREAM-v1|inner-hearth".utf8))
        return (key, sid)
    }

    public static func deriveFamilyEstateStream(estateRoot: Data) throws -> (syncKey: Data, streamId: Data) {
        guard estateRoot.count == 32 else { throw UniformSyncError.invalidKeyLength }
        let key = Blake3.keyedHash(key: estateRoot, data: Data("VAHREN-SYNC-KEY-v1|family-estate".utf8))
        let sid = Blake3.keyedHash(key: estateRoot, data: Data("VAHREN-SYNC-STREAM-v1|family-estate".utf8))
        return (key, sid)
    }

    public static func hexString(_ bytes: Data) -> String {
        bytes.map { String(format: "%02x", $0) }.joined()
    }

    public static func seal(
        delta: SyncDeltaPayload,
        syncKey: Data,
        streamId: Data,
        seq: UInt64,
        prevFrameHash: [UInt8]
    ) throws -> OpaqueSyncFramePayload {
        guard seq >= 1 else {
            throw UniformSyncError.invalidChainLink(expectedSeq: 1, gotSeq: 0)
        }
        guard syncKey.count == 32, streamId.count == 32, prevFrameHash.count == 32 else {
            throw UniformSyncError.invalidKeyLength
        }
        let jsonData = ICloudDriveFolderSync.canonicalRustSyncDeltaJSON(delta)
        let padded = padBucket(jsonData, bucketSize: bucketSize)
        var nonce = [UInt8](repeating: 0, count: 24)
        let status = SecRandomCopyBytes(kSecRandomDefault, nonce.count, &nonce)
        precondition(status == errSecSuccess, "CSPRNG unavailable")
        let nonceData = Data(nonce)

        let aad = buildAAD(streamId: streamId, seq: seq, prevFrameHash: Data(prevFrameHash))
        let ciphertext = try XChaCha20Poly1305Cipher.seal(
            plaintext: padded,
            key: syncKey,
            nonce24: nonceData,
            authenticating: aad
        )
        let frameHash = computeFrameHash(
            streamId: streamId,
            seq: seq,
            prevFrameHash: Data(prevFrameHash),
            nonce: nonceData,
            ciphertext: ciphertext
        )
        return OpaqueSyncFramePayload(
            streamId: Array(streamId),
            seq: seq,
            prevFrameHash: prevFrameHash,
            nonce: nonce,
            ciphertext: Array(ciphertext),
            frameHash: Array(frameHash)
        )
    }

    public static func open(
        frame: OpaqueSyncFramePayload,
        syncKey: Data,
        expectedStreamId: Data,
        expectedSeq: UInt64,
        expectedPrevHash: [UInt8]
    ) throws -> SyncDeltaPayload {
        guard Data(frame.streamId) == expectedStreamId, frame.seq == expectedSeq else {
            throw UniformSyncError.invalidChainLink(expectedSeq: expectedSeq, gotSeq: frame.seq)
        }
        guard frame.prevFrameHash == expectedPrevHash else {
            throw UniformSyncError.parentHashMismatch
        }
        let recomputed = computeFrameHash(
            streamId: Data(frame.streamId),
            seq: frame.seq,
            prevFrameHash: Data(frame.prevFrameHash),
            nonce: Data(frame.nonce),
            ciphertext: Data(frame.ciphertext)
        )
        guard Array(recomputed) == frame.frameHash else {
            throw UniformSyncError.frameHashMismatch
        }
        let aad = buildAAD(
            streamId: Data(frame.streamId),
            seq: frame.seq,
            prevFrameHash: Data(frame.prevFrameHash)
        )
        let padded = try XChaCha20Poly1305Cipher.open(
            ciphertextWithTag: Data(frame.ciphertext),
            key: syncKey,
            nonce24: Data(frame.nonce),
            authenticating: aad
        )
        let unpadded = try unpadBucket(padded)
        return try JSONDecoder().decode(SyncDeltaPayload.self, from: unpadded)
    }

    private static func buildAAD(streamId: Data, seq: UInt64, prevFrameHash: Data) -> Data {
        var aad = Data("vahren-sync-frame-v1".utf8)
        aad.append(streamId)
        var seqBE = seq.bigEndian
        withUnsafeBytes(of: &seqBE) { aad.append(contentsOf: $0) }
        aad.append(prevFrameHash)
        return aad
    }

    private static func computeFrameHash(
        streamId: Data,
        seq: UInt64,
        prevFrameHash: Data,
        nonce: Data,
        ciphertext: Data
    ) -> Data {
        var input = Data("VAHREN-SYNC-HASH-v1|".utf8)
        input.append(streamId)
        var seqBE = seq.bigEndian
        withUnsafeBytes(of: &seqBE) { input.append(contentsOf: $0) }
        input.append(prevFrameHash)
        input.append(nonce)
        input.append(ciphertext)
        return Blake3.hash(input)
    }

    private static func padBucket(_ plaintext: Data, bucketSize: Int) -> Data {
        let rawLen = 4 + plaintext.count
        let paddedLen = ((rawLen + bucketSize - 1) / bucketSize) * bucketSize
        var out = Data(capacity: paddedLen)
        var lenBE = UInt32(plaintext.count).bigEndian
        withUnsafeBytes(of: &lenBE) { out.append(contentsOf: $0) }
        out.append(plaintext)
        let padCount = paddedLen - rawLen
        if padCount > 0 {
            var pad = [UInt8](repeating: 0, count: padCount)
            let status = SecRandomCopyBytes(kSecRandomDefault, padCount, &pad)
            precondition(status == errSecSuccess, "CSPRNG unavailable")
            out.append(contentsOf: pad)
        }
        return out
    }

    private static func unpadBucket(_ padded: Data) throws -> Data {
        guard padded.count >= 4 else { throw UniformSyncError.invalidPadding }
        let len = (UInt32(padded[padded.startIndex]) << 24)
            | (UInt32(padded[padded.startIndex + 1]) << 16)
            | (UInt32(padded[padded.startIndex + 2]) << 8)
            | UInt32(padded[padded.startIndex + 3])
        let end = 4 + Int(len)
        guard end <= padded.count else { throw UniformSyncError.invalidPadding }
        return padded.subdata(in: 4..<end)
    }
}
