import Foundation
import Security

public enum AnimatedURError: Error, LocalizedError, Sendable {
    case emptyPayload
    case payloadTooLarge
    case invalidFrame
    case checksumMismatch
    case invalidOpticalNoteEnvelope
    case opticalNoteAuthFailed

    public var errorDescription: String? {
        switch self {
        case .emptyPayload: return "Cannot encode an empty payload into animated QR frames."
        case .payloadTooLarge: return "Payload exceeds the 2 MiB optical air-gap QR limit."
        case .invalidFrame: return "Scanned QR code is not a valid Vahren optical air-gap frame."
        case .checksumMismatch: return "Reconstructed air-gap payload failed BLAKE3 integrity verification."
        case .invalidOpticalNoteEnvelope: return "Scanned QR payload is not a valid Vahren encrypted note (VHRNNT01)."
        case .opticalNoteAuthFailed: return "Encrypted note QR did not match this vault's root key. Link devices onto the same vault first."
        }
    }
}

public enum OpticalPayloadKind: Sendable, Equatable {
    case singleNote
    case fullBackup
    case unknown

    public static func detect(_ data: Data) -> OpticalPayloadKind {
        if data.starts(with: Data("VHRNNT01".utf8)) { return .singleNote }
        if data.starts(with: Data("VHRNBK01".utf8)) { return .fullBackup }
        return .unknown
    }
}

/// Vault-root-authenticated single-note optical envelope (`VHRNNT01`) wire-compatible with
/// Rust `vahren-vault::ur_qr`. Allows instant zero-password `Mac <-> Cold Phone` single-note
/// transfers once both devices share the same 256-bit `primary_root`.
public enum OpticalNoteEnvelope {
    private static let magic = Data("VHRNNT01".utf8)
    private static let aad = Data("VAHREN-OPTICAL-NOTE-v1".utf8)

    public static func deriveKey(primaryRoot: Data) -> Data {
        Blake3.keyedHash(key: primaryRoot, data: Data("VAHREN-OPTICAL-NOTE-KEY-v1".utf8))
    }

    public static func seal(entry: JournalEntry, primaryRoot: Data) throws -> Data {
        guard primaryRoot.count == 32 else { throw AnimatedURError.opticalNoteAuthFailed }
        var nonceBytes = [UInt8](repeating: 0, count: 24)
        let st = SecRandomCopyBytes(kSecRandomDefault, 24, &nonceBytes)
        precondition(st == errSecSuccess, "CSPRNG unavailable")
        let nonce = Data(nonceBytes)
        let key = deriveKey(primaryRoot: primaryRoot)
        let plaintext = try JSONEncoder().encode(TransferredEntry(from: entry))
        let ct = try XChaCha20Poly1305Cipher.seal(
            plaintext: plaintext,
            key: key,
            nonce24: nonce,
            authenticating: aad
        )
        var out = Data(capacity: magic.count + 24 + ct.count)
        out.append(magic)
        out.append(nonce)
        out.append(ct)
        return out
    }

    public static func open(data: Data, primaryRoot: Data) throws -> JournalEntry {
        guard primaryRoot.count == 32,
              data.count > magic.count + 24 + 16,
              data.prefix(magic.count) == magic else {
            throw AnimatedURError.invalidOpticalNoteEnvelope
        }
        let nonce = data.subdata(in: magic.count..<(magic.count + 24))
        let ct = data.subdata(in: (magic.count + 24)..<data.count)
        let key = deriveKey(primaryRoot: primaryRoot)
        let plain: Data
        do {
            plain = try XChaCha20Poly1305Cipher.open(
                ciphertextWithTag: ct,
                key: key,
                nonce24: nonce,
                authenticating: aad
            )
        } catch {
            throw AnimatedURError.opticalNoteAuthFailed
        }
        guard let decoded = try? JSONDecoder().decode(TransferredEntry.self, from: plain) else {
            throw AnimatedURError.invalidOpticalNoteEnvelope
        }
        return decoded.toJournalEntry()
    }
}

/// Rateless fountain-coded animated optical QR protocol (`VUR1/...`) for zero-radio
/// (no Wi-Fi, no Bluetooth, no USB) encrypted vault transfer and backup.
/// Byte-for-byte wire-compatible with Rust `vahren-vault::ur_qr`.
public struct AnimatedUREncoder: Sendable {
    public let partCount: Int
    public let totalLength: Int
    public let blockLength: Int
    public let digestHex: String
    private let blocks: [Data]
    private var nextSeq: Int = 1

    public init(payload: Data, maxChunkBytes: Int = 160) throws {
        guard !payload.isEmpty else { throw AnimatedURError.emptyPayload }
        guard payload.count <= 2 * 1024 * 1024 else { throw AnimatedURError.payloadTooLarge }

        let chunkCap = max(32, min(maxChunkBytes, 400))
        let k = (payload.count + chunkCap - 1) / chunkCap
        let blockLen = (payload.count + k - 1) / k

        var splitBlocks: [Data] = []
        splitBlocks.reserveCapacity(k)
        for i in 0..<k {
            let start = i * blockLen
            let end = min(payload.count, start + blockLen)
            var chunk = Data()
            chunk.reserveCapacity(blockLen)
            if start < end {
                chunk.append(payload.subdata(in: start..<end))
            }
            if chunk.count < blockLen {
                chunk.append(Data(repeating: 0, count: blockLen - chunk.count))
            }
            splitBlocks.append(chunk)
        }

        let digest = Blake3.hash(payload).prefix(4)
        self.partCount = k
        self.totalLength = payload.count
        self.blockLength = blockLen
        self.digestHex = digest.map { String(format: "%02X", $0) }.joined()
        self.blocks = splitBlocks
    }

    public mutating func nextFrame() -> String {
        let seq = nextSeq
        nextSeq += 1
        return frame(forSeq: seq)
    }

    public func frame(forSeq seq: Int) -> String {
        precondition(seq >= 1)
        let indices = AnimatedURProtocol.indices(forSeq: seq, partCount: partCount, digestHex: digestHex)
        var mixed = Data(repeating: 0, count: blockLength)
        for idx in indices {
            AnimatedURProtocol.xorInPlace(&mixed, with: blocks[idx])
        }
        let encoded = AnimatedURProtocol.base32Encode(mixed)
        return "VUR1/\(seq)/\(partCount)/\(totalLength)/\(digestHex)/\(encoded)"
    }
}

public struct AnimatedURProgress: Sendable, Equatable {
    public let resolvedParts: Int
    public let totalParts: Int
    public let receivedFrames: Int
    public let isComplete: Bool

    public var fraction: Double {
        guard totalParts > 0 else { return 0 }
        return min(1.0, Double(resolvedParts) / Double(totalParts))
    }
}

/// Rateless belief-propagation peeling decoder for `VUR1/...` animated optical QR frames.
/// Recovers the complete payload even when arbitrary camera frames are missed.
public struct AnimatedURDecoder: Sendable {
    public private(set) var partCount: Int = 0
    public private(set) var totalLength: Int = 0
    public private(set) var blockLength: Int = 0
    public private(set) var digestHex: String?
    public private(set) var receivedFrames: Int = 0
    public private(set) var reconstructedPayload: Data?

    private var knownBlocks: [Int: Data] = [:]
    private var mixedEquations: [(Set<Int>, Data)] = []

    public init() {}

    public var progress: AnimatedURProgress {
        AnimatedURProgress(
            resolvedParts: knownBlocks.count,
            totalParts: partCount,
            receivedFrames: receivedFrames,
            isComplete: reconstructedPayload != nil
        )
    }

    public mutating func reset() {
        partCount = 0
        totalLength = 0
        blockLength = 0
        digestHex = nil
        receivedFrames = 0
        reconstructedPayload = nil
        knownBlocks = [:]
        mixedEquations = []
    }

    @discardableResult
    public mutating func receiveFrame(_ rawFrame: String) throws -> AnimatedURProgress {
        let trimmed = rawFrame.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
        let parts = trimmed.split(separator: "/", omittingEmptySubsequences: false)
        guard parts.count == 6, parts[0] == "VUR1",
              let seq = Int(parts[1]), seq >= 1,
              let k = Int(parts[2]), k >= 1, k <= 20_000,
              let totalLen = Int(parts[3]), totalLen >= 1, totalLen <= 2 * 1024 * 1024 else {
            throw AnimatedURError.invalidFrame
        }
        let dHex = String(parts[4])
        guard dHex.count == 8, dHex.allSatisfy({ $0.isHexDigit }) else {
            throw AnimatedURError.invalidFrame
        }
        guard let chunkData = AnimatedURProtocol.base32Decode(String(parts[5])) else {
            throw AnimatedURError.invalidFrame
        }
        let expectedBlockLen = (totalLen + k - 1) / k
        guard chunkData.count == expectedBlockLen else {
            throw AnimatedURError.invalidFrame
        }

        // If a brand-new session stream starts, reset cleanly
        if let existingDigest = digestHex,
           (existingDigest != dHex || partCount != k || totalLength != totalLen) {
            reset()
        }
        if digestHex == nil {
            partCount = k
            totalLength = totalLen
            blockLength = expectedBlockLen
            digestHex = dHex
        }

        if reconstructedPayload != nil {
            return progress
        }

        receivedFrames += 1
        var indices = Set(AnimatedURProtocol.indices(forSeq: seq, partCount: k, digestHex: dHex))
        var data = chunkData

        // Reduce against already-resolved blocks
        for idx in Array(indices) {
            if let resolved = knownBlocks[idx] {
                AnimatedURProtocol.xorInPlace(&data, with: resolved)
                indices.remove(idx)
            }
        }

        if indices.count == 1, let singleIdx = indices.first {
            resolveBlock(index: singleIdx, data: data)
        } else if indices.count > 1 {
            if !mixedEquations.contains(where: { $0.0 == indices }) {
                mixedEquations.append((indices, data))
            }
        }

        if knownBlocks.count == partCount {
            var full = Data(capacity: partCount * blockLength)
            for i in 0..<partCount {
                guard let block = knownBlocks[i] else { return progress }
                full.append(block)
            }
            let payload = full.prefix(totalLength)
            let actualHex = Blake3.hash(payload).prefix(4).map { String(format: "%02X", $0) }.joined()
            guard actualHex == dHex else {
                reset()
                throw AnimatedURError.checksumMismatch
            }
            reconstructedPayload = Data(payload)
        }

        return progress
    }

    private mutating func resolveBlock(index: Int, data: Data) {
        var queue: [(Int, Data)] = [(index, data)]
        while !queue.isEmpty {
            let (idx, blockData) = queue.removeFirst()
            if knownBlocks[idx] != nil { continue }
            knownBlocks[idx] = blockData

            var remaining: [(Set<Int>, Data)] = []
            for (var eqSet, var eqData) in mixedEquations {
                if eqSet.remove(idx) != nil {
                    AnimatedURProtocol.xorInPlace(&eqData, with: blockData)
                }
                if eqSet.count == 1, let newlySolved = eqSet.first {
                    queue.append((newlySolved, eqData))
                } else if eqSet.count > 1 {
                    remaining.append((eqSet, eqData))
                }
            }
            mixedEquations = remaining
        }
    }
}

public enum AnimatedURProtocol {
    private static let base32Alphabet = Array("ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".utf8)

    public static func indices(forSeq seq: Int, partCount k: Int, digestHex: String) -> [Int] {
        if seq <= k {
            return [seq - 1]
        }
        if k == 1 { return [0] }
        if k == 2 { return [0, 1] }

        let seedInput = "VAHREN-VUR1-MIX|\(digestHex.uppercased())|\(seq)|\(k)"
        let seed = Array(Blake3.hash(Data(seedInput.utf8)))
        let maxExtra = min(3, k - 1)
        let degree = 2 + Int(seed[0]) % maxExtra

        var chosen = Set<Int>()
        var cursor = 1
        while chosen.count < degree {
            let hi = UInt16(seed[cursor % seed.count])
            let lo = UInt16(seed[(cursor + 1) % seed.count])
            cursor += 2
            var candidate = Int(((hi << 8) | lo)) % k
            while chosen.contains(candidate) {
                candidate = (candidate + 1) % k
            }
            chosen.insert(candidate)
        }
        return chosen.sorted()
    }

    public static func xorInPlace(_ lhs: inout Data, with rhs: Data) {
        let count = min(lhs.count, rhs.count)
        lhs.withUnsafeMutableBytes { lPtr in
            rhs.withUnsafeBytes { rPtr in
                let lb = lPtr.bindMemory(to: UInt8.self)
                let rb = rPtr.bindMemory(to: UInt8.self)
                for i in 0..<count {
                    lb[i] ^= rb[i]
                }
            }
        }
    }

    public static func base32Encode(_ data: Data) -> String {
        var out = [UInt8]()
        out.reserveCapacity((data.count * 8 + 4) / 5)
        var buffer: UInt32 = 0
        var bitsLeft = 0
        for byte in data {
            buffer = (buffer << 8) | UInt32(byte)
            bitsLeft += 8
            while bitsLeft >= 5 {
                bitsLeft -= 5
                let idx = Int((buffer >> bitsLeft) & 0x1F)
                out.append(base32Alphabet[idx])
            }
        }
        if bitsLeft > 0 {
            let idx = Int((buffer << (5 - bitsLeft)) & 0x1F)
            out.append(base32Alphabet[idx])
        }
        return String(decoding: out, as: UTF8.self)
    }

    public static func base32Decode(_ text: String) -> Data? {
        var out = Data()
        out.reserveCapacity((text.count * 5) / 8)
        var buffer: UInt32 = 0
        var bitsLeft = 0
        for ch in text.utf8 {
            let val: UInt32
            if ch >= 65 && ch <= 90 { // A-Z
                val = UInt32(ch - 65)
            } else if ch >= 50 && ch <= 55 { // 2-7
                val = UInt32(ch - 50 + 26)
            } else {
                return nil
            }
            buffer = (buffer << 5) | val
            bitsLeft += 5
            if bitsLeft >= 8 {
                bitsLeft -= 8
                out.append(UInt8((buffer >> bitsLeft) & 0xFF))
            }
        }
        return out
    }
}
