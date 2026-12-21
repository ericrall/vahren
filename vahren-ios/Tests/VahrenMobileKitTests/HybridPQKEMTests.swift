import Foundation
import Testing
@testable import VahrenMobileKit

@Suite("Post-Quantum Hybrid KEM (SHA3-256, ML-KEM-1024, X-Wing & PQ Channel)")
struct HybridPQKEMTests {
    private func hex(_ data: Data) -> String {
        data.map { String(format: "%02x", $0) }.joined()
    }

    @Test("Pure-Swift SHA3-256 matches official NIST FIPS 202 test vectors")
    func sha3_256NistVectors() {
        // Empty string
        #expect(
            hex(SHA3_256.hash(Data()))
                == "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a"
        )
        // "abc"
        #expect(
            hex(SHA3_256.hash(Data("abc".utf8)))
                == "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"
        )
        // Multi-block input (>136-byte Keccak-f[1600] rate)
        let longInput = Data(repeating: 0x61, count: 200) // 200 x 'a'
        #expect(
            hex(SHA3_256.hash(longInput))
                == "cce34485baf2bf2aca99b94833892a4f52896d3d153f7b840cc4f9fe695f1387"
        )
    }

    @Test("HybridPQKeyPair ML-KEM-1024 + X25519 + PSK roundtrips and enforces PSK + directional AAD")
    func hybridPqRoundtripAndChannel() throws {
        let kp = try HybridPQKeyPair(preferPostQuantum: true)
        if #available(iOS 26.0, macOS 26.0, *) {
            #expect(kp.algorithm == .xwingMlKem1024)
            #expect(kp.publicKey.mlkem1024PublicKey?.count == 1568)
        }
        let psk = Data(repeating: 0x77, count: 32)
        let (kInit, ct) = try HybridPQKEM.encapsulate(to: kp.publicKey, psk: psk)
        let kResp = try kp.decapsulate(ciphertext: ct, psk: psk)
        #expect(kInit == kResp)

        // Wrong PSK yields different session key
        var wrongPsk = psk
        wrongPsk[0] ^= 0x80
        let kWrong = try kp.decapsulate(ciphertext: ct, psk: wrongPsk)
        #expect(kWrong != kInit)

        // Channel keys roundtrip and reject direction/seq/context mismatch
        let ch = PQChannelKeys(sessionKey: kInit, sessionId: "sess-swift-01", algorithm: kp.algorithm)
        let (nonce, sealed) = try ch.sealC2S(seq: 0, context: "POST /v1/ai/chat", plaintext: Data("pq secret".utf8))
        let opened = try ch.openC2S(seq: 0, context: "POST /v1/ai/chat", nonce: nonce, ciphertext: sealed)
        #expect(String(data: opened, encoding: .utf8) == "pq secret")
        #expect(throws: (any Error).self) {
            _ = try ch.openS2C(seq: 0, context: "POST /v1/ai/chat", nonce: nonce, ciphertext: sealed)
        }
        #expect(throws: (any Error).self) {
            _ = try ch.openC2S(seq: 1, context: "POST /v1/ai/chat", nonce: nonce, ciphertext: sealed)
        }
    }

    @Test("X-Wing combiner vector matches Rust vahren-core::hybrid_kem::xwing_triple_combine byte-for-byte")
    func xwingCrossLanguageVector() {
        let key = HybridPQKEM.xwingTripleCombine(
            pqAlgId: "FIPS-203-ML-KEM-1024",
            ssPQ: Data(repeating: 0x11, count: 32),
            ssX25519: Data(repeating: 0x22, count: 32),
            ctX25519: Data(repeating: 0x33, count: 32),
            pkX25519: Data(repeating: 0x44, count: 32),
            ctPQ: Data(repeating: 0x55, count: 64),
            pkPQ: Data(repeating: 0x66, count: 64),
            psk: Data(repeating: 0x77, count: 32)
        )
        let ch = PQChannelKeys(sessionKey: key, sessionId: "vec-01", algorithm: .xwingMlKem1024)
        #expect(hex(key) == "f6ab0c425ed34a5bf49fac8c65751ae8a0513bde10ecd333ae550d08b2c92629")
        #expect(hex(ch.c2sKey) == "150d5b262847b9f8fe9a52c866f241aa1dcfc0d3114030186c57db5c741fbe45")
        #expect(ch.confirmMacHex == "1fe523e20464e0e900992140209d105597c71b180a90a1a6c07136858aec2e80")
    }

    @Test("Negotiated iOS 18-25 X25519 + PSK fallback roundtrips cleanly and binds PSK")
    func x25519PskFallbackRoundtrip() throws {
        let kp = try HybridPQKeyPair(preferPostQuantum: false)
        #expect(kp.algorithm == .x25519Psk)
        #expect(kp.publicKey.mlkem1024PublicKey == nil)
        let psk = Data(repeating: 0x3A, count: 32)
        let (kInit, ct) = try HybridPQKEM.encapsulate(to: kp.publicKey, psk: psk)
        #expect(ct.algorithm == .x25519Psk)
        let kResp = try kp.decapsulate(ciphertext: ct, psk: psk)
        #expect(kInit == kResp)
    }

    @Test("LocalTransferServer and LocalTransferClient negotiate live X-Wing ML-KEM-1024 forward secrecy")
    func localTransferNegotiatesPQ() async throws {
        let root = Data(repeating: 0x5B, count: 32)
        let bundle = TransferredVaultBundle(
            primaryRoot: root,
            relayURL: nil,
            entries: [
                JournalEntry(
                    id: "pq-xfer-1",
                    chamber: .myJournal,
                    title: "PQ Transfer Note",
                    body: "Protected by ephemeral X-Wing.",
                    tags: ["pq"]
                )
            ]
        )
        let server = LocalTransferServer()
        defer { server.stop() }
        let offer = try await server.start(bundle: bundle, ttlSeconds: 30, overrideHost: "127.0.0.1")
        let client = LocalTransferClient()
        let result = try await client.claimDetailed(uriString: offer.uri)
        #expect(try result.bundle.decodedPrimaryRoot() == root)
        #expect(result.bundle.entries.first?.title == "PQ Transfer Note")
        if #available(iOS 26.0, macOS 26.0, *) {
            #expect(result.negotiatedAlgorithm == .xwingMlKem1024)
        } else {
            #expect(result.negotiatedAlgorithm == .x25519Psk)
        }
    }
}
