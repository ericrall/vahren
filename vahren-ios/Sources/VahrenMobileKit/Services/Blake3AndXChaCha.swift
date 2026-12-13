import CryptoKit
import Foundation

/// Pure-Swift, zero-unsafe implementation of BLAKE3 (standard and keyed 32-byte modes)
/// matching the official BLAKE3 reference specification for full cross-platform wire
/// compatibility with Rust `vahren-sync` and `vahren-relay`.
public enum Blake3 {
    private static let iv: [UInt32] = [
        0x6A09_E667, 0xBB67_AE85, 0x3C6E_F372, 0xA54F_F53A,
        0x510E_527F, 0x9B05_688C, 0x1F83_D9AB, 0x5BE0_CD19,
    ]
    private static let msgPermutation: [Int] = [
        2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8,
    ]

    private static let blockLen = 64
    private static let chunkLen = 1024

    private static let chunkStart: UInt32 = 1 << 0
    private static let chunkEnd: UInt32 = 1 << 1
    private static let parentFlag: UInt32 = 1 << 2
    private static let rootFlag: UInt32 = 1 << 3
    private static let keyedHashFlag: UInt32 = 1 << 4

    public static func hash(_ input: Data) -> Data {
        var hasher = Hasher(keyWords: iv, flags: 0)
        hasher.update(input)
        return hasher.finalize()
    }

    public static func keyedHash(key: Data, data: Data) -> Data {
        precondition(key.count == 32, "BLAKE3 keyedHash requires a 32-byte key")
        let keyWords = wordsFromLittleEndianBytes(Array(key))
        var hasher = Hasher(keyWords: keyWords, flags: keyedHashFlag)
        hasher.update(data)
        return hasher.finalize()
    }

    private struct Output {
        let inputChainingValue: [UInt32]
        let blockWords: [UInt32]
        let counter: UInt64
        let blockLen: UInt32
        let flags: UInt32

        func chainingValue() -> [UInt32] {
            Array(compress(
                chainingValue: inputChainingValue,
                blockWords: blockWords,
                counter: counter,
                blockLen: blockLen,
                flags: flags
            )[0..<8])
        }

        func rootOutputBytes32() -> Data {
            let words = compress(
                chainingValue: inputChainingValue,
                blockWords: blockWords,
                counter: 0,
                blockLen: blockLen,
                flags: flags | rootFlag
            )
            var out = Data(capacity: 32)
            for i in 0..<8 {
                var le = words[i].littleEndian
                withUnsafeBytes(of: &le) { out.append(contentsOf: $0) }
            }
            return out
        }
    }

    private struct ChunkState {
        var chainingValue: [UInt32]
        var chunkCounter: UInt64
        var block: [UInt8] = Array(repeating: 0, count: 64)
        var blockLen: Int = 0
        var blocksCompressed: UInt8 = 0
        let flags: UInt32

        init(keyWords: [UInt32], chunkCounter: UInt64, flags: UInt32) {
            self.chainingValue = keyWords
            self.chunkCounter = chunkCounter
            self.flags = flags
        }

        var len: Int {
            Int(blocksCompressed) * Blake3.blockLen + blockLen
        }

        mutating func update(_ bytes: ArraySlice<UInt8>) {
            var slice = bytes
            while !slice.isEmpty {
                if blockLen == Blake3.blockLen {
                    let blockWords = wordsFromLittleEndianBytes(block)
                    let startFlag: UInt32 = blocksCompressed == 0 ? Blake3.chunkStart : 0
                    chainingValue = Array(compress(
                        chainingValue: chainingValue,
                        blockWords: blockWords,
                        counter: chunkCounter,
                        blockLen: UInt32(Blake3.blockLen),
                        flags: flags | startFlag
                    )[0..<8])
                    blocksCompressed += 1
                    block = Array(repeating: 0, count: 64)
                    blockLen = 0
                }
                let want = Blake3.blockLen - blockLen
                let take = min(want, slice.count)
                for i in 0..<take {
                    block[blockLen + i] = slice[slice.startIndex + i]
                }
                blockLen += take
                slice = slice.dropFirst(take)
            }
        }

        func output() -> Output {
            let blockWords = wordsFromLittleEndianBytes(block)
            let startFlag: UInt32 = blocksCompressed == 0 ? Blake3.chunkStart : 0
            return Output(
                inputChainingValue: chainingValue,
                blockWords: blockWords,
                counter: chunkCounter,
                blockLen: UInt32(blockLen),
                flags: flags | startFlag | Blake3.chunkEnd
            )
        }
    }

    private struct Hasher {
        var chunkState: ChunkState
        let keyWords: [UInt32]
        var cvStack: [[UInt32]] = []
        let flags: UInt32

        init(keyWords: [UInt32], flags: UInt32) {
            self.chunkState = ChunkState(keyWords: keyWords, chunkCounter: 0, flags: flags)
            self.keyWords = keyWords
            self.flags = flags
        }

        mutating func addChunkChainingValue(_ newCV: [UInt32], totalChunks: UInt64) {
            var cv = newCV
            var chunks = totalChunks
            while (chunks & 1) == 0 {
                let left = cvStack.removeLast()
                cv = parentOutput(leftChildCV: left, rightChildCV: cv).chainingValue()
                chunks >>= 1
            }
            cvStack.append(cv)
        }

        mutating func update(_ data: Data) {
            let bytes = Array(data)
            var slice = bytes[...]
            while !slice.isEmpty {
                if chunkState.len == Blake3.chunkLen {
                    let chunkCV = chunkState.output().chainingValue()
                    let totalChunks = chunkState.chunkCounter + 1
                    addChunkChainingValue(chunkCV, totalChunks: totalChunks)
                    chunkState = ChunkState(keyWords: keyWords, chunkCounter: totalChunks, flags: flags)
                }
                let want = Blake3.chunkLen - chunkState.len
                let take = min(want, slice.count)
                chunkState.update(slice.prefix(take))
                slice = slice.dropFirst(take)
            }
        }

        func parentOutput(leftChildCV: [UInt32], rightChildCV: [UInt32]) -> Output {
            Output(
                inputChainingValue: keyWords,
                blockWords: leftChildCV + rightChildCV,
                counter: 0,
                blockLen: UInt32(Blake3.blockLen),
                flags: Blake3.parentFlag | flags
            )
        }

        func finalize() -> Data {
            var output = chunkState.output()
            var parentNodesRemaining = cvStack.count
            while parentNodesRemaining > 0 {
                parentNodesRemaining -= 1
                output = parentOutput(
                    leftChildCV: cvStack[parentNodesRemaining],
                    rightChildCV: output.chainingValue()
                )
            }
            return output.rootOutputBytes32()
        }
    }

    @inline(__always)
    private static func rotr32(_ x: UInt32, _ n: UInt32) -> UInt32 {
        (x >> n) | (x << (32 - n))
    }

    @inline(__always)
    private static func g(
        _ state: inout [UInt32],
        _ a: Int,
        _ b: Int,
        _ c: Int,
        _ d: Int,
        _ mx: UInt32,
        _ my: UInt32
    ) {
        state[a] = state[a] &+ state[b] &+ mx
        state[d] = rotr32(state[d] ^ state[a], 16)
        state[c] = state[c] &+ state[d]
        state[b] = rotr32(state[b] ^ state[c], 12)
        state[a] = state[a] &+ state[b] &+ my
        state[d] = rotr32(state[d] ^ state[a], 8)
        state[c] = state[c] &+ state[d]
        state[b] = rotr32(state[b] ^ state[c], 7)
    }

    private static func round(_ state: inout [UInt32], _ m: [UInt32]) {
        g(&state, 0, 4, 8, 12, m[0], m[1])
        g(&state, 1, 5, 9, 13, m[2], m[3])
        g(&state, 2, 6, 10, 14, m[4], m[5])
        g(&state, 3, 7, 11, 15, m[6], m[7])
        g(&state, 0, 5, 10, 15, m[8], m[9])
        g(&state, 1, 6, 11, 12, m[10], m[11])
        g(&state, 2, 7, 8, 13, m[12], m[13])
        g(&state, 3, 4, 9, 14, m[14], m[15])
    }

    private static func compress(
        chainingValue: [UInt32],
        blockWords: [UInt32],
        counter: UInt64,
        blockLen: UInt32,
        flags: UInt32
    ) -> [UInt32] {
        var state: [UInt32] = [
            chainingValue[0], chainingValue[1], chainingValue[2], chainingValue[3],
            chainingValue[4], chainingValue[5], chainingValue[6], chainingValue[7],
            iv[0], iv[1], iv[2], iv[3],
            UInt32(truncatingIfNeeded: counter),
            UInt32(truncatingIfNeeded: counter >> 32),
            blockLen,
            flags,
        ]
        var block = blockWords
        for r in 0..<7 {
            round(&state, block)
            if r < 6 {
                var permuted = Array(repeating: UInt32(0), count: 16)
                for i in 0..<16 {
                    permuted[i] = block[msgPermutation[i]]
                }
                block = permuted
            }
        }
        for i in 0..<8 {
            state[i] ^= state[i + 8]
            state[i + 8] ^= chainingValue[i]
        }
        return state
    }

    private static func wordsFromLittleEndianBytes(_ bytes: [UInt8]) -> [UInt32] {
        var words = [UInt32]()
        words.reserveCapacity(bytes.count / 4)
        var i = 0
        while i + 3 < bytes.count {
            let w = UInt32(bytes[i])
                | (UInt32(bytes[i + 1]) << 8)
                | (UInt32(bytes[i + 2]) << 16)
                | (UInt32(bytes[i + 3]) << 24)
            words.append(w)
            i += 4
        }
        return words
    }
}

/// RFC draft-irtf-cfrg-xchacha `XChaCha20-Poly1305` built on `HChaCha20` + Apple `CryptoKit` `ChaChaPoly`.
/// Matches Rust `chacha20poly1305::XChaCha20Poly1305` byte-for-byte.
public enum XChaCha20Poly1305Cipher {
    public enum CipherError: Error, LocalizedError, Sendable {
        case invalidKeyOrNonce
        case invalidCiphertext
        case authenticationFailed

        public var errorDescription: String? {
            switch self {
            case .invalidKeyOrNonce: return "XChaCha20-Poly1305 requires a 32-byte key and 24-byte nonce."
            case .invalidCiphertext: return "Ciphertext too short to hold a 16-byte Poly1305 tag."
            case .authenticationFailed: return "XChaCha20-Poly1305 authentication failed."
            }
        }
    }

    /// Computes the 32-byte HChaCha20 subkey from a 32-byte key and 16-byte input nonce prefix.
    public static func hchacha20(key: Data, nonce16: Data) throws -> Data {
        guard key.count == 32, nonce16.count == 16 else {
            throw CipherError.invalidKeyOrNonce
        }
        let k = Array(key)
        let n = Array(nonce16)
        func le32(_ arr: [UInt8], _ off: Int) -> UInt32 {
            UInt32(arr[off])
                | (UInt32(arr[off + 1]) << 8)
                | (UInt32(arr[off + 2]) << 16)
                | (UInt32(arr[off + 3]) << 24)
        }
        var s: [UInt32] = [
            0x6170_7865, 0x3320_646E, 0x7962_2D32, 0x6B20_6574,
            le32(k, 0), le32(k, 4), le32(k, 8), le32(k, 12),
            le32(k, 16), le32(k, 20), le32(k, 24), le32(k, 28),
            le32(n, 0), le32(n, 4), le32(n, 8), le32(n, 12),
        ]
        @inline(__always)
        func rotl(_ v: UInt32, _ c: UInt32) -> UInt32 { (v << c) | (v >> (32 - c)) }
        @inline(__always)
        func qr(_ a: Int, _ b: Int, _ c: Int, _ d: Int) {
            s[a] = s[a] &+ s[b]; s[d] = rotl(s[d] ^ s[a], 16)
            s[c] = s[c] &+ s[d]; s[b] = rotl(s[b] ^ s[c], 12)
            s[a] = s[a] &+ s[b]; s[d] = rotl(s[d] ^ s[a], 8)
            s[c] = s[c] &+ s[d]; s[b] = rotl(s[b] ^ s[c], 7)
        }
        for _ in 0..<10 {
            qr(0, 4, 8, 12); qr(1, 5, 9, 13); qr(2, 6, 10, 14); qr(3, 7, 11, 15)
            qr(0, 5, 10, 15); qr(1, 6, 11, 12); qr(2, 7, 8, 13); qr(3, 4, 9, 14)
        }
        let outWords: [UInt32] = [s[0], s[1], s[2], s[3], s[12], s[13], s[14], s[15]]
        var out = Data(capacity: 32)
        for w in outWords {
            var le = w.littleEndian
            withUnsafeBytes(of: &le) { out.append(contentsOf: $0) }
        }
        return out
    }

    /// Seals plaintext with 24-byte nonce and AAD; returns `ciphertext || 16B tag`.
    public static func seal(
        plaintext: Data,
        key: Data,
        nonce24: Data,
        authenticating aad: Data
    ) throws -> Data {
        guard key.count == 32, nonce24.count == 24 else {
            throw CipherError.invalidKeyOrNonce
        }
        let subkey = try hchacha20(key: key, nonce16: Data(nonce24.prefix(16)))
        var ietfNonce = Data([0, 0, 0, 0])
        ietfNonce.append(contentsOf: nonce24.suffix(8))
        let sealed = try ChaChaPoly.seal(
            plaintext,
            using: SymmetricKey(data: subkey),
            nonce: ChaChaPoly.Nonce(data: ietfNonce),
            authenticating: aad
        )
        return sealed.ciphertext + sealed.tag
    }

    /// Opens `ciphertext || 16B tag` with 24-byte nonce and AAD.
    public static func open(
        ciphertextWithTag: Data,
        key: Data,
        nonce24: Data,
        authenticating aad: Data
    ) throws -> Data {
        guard key.count == 32, nonce24.count == 24 else {
            throw CipherError.invalidKeyOrNonce
        }
        guard ciphertextWithTag.count >= 16 else {
            throw CipherError.invalidCiphertext
        }
        let subkey = try hchacha20(key: key, nonce16: Data(nonce24.prefix(16)))
        var ietfNonce = Data([0, 0, 0, 0])
        ietfNonce.append(contentsOf: nonce24.suffix(8))
        let ct = ciphertextWithTag.prefix(ciphertextWithTag.count - 16)
        let tag = ciphertextWithTag.suffix(16)
        let box = try ChaChaPoly.SealedBox(
            nonce: ChaChaPoly.Nonce(data: ietfNonce),
            ciphertext: ct,
            tag: tag
        )
        do {
            return try ChaChaPoly.open(box, using: SymmetricKey(data: subkey), authenticating: aad)
        } catch {
            throw CipherError.authenticationFailed
        }
    }
}
