import CryptoKit
import Foundation

/// Pure-Swift NIST FIPS 202 `SHA3-256` (Keccak-f[1600], rate 136 bytes, domain 0x06) matching
/// Rust `sha3::Sha3_256` byte-for-byte for exact `vahren-core::hybrid_kem::xwing_triple_combine`
/// cross-language parity with zero external Swift packages.
public enum SHA3_256 {
    private static let rate = 136
    private static let roundConstants: [UInt64] = [
        0x0000_0000_0000_0001, 0x0000_0000_0000_8082, 0x8000_0000_0000_808A, 0x8000_0000_8000_8000,
        0x0000_0000_0000_808B, 0x0000_0000_8000_0001, 0x8000_0000_8000_8081, 0x8000_0000_0000_8009,
        0x0000_0000_0000_008A, 0x0000_0000_0000_0088, 0x0000_0000_8000_8009, 0x0000_0000_8000_000A,
        0x0000_0000_8000_808B, 0x8000_0000_0000_008B, 0x8000_0000_0000_8089, 0x8000_0000_0000_8003,
        0x8000_0000_0000_8002, 0x8000_0000_0000_0080, 0x0000_0000_0000_800A, 0x8000_0000_8000_000A,
        0x8000_0000_8000_8081, 0x8000_0000_0000_8080, 0x0000_0000_8000_0001, 0x8000_0000_8000_8008,
    ]
    private static let rhoOffsets: [Int] = [
         0,  1, 62, 28, 27,
        36, 44,  6, 55, 20,
         3, 10, 43, 25, 39,
        41, 45, 15, 21,  8,
        18,  2, 61, 56, 14,
    ]
    private static let piLanes: [Int] = [
         0, 10, 20,  5, 15,
        16,  1, 11, 21,  6,
         7, 17,  2, 12, 22,
        23,  8, 18,  3, 13,
        14, 24,  9, 19,  4,
    ]

    public static func hash(_ input: Data) -> Data {
        var state = [UInt64](repeating: 0, count: 25)
        var bytes = Array(input)
        bytes.append(0x06)
        while bytes.count % rate != 0 {
            bytes.append(0x00)
        }
        bytes[bytes.count - 1] |= 0x80

        var offset = 0
        while offset < bytes.count {
            for lane in 0..<(rate / 8) {
                let base = offset + lane * 8
                var w: UInt64 = 0
                for b in 0..<8 {
                    w |= UInt64(bytes[base + b]) << (UInt64(b) * 8)
                }
                state[lane] ^= w
            }
            keccakF1600(&state)
            offset += rate
        }

        var out = Data(capacity: 32)
        for lane in 0..<4 {
            var le = state[lane].littleEndian
            withUnsafeBytes(of: &le) { out.append(contentsOf: $0) }
        }
        return out
    }

    private static func rotl64(_ x: UInt64, _ n: Int) -> UInt64 {
        n == 0 ? x : ((x << UInt64(n)) | (x >> UInt64(64 - n)))
    }

    private static func keccakF1600(_ a: inout [UInt64]) {
        var b = [UInt64](repeating: 0, count: 25)
        var c = [UInt64](repeating: 0, count: 5)
        var d = [UInt64](repeating: 0, count: 5)
        for rc in roundConstants {
            for x in 0..<5 {
                c[x] = a[x] ^ a[x + 5] ^ a[x + 10] ^ a[x + 15] ^ a[x + 20]
            }
            for x in 0..<5 {
                d[x] = c[(x + 4) % 5] ^ rotl64(c[(x + 1) % 5], 1)
            }
            for i in 0..<25 {
                a[i] ^= d[i % 5]
            }
            for i in 0..<25 {
                b[piLanes[i]] = rotl64(a[i], rhoOffsets[i])
            }
            for y in stride(from: 0, to: 25, by: 5) {
                for x in 0..<5 {
                    a[y + x] = b[y + x] ^ ((~b[y + ((x + 1) % 5)]) & b[y + ((x + 2) % 5)])
                }
            }
            a[0] ^= rc
        }
    }
}

/// Wire algorithm negotiated for Vahren live post-quantum key exchange.
public enum HybridPQAlgorithm: String, Codable, Sendable, Equatable {
    /// Full IND-CCA `X-Wing` triple-hybrid: NIST FIPS 203 `ML-KEM-1024` + `X25519` + 256-bit PSK.
    case xwingMlKem1024 = "vahren-xwing-mlkem1024-v1"
    /// Negotiated forward-secret fallback (`X25519 + 256-bit PSK`) strictly for iOS 18-25 devices
    /// lacking native OS `CryptoKit.MLKEM1024`.
    case x25519Psk = "vahren-x25519-psk-v1"

    public var displaySummary: String {
        switch self {
        case .xwingMlKem1024:
            return "X-Wing (FIPS 203 ML-KEM-1024 + X25519 + PSK)"
        case .x25519Psk:
            return "X25519 + PSK (iOS <26 Fallback)"
        }
    }

    public static var bestSupportedOnThisDevice: HybridPQAlgorithm {
        if #available(iOS 26.0, macOS 26.0, *) {
            return .xwingMlKem1024
        }
        return .x25519Psk
    }
}

public enum HybridPQError: Error, LocalizedError, Sendable {
    case invalidPublicKey
    case invalidCiphertext
    case invalidPSK
    case unsupportedAlgorithm(String)
    case cryptoFailure

    public var errorDescription: String? {
        switch self {
        case .invalidPublicKey: return "Invalid post-quantum public key."
        case .invalidCiphertext: return "Invalid post-quantum ciphertext."
        case .invalidPSK: return "Invalid 32-byte pre-shared key."
        case let .unsupportedAlgorithm(a): return "Unsupported key exchange algorithm: \(a)"
        case .cryptoFailure: return "Post-quantum key exchange cryptographic operation failed."
        }
    }
}

public struct HybridPQPublicKey: Sendable, Equatable {
    public let algorithm: HybridPQAlgorithm
    public let x25519PublicKey: Data
    public let mlkem1024PublicKey: Data?

    public init(algorithm: HybridPQAlgorithm, x25519PublicKey: Data, mlkem1024PublicKey: Data?) throws {
        guard x25519PublicKey.count == 32 else { throw HybridPQError.invalidPublicKey }
        if algorithm == .xwingMlKem1024 {
            guard let ml = mlkem1024PublicKey, ml.count == 1568 else {
                throw HybridPQError.invalidPublicKey
            }
        }
        self.algorithm = algorithm
        self.x25519PublicKey = x25519PublicKey
        self.mlkem1024PublicKey = mlkem1024PublicKey
    }
}

public struct HybridPQCiphertext: Sendable, Equatable {
    public let algorithm: HybridPQAlgorithm
    public let x25519EphemeralPublicKey: Data
    public let mlkem1024Ciphertext: Data?

    public init(algorithm: HybridPQAlgorithm, x25519EphemeralPublicKey: Data, mlkem1024Ciphertext: Data?) throws {
        guard x25519EphemeralPublicKey.count == 32 else { throw HybridPQError.invalidCiphertext }
        if algorithm == .xwingMlKem1024 {
            guard let ct = mlkem1024Ciphertext, ct.count == 1568 else {
                throw HybridPQError.invalidCiphertext
            }
        }
        self.algorithm = algorithm
        self.x25519EphemeralPublicKey = x25519EphemeralPublicKey
        self.mlkem1024Ciphertext = mlkem1024Ciphertext
    }
}

/// Ephemeral or rotating Responder/Initiator keypair holding `Curve25519` + native `CryptoKit.MLKEM1024`
/// (on iOS 26+ / macOS 26+).
public final class HybridPQKeyPair: @unchecked Sendable {
    public let algorithm: HybridPQAlgorithm
    private let x25519PrivateKey: Curve25519.KeyAgreement.PrivateKey
    private let mlkemPrivateKeyStorage: Any?
    public let publicKey: HybridPQPublicKey

    public init(preferPostQuantum: Bool = true) throws {
        let xSk = Curve25519.KeyAgreement.PrivateKey()
        self.x25519PrivateKey = xSk
        let xPk = xSk.publicKey.rawRepresentation
        if preferPostQuantum, #available(iOS 26.0, macOS 26.0, *) {
            let mlSk = try MLKEM1024.PrivateKey()
            self.mlkemPrivateKeyStorage = mlSk
            self.algorithm = .xwingMlKem1024
            self.publicKey = try HybridPQPublicKey(
                algorithm: .xwingMlKem1024,
                x25519PublicKey: xPk,
                mlkem1024PublicKey: mlSk.publicKey.rawRepresentation
            )
        } else {
            self.mlkemPrivateKeyStorage = nil
            self.algorithm = .x25519Psk
            self.publicKey = try HybridPQPublicKey(
                algorithm: .x25519Psk,
                x25519PublicKey: xPk,
                mlkem1024PublicKey: nil
            )
        }
    }

    /// Decapsulates an initiator ciphertext with exact `X-Wing` transcript binding matching Rust `vahren-core`.
    public func decapsulate(ciphertext: HybridPQCiphertext, psk: Data) throws -> Data {
        guard psk.count == 32 else { throw HybridPQError.invalidPSK }
        let ephPk = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: ciphertext.x25519EphemeralPublicKey)
        let shared = try x25519PrivateKey.sharedSecretFromKeyAgreement(with: ephPk)
        let ssX25519 = shared.withUnsafeBytes { Data($0) }
        guard !ssX25519.allSatisfy({ $0 == 0 }) else { throw HybridPQError.invalidCiphertext }

        switch ciphertext.algorithm {
        case .xwingMlKem1024:
            guard #available(iOS 26.0, macOS 26.0, *),
                  let mlSk = mlkemPrivateKeyStorage as? MLKEM1024.PrivateKey,
                  let mlCt = ciphertext.mlkem1024Ciphertext,
                  let mlPk = publicKey.mlkem1024PublicKey else {
                throw HybridPQError.unsupportedAlgorithm(ciphertext.algorithm.rawValue)
            }
            let ssPQSecret = try mlSk.decapsulate(mlCt)
            let ssPQ = ssPQSecret.withUnsafeBytes { Data($0) }
            return HybridPQKEM.xwingTripleCombine(
                pqAlgId: "FIPS-203-ML-KEM-1024",
                ssPQ: ssPQ,
                ssX25519: ssX25519,
                ctX25519: ciphertext.x25519EphemeralPublicKey,
                pkX25519: publicKey.x25519PublicKey,
                ctPQ: mlCt,
                pkPQ: mlPk,
                psk: psk
            )
        case .x25519Psk:
            return HybridPQKEM.xwingTripleCombine(
                pqAlgId: "X25519-PSK-ONLY",
                ssPQ: Data(),
                ssX25519: ssX25519,
                ctX25519: ciphertext.x25519EphemeralPublicKey,
                pkX25519: publicKey.x25519PublicKey,
                ctPQ: Data(),
                pkPQ: Data(),
                psk: psk
            )
        }
    }
}

public enum HybridPQKEM {
    private static let xwingLabel = Data("VAHREN-XWING-TRIPLE-HYBRID-v1\0".utf8)

    /// Exact byte-for-byte mirror of Rust `vahren_core::hybrid_kem::xwing_triple_combine`.
    public static func xwingTripleCombine(
        pqAlgId: String,
        ssPQ: Data,
        ssX25519: Data,
        ctX25519: Data,
        pkX25519: Data,
        ctPQ: Data,
        pkPQ: Data,
        psk: Data
    ) -> Data {
        precondition(ssX25519.count == 32 && ctX25519.count == 32 && pkX25519.count == 32 && psk.count == 32)
        var buf = Data()
        buf.append(xwingLabel)
        let algBytes = Data(pqAlgId.utf8)
        appendBE32(&buf, UInt32(algBytes.count))
        buf.append(algBytes)
        appendBE32(&buf, UInt32(ssPQ.count))
        buf.append(ssPQ)
        buf.append(ssX25519)
        buf.append(ctX25519)
        buf.append(pkX25519)
        appendBE32(&buf, UInt32(ctPQ.count))
        buf.append(ctPQ)
        appendBE32(&buf, UInt32(pkPQ.count))
        buf.append(pkPQ)
        buf.append(psk)
        return SHA3_256.hash(buf)
    }

    /// Initiator encapsulation to a responder's `HybridPQPublicKey` bound to a 32-byte PSK.
    public static func encapsulate(
        to responderPublicKey: HybridPQPublicKey,
        psk: Data
    ) throws -> (sessionKey: Data, ciphertext: HybridPQCiphertext) {
        guard psk.count == 32 else { throw HybridPQError.invalidPSK }
        let ephSk = Curve25519.KeyAgreement.PrivateKey()
        let ctX25519 = ephSk.publicKey.rawRepresentation
        let respXPk = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: responderPublicKey.x25519PublicKey)
        let shared = try ephSk.sharedSecretFromKeyAgreement(with: respXPk)
        let ssX25519 = shared.withUnsafeBytes { Data($0) }
        guard !ssX25519.allSatisfy({ $0 == 0 }) else { throw HybridPQError.invalidPublicKey }

        if responderPublicKey.algorithm == .xwingMlKem1024,
           let mlPkBytes = responderPublicKey.mlkem1024PublicKey,
           #available(iOS 26.0, macOS 26.0, *) {
            let mlPk = try MLKEM1024.PublicKey(rawRepresentation: mlPkBytes)
            let enc = try mlPk.encapsulate()
            let ssPQ = enc.sharedSecret.withUnsafeBytes { Data($0) }
            let ctPQ = enc.encapsulated
            let key = xwingTripleCombine(
                pqAlgId: "FIPS-203-ML-KEM-1024",
                ssPQ: ssPQ,
                ssX25519: ssX25519,
                ctX25519: ctX25519,
                pkX25519: responderPublicKey.x25519PublicKey,
                ctPQ: ctPQ,
                pkPQ: mlPkBytes,
                psk: psk
            )
            let ct = try HybridPQCiphertext(
                algorithm: .xwingMlKem1024,
                x25519EphemeralPublicKey: ctX25519,
                mlkem1024Ciphertext: ctPQ
            )
            return (key, ct)
        } else {
            let key = xwingTripleCombine(
                pqAlgId: "X25519-PSK-ONLY",
                ssPQ: Data(),
                ssX25519: ssX25519,
                ctX25519: ctX25519,
                pkX25519: responderPublicKey.x25519PublicKey,
                ctPQ: Data(),
                pkPQ: Data(),
                psk: psk
            )
            let ct = try HybridPQCiphertext(
                algorithm: .x25519Psk,
                x25519EphemeralPublicKey: ctX25519,
                mlkem1024Ciphertext: nil
            )
            return (key, ct)
        }
    }

    private static func appendBE32(_ data: inout Data, _ value: UInt32) {
        var be = value.bigEndian
        withUnsafeBytes(of: &be) { data.append(contentsOf: $0) }
    }
}

/// Directional 256-bit `XChaCha20-Poly1305` channel keys matching Rust `vahren_core::hybrid_kem::PqChannelKeys`.
public struct PQChannelKeys: Sendable {
    public let sessionId: String
    public let algorithm: HybridPQAlgorithm
    public let c2sKey: Data
    public let s2cKey: Data
    public let confirmMacHex: String

    public init(sessionKey: Data, sessionId: String, algorithm: HybridPQAlgorithm) {
        precondition(sessionKey.count == 32)
        self.sessionId = sessionId
        self.algorithm = algorithm
        self.c2sKey = Blake3.keyedHash(key: sessionKey, data: Data("VAHREN-PQ-CH-C2S-v1|\(sessionId)".utf8))
        self.s2cKey = Blake3.keyedHash(key: sessionKey, data: Data("VAHREN-PQ-CH-S2C-v1|\(sessionId)".utf8))
        let ack = Blake3.keyedHash(key: sessionKey, data: Data("VAHREN-PQ-CH-ACK-v1|\(sessionId)".utf8))
        self.confirmMacHex = ack.map { String(format: "%02x", $0) }.joined()
    }

    private func aad(direction: String, seq: UInt64, context: String) -> Data {
        Data("VAHREN-PQ-FRAME-v1|\(sessionId)|\(direction)|\(seq)|\(context)".utf8)
    }

    public func sealC2S(seq: UInt64, context: String, plaintext: Data) throws -> (nonce: Data, ciphertext: Data) {
        let nonce = Self.randomBytes(24)
        let ct = try XChaCha20Poly1305Cipher.seal(
            plaintext: plaintext,
            key: c2sKey,
            nonce24: nonce,
            authenticating: aad(direction: "c2s", seq: seq, context: context)
        )
        return (nonce, ct)
    }

    public func openC2S(seq: UInt64, context: String, nonce: Data, ciphertext: Data) throws -> Data {
        try XChaCha20Poly1305Cipher.open(
            ciphertextWithTag: ciphertext,
            key: c2sKey,
            nonce24: nonce,
            authenticating: aad(direction: "c2s", seq: seq, context: context)
        )
    }

    public func sealS2C(seq: UInt64, context: String, plaintext: Data) throws -> (nonce: Data, ciphertext: Data) {
        let nonce = Self.randomBytes(24)
        let ct = try XChaCha20Poly1305Cipher.seal(
            plaintext: plaintext,
            key: s2cKey,
            nonce24: nonce,
            authenticating: aad(direction: "s2c", seq: seq, context: context)
        )
        return (nonce, ct)
    }

    public func openS2C(seq: UInt64, context: String, nonce: Data, ciphertext: Data) throws -> Data {
        try XChaCha20Poly1305Cipher.open(
            ciphertextWithTag: ciphertext,
            key: s2cKey,
            nonce24: nonce,
            authenticating: aad(direction: "s2c", seq: seq, context: context)
        )
    }

    private static func randomBytes(_ count: Int) -> Data {
        var bytes = [UInt8](repeating: 0, count: count)
        let status = SecRandomCopyBytes(kSecRandomDefault, count, &bytes)
        precondition(status == errSecSuccess, "SecRandomCopyBytes failed")
        return Data(bytes)
    }
}
