import Foundation
import Testing
@testable import VahrenMobileKit

@MainActor
@Suite("Vahren iOS Companion SanctuaryStore")
struct SanctuaryStoreTests {
    @Test("Create, quick-capture, isolate chambers, queue encrypted sync frames, and lock")
    func fullMobileLifecycle() async {
        let store = SanctuaryStore(engine: InMemoryVaultEngine())
        await store.refreshInitialization()
        #expect(!store.isInitialized)
        #expect(!store.isUnlocked)

        await store.createSanctuary(passphrase: "blue garden coffee")
        #expect(store.isInitialized)
        #expect(store.isUnlocked)

        await store.saveQuickEntry(
            in: .myJournal,
            title: "Midnight Thought",
            body: "Captured effortlessly in bed on iPhone."
        )
        await store.saveQuickEntry(
            in: .familyFolder,
            title: "Pediatrician & Insurance",
            body: "Policy #99214 — Dr. Patel."
        )

        #expect(store.journalEntries.count == 1)
        #expect(store.familyEntries.count == 1)
        #expect(store.syncStatus.pendingEncryptedFrames == 2)

        await store.lock()
        #expect(!store.isUnlocked)
        #expect(store.journalEntries.isEmpty)
        #expect(store.familyEntries.isEmpty)

        await store.unlock(passphrase: "wrong-password")
        #expect(!store.isUnlocked)
        #expect(store.errorMessage != nil)

        await store.unlock(passphrase: "blue garden coffee")
        #expect(store.isUnlocked)
        #expect(store.journalEntries.first?.title == "Midnight Thought")
        #expect(store.familyEntries.first?.title == "Pediatrician & Insurance")
    }

    @Test("RelaySyncClient validates URLs and decodes Rust vahren-relay wire JSON")
    func relayWireCompatibility() throws {
        #expect(throws: RelayClientError.self) {
            _ = try RelaySyncClient.normalizedBaseURL("ftp://not-valid")
        }
        let valid = try RelaySyncClient.normalizedBaseURL("http://127.0.0.1:18770/")
        #expect(valid.absoluteString == "http://127.0.0.1:18770")

        let rustHealthJSON = """
        {
            "service": "vahren-node",
            "version": "0.2.0",
            "streams_count": 2,
            "frames_count": 14,
            "backups_count": 1,
            "hsm_gates_count": 1,
            "pbee_slots_count": 0,
            "local_ai_reachable": true
        }
        """
        let decoded = try JSONDecoder().decode(
            RelayHealthPayload.self,
            from: Data(rustHealthJSON.utf8)
        )
        #expect(decoded.service == "vahren-node")
        #expect(decoded.framesCount == 14)
        #expect(decoded.localAiReachable == true)

        let frame = OpaqueSyncFramePayload(
            streamId: Array(repeating: 1, count: 32),
            seq: 1,
            prevFrameHash: Array(repeating: 0, count: 32),
            nonce: Array(repeating: 2, count: 24),
            ciphertext: Array(repeating: 3, count: 4112),
            frameHash: Array(repeating: 4, count: 32)
        )
        let encoded = try JSONEncoder().encode(frame)
        let roundtripped = try JSONDecoder().decode(OpaqueSyncFramePayload.self, from: encoded)
        #expect(roundtripped == frame)
    }

    @Test("Zero-dongle iPhone ProximityPresenceKey enforces biometrics, finite range, and XOR round-trip")
    func iphoneZeroDongleProximityPresence() async throws {
        let key = ProximityPresenceKey(maxRangeMeters: 1.5)
        let slotHex = String(repeating: "ab", count: 32)
        let plaintext = Data("SECRET_NOTE_CIPHERTEXT_FROM_MAC".utf8)
        let pad = Data((0..<plaintext.count).map { UInt8(($0 * 37 + 11) & 0xFF) })
        let nodeShare = Data(zip(plaintext, pad).map { $0 ^ $1 })

        var tokenBlob = Data("VHRNTK01".utf8)
        tokenBlob.append(Data(repeating: 0x42, count: 32))
        tokenBlob.append(pad)

        // Refuses storage while locked
        await #expect(throws: ProximityPresenceError.locked) {
            try await key.storeSlot(slotHex: slotHex, tokenBlob: tokenBlob)
        }

        try await key.unlockSession(biometricVerified: true)
        try await key.storeSlot(slotHex: slotHex, tokenBlob: tokenBlob)
        #expect(await key.slotCount() == 1)

        // Releases within 1.5m arm's reach and reconstructs exact ciphertext
        let released = try await key.releaseSlot(slotHex: slotHex, distanceMeters: 0.4)
        let reconstructed = try ProximityPresenceKey.xorCombine(
            nodeShare: nodeShare,
            tokenBlob: released
        )
        #expect(reconstructed == plaintext)

        // Rejects out-of-range, NaN, and negative distances
        await #expect(throws: ProximityPresenceError.outOfRange) {
            _ = try await key.releaseSlot(slotHex: slotHex, distanceMeters: 2.5)
        }
        await #expect(throws: ProximityPresenceError.outOfRange) {
            _ = try await key.releaseSlot(slotHex: slotHex, distanceMeters: .nan)
        }
        await #expect(throws: ProximityPresenceError.outOfRange) {
            _ = try await key.releaseSlot(slotHex: slotHex, distanceMeters: -0.1)
        }

        // Locking iPhone immediately cuts off Mac access
        await key.lockSession()
        await #expect(throws: ProximityPresenceError.locked) {
            _ = try await key.releaseSlot(slotHex: slotHex, distanceMeters: 0.2)
        }
    }

    @Test("CryptoKitVaultEngine persists ChaCha20-Poly1305 encrypted entries, Travel Decoy, and presence slots")
    func cryptoKitVaultDiskPersistenceAndTravelDecoy() async throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let vaultFile = tempDir.appending(path: "vault.vhrn")

        let secretText = "SUPER_SECRET_CLINICAL_NOTE_7721"
        let engine = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        try await engine.createSanctuary(passphrase: "real-blue-garden")
        _ = try await engine.saveEntry(
            JournalEntry(chamber: .myJournal, title: "Clinical Prep", body: secretText, tags: ["health"])
        )

        // Verify zero plaintext exists anywhere in the on-disk file
        let diskBytes = try Data(contentsOf: vaultFile)
        #expect(diskBytes.range(of: Data(secretText.utf8)) == nil)

        // Configure Travel Decoy & verify total isolation
        try await engine.configureTravelDecoy(
            realPassphrase: "real-blue-garden",
            decoyPassphrase: "decoy-trip-pass"
        )
        await engine.lock()

        // Fresh engine instance reloads from disk
        let reopened = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        try await reopened.unlock(passphrase: "decoy-trip-pass")
        #expect(await reopened.activeMode() == .decoy)
        let decoyEntries = try await reopened.listEntries(in: .myJournal)
        #expect(!decoyEntries.isEmpty)
        #expect(!decoyEntries.contains(where: { $0.body.contains(secretText) }))

        // Unlock real vault and verify persistence + password change
        await reopened.lock()
        try await reopened.unlock(passphrase: "real-blue-garden")
        #expect(await reopened.activeMode() == .real)
        let realEntries = try await reopened.listEntries(in: .myJournal)
        #expect(realEntries.count == 1)
        #expect(realEntries[0].body == secretText)

        try await reopened.changePassphrase(current: "real-blue-garden", updated: "rotated-new-pass")
        await reopened.lock()
        try await reopened.unlock(passphrase: "rotated-new-pass")
        #expect(try await reopened.listEntries(in: .myJournal).count == 1)
    }

    @Test("LocalPresenceServer serves /v1/health and /v1/pbee/{slot_hex} over live TCP and blocks when locked")
    func localPresenceServerLiveHttpRoundTrip() async throws {
        let engine = InMemoryVaultEngine()
        try await engine.createSanctuary(passphrase: "live-bridge-pass")

        let server = LocalPresenceServer(engine: engine)
        let port = try await server.start(port: 0, advertiseBonjour: false)
        defer { server.stop() }

        let baseURL = "http://127.0.0.1:\(port)"
        let client = RelaySyncClient()

        let health = try await client.checkHealth(baseURL: baseURL)
        #expect(health.service == "vahren-ios-companion")
        #expect(health.pbeeSlotsCount == 0)

        let slotHex = String(repeating: "ef", count: 32)
        var tokenBlob = Data("VHRNTK01".utf8)
        tokenBlob.append(Data(repeating: 0x33, count: 32))
        tokenBlob.append(Data(repeating: 0x99, count: 64))

        try await client.putPbeeSlot(baseURL: baseURL, slotHex: slotHex, tokenBlob: tokenBlob)
        let fetched = try await client.getPbeeSlot(baseURL: baseURL, slotHex: slotHex)
        #expect(fetched == tokenBlob)
        #expect(try await client.checkHealth(baseURL: baseURL).pbeeSlotsCount == 1)

        // Locking vault immediately rejects Mac requests with HTTP 403
        await engine.lock()
        await #expect(throws: RelayClientError.self) {
            _ = try await client.getPbeeSlot(baseURL: baseURL, slotHex: slotHex)
        }

        // Re-unlock & delete slot cleanly
        try await engine.unlock(passphrase: "live-bridge-pass")
        try await client.deletePbeeSlot(baseURL: baseURL, slotHex: slotHex)
        #expect(try await client.checkHealth(baseURL: baseURL).pbeeSlotsCount == 0)
    }
}
