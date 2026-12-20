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

    @Test("Pure-Swift BLAKE3 and XChaCha20-Poly1305 match official RFC/BLAKE3 test vectors and Rust UniformSyncFrame")
    func blake3XChaChaAndUniformSyncEnvelope() throws {
        // Official BLAKE3 test vectors
        #expect(
            UniformSyncEnvelope.hexString(Blake3.hash(Data()))
                == "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        )
        #expect(
            UniformSyncEnvelope.hexString(Blake3.hash(Data("abc".utf8)))
                == "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        )
        // Multi-chunk (> 1024B) BLAKE3 vector verified bit-for-bit against Rust blake3 crate
        let multiChunk = Data((0..<2048).map { UInt8($0 % 251) })
        #expect(
            UniformSyncEnvelope.hexString(Blake3.hash(multiChunk))
                == "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a"
        )

        // Official RFC draft-irtf-cfrg-xchacha Section 2.2.1 HChaCha20 test vector
        let rfcKey = Data(0x00...0x1F)
        let rfcNonce16 = Data([
            0x00, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x4A,
            0x00, 0x00, 0x00, 0x00, 0x31, 0x41, 0x59, 0x27,
        ])
        let subkey = try XChaCha20Poly1305Cipher.hchacha20(key: rfcKey, nonce16: rfcNonce16)
        #expect(
            UniformSyncEnvelope.hexString(subkey)
                == "82413b4227b27bfed30e42508a877d73a0f9e4d58a74a853c12ec41326d3ecdc"
        )

        // Keyed BLAKE3 stream derivation verified bit-for-bit against Rust vahren-sync
        let root = Data(repeating: 0x5A, count: 32)
        let (syncKey, streamId) = try UniformSyncEnvelope.deriveInnerHearthStream(primaryRoot: root)
        #expect(
            UniformSyncEnvelope.hexString(syncKey)
                == "8da4fcf0f81199486a05b1a0f73a85b6612bd4b36843579e7a0a0d390e28b35b"
        )
        #expect(
            UniformSyncEnvelope.hexString(streamId)
                == "492938d596ffdd5a4080e9924c857459bf2adc28333ef8d78d66ac4608a91701"
        )
        let delta = SyncDeltaPayload(
            deviceId: "vahren-ios",
            recordId: "rec-sync-001",
            lamportTs: 1,
            baseRevHash: nil,
            op: .upsertEntry(
                title: "Cross-Platform Sync Note",
                body: "Encrypted 4 KiB XChaCha20-Poly1305 frame shared between iPhone and Mac.",
                tags: ["sync", "private"],
                updatedAt: 1_796_900_123
            )
        )
        let frame1 = try UniformSyncEnvelope.seal(
            delta: delta,
            syncKey: syncKey,
            streamId: streamId,
            seq: 1,
            prevFrameHash: UniformSyncEnvelope.genesisChainHash
        )
        #expect(frame1.ciphertext.count == UniformSyncEnvelope.bucketSize + 16)

        let opened = try UniformSyncEnvelope.open(
            frame: frame1,
            syncKey: syncKey,
            expectedStreamId: streamId,
            expectedSeq: 1,
            expectedPrevHash: UniformSyncEnvelope.genesisChainHash
        )
        #expect(opened == delta)

        // Tampering with a single ciphertext bit must be caught
        var tampered = frame1.ciphertext
        tampered[0] ^= 0x01
        let badFrame = OpaqueSyncFramePayload(
            streamId: frame1.streamId,
            seq: frame1.seq,
            prevFrameHash: frame1.prevFrameHash,
            nonce: frame1.nonce,
            ciphertext: tampered,
            frameHash: frame1.frameHash
        )
        #expect(throws: Error.self) {
            _ = try UniformSyncEnvelope.open(
                frame: badFrame,
                syncKey: syncKey,
                expectedStreamId: streamId,
                expectedSeq: 1,
                expectedPrevHash: UniformSyncEnvelope.genesisChainHash
            )
        }
    }

    @Test("Live cross-language Home Box (vahren-node) encrypted sync interop when VAHREN_INTEROP_NODE_URL is set")
    func liveHomeBoxCrossLanguageInterop() async throws {
        guard let nodeURL = ProcessInfo.processInfo.environment["VAHREN_INTEROP_NODE_URL"], !nodeURL.isEmpty else {
            return
        }
        let root = Data(repeating: 0x5A, count: 32)
        let (syncKey, streamId) = try UniformSyncEnvelope.deriveInnerHearthStream(primaryRoot: root)
        let streamHex = UniformSyncEnvelope.hexString(streamId)
        let client = RelaySyncClient()

        // 1. Pull Rust-sealed seq=1 frame off live vahren-node and verify + decrypt in Swift
        let frames = try await client.pullFrames(baseURL: nodeURL, streamIdHex: streamHex, afterSeq: 0)
        #expect(frames.count == 1)
        let rustDelta = try UniformSyncEnvelope.open(
            frame: frames[0],
            syncKey: syncKey,
            expectedStreamId: streamId,
            expectedSeq: 1,
            expectedPrevHash: UniformSyncEnvelope.genesisChainHash
        )
        #expect(rustDelta.deviceId == "macbook-pro")
        if case let .upsertEntry(title, body, tags, _) = rustDelta.op {
            #expect(title == "From Rust macOS")
            #expect(body.contains("XChaCha20-Poly1305"))
            #expect(tags == ["interop", "pq"])
        } else {
            Issue.record("Expected upsertEntry from Rust macOS")
        }

        // 2. Seal seq=2 in Swift chained onto Rust's frameHash and POST back to live vahren-node
        let swiftDelta = SyncDeltaPayload(
            deviceId: "vahren-ios",
            recordId: "interop-002",
            lamportTs: 2,
            baseRevHash: nil,
            op: .upsertEntry(
                title: "From Swift iPhone",
                body: "Sealed in pure Swift + CryptoKit, verified by Rust vahren-sync!",
                tags: ["ios", "verified"],
                updatedAt: 1_796_900_999
            )
        )
        let swiftFrame = try UniformSyncEnvelope.seal(
            delta: swiftDelta,
            syncKey: syncKey,
            streamId: streamId,
            seq: 2,
            prevFrameHash: frames[0].frameHash
        )
        let pushedSeq = try await client.pushFrame(baseURL: nodeURL, streamIdHex: streamHex, frame: swiftFrame)
        #expect(pushedSeq == 2)
    }

    @Test("Face ID-first vault creates chaff slot, blocks self-lockout, and seals initial Backup Passphrase cleanly")
    func biometricFirstVaultCreationAndInitialPassphraseSeal() async throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-biofirst-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let vaultFile = tempDir.appending(path: "vault.vhrn")

        let engine = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        let rootKey = try await engine.createSanctuaryWithRandomRoot()
        #expect(rootKey.count == 32)
        #expect(await engine.isInitialized())
        #expect(await engine.hasPassphrase() == false)

        _ = try await engine.saveEntry(
            JournalEntry(chamber: .myJournal, title: "First Face ID Note", body: "Created in 1 second with zero typing.")
        )

        // Slot 0 holds chaff; arbitrary passphrase unlock must fail
        await engine.lock()
        await #expect(throws: VaultEngineError.incorrectPassphrase) {
            try await engine.unlock(passphrase: "anything-at-all")
        }

        // Unlock with hardware-unwrapped root key succeeds
        try await engine.unlockWithRootKey(rootKey)
        #expect(try await engine.listEntries(in: .myJournal).count == 1)

        // Emergency Lockdown via SanctuaryStore must refuse while hasPassphrase == false
        let store = SanctuaryStore(engine: engine)
        await store.refreshInitialization()
        #expect(store.hasPassphrase == false)
        await store.emergencyLockdown()
        #expect(store.errorMessage != nil)

        // Now seal initial Backup Passphrase into Slot 0 without losing any notes
        let backupPhrase = PassphraseGenerator.generate(wordCount: 6)
        try await engine.setInitialPassphrase(backupPhrase)
        #expect(await engine.hasPassphrase() == true)

        // Setting a second initial passphrase must be rejected
        await #expect(throws: VaultEngineError.passphraseAlreadySet) {
            try await engine.setInitialPassphrase("another eight plus chars")
        }

        // Reopen fresh engine from disk and unlock with the new Backup Passphrase
        let reopened = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        #expect(await reopened.hasPassphrase() == true)
        try await reopened.unlock(passphrase: backupPhrase)
        let notes = try await reopened.listEntries(in: .myJournal)
        #expect(notes.count == 1)
        #expect(notes[0].title == "First Face ID Note")
    }

    @Test("Build 1 vault files without hasPassphrase JSON field decode backward-compatibly as true")
    func backwardCompatibilityWithBuild1VaultFile() async throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-b1compat-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }
        let vaultFile = tempDir.appending(path: "vault.vhrn")

        let engine = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        try await engine.createSanctuary(passphrase: "legacy-b1-pass")
        _ = try await engine.saveEntry(
            JournalEntry(chamber: .myJournal, title: "Build 1 Entry", body: "Must survive upgrade to Build 2.")
        )
        await engine.lock()

        // Strip `hasPassphrase` key from raw JSON on disk to simulate a Build 1 container
        let raw = try Data(contentsOf: vaultFile)
        var obj = try #require(try JSONSerialization.jsonObject(with: raw) as? [String: Any])
        obj.removeValue(forKey: "hasPassphrase")
        let legacyBytes = try JSONSerialization.data(withJSONObject: obj)
        try legacyBytes.write(to: vaultFile)

        let reopened = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        #expect(await reopened.hasPassphrase() == true)
        try await reopened.unlock(passphrase: "legacy-b1-pass")
        let notes = try await reopened.listEntries(in: .myJournal)
        #expect(notes.count == 1)
        #expect(notes[0].title == "Build 1 Entry")
    }

    @Test("PassphraseGenerator produces 6 valid wordlist words with accurate strength ratings")
    func passphraseGeneratorEntropyAndStrength() {
        #expect(PassphraseGenerator.wordlist.count == 256)
        #expect(Set(PassphraseGenerator.wordlist).count == 256)

        let generated = PassphraseGenerator.generate(wordCount: 6)
        let words = generated.split(separator: " ").map(String.init)
        #expect(words.count == 6)
        let dict = Set(PassphraseGenerator.wordlist)
        for word in words {
            #expect(dict.contains(word))
        }

        #expect(PassphraseGenerator.evaluateStrength("") == .empty)
        #expect(PassphraseGenerator.evaluateStrength("12345") == .tooShort)
        #expect(PassphraseGenerator.evaluateStrength("simplepass") == .fair)
        #expect(PassphraseGenerator.evaluateStrength("amber cedar harbor lantern") == .strong)
        #expect(PassphraseGenerator.evaluateStrength(generated) == .veryStrong)
    }

    @Test("Encrypted .vahren-backup archive preserves root key, rejects tampering, and excludes iCloud Backup")
    func encryptedBackupArchiveRoundTripAndTamperRejection() async throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-backup-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let oldVault = CryptoKitVaultEngine(fileURL: tempDir.appending(path: "old.vhrn"), kdfIterations: 2_000)
        try await oldVault.createSanctuary(passphrase: "old-phone-pass-123")
        _ = try await oldVault.saveEntry(
            JournalEntry(chamber: .myJournal, title: "Phone Transfer Note", body: "SUPER_PRIVATE_AIRDROP_991", tags: ["transfer"])
        )
        try await oldVault.setRelayURL("http://192.168.1.50:18770")
        let oldRoot = try await oldVault.exportRealRootKey()

        // Verify iCloud Backup exclusion is set on disk
        let resourceValues = try tempDir.appending(path: "old.vhrn").resourceValues(forKeys: [.isExcludedFromBackupKey])
        #expect(resourceValues.isExcludedFromBackup == true)

        let bundle = TransferredVaultBundle(
            primaryRoot: oldRoot,
            relayURL: "http://192.168.1.50:18770",
            entries: try await oldVault.listEntries(in: .myJournal)
        )
        let archive = try EncryptedBackupArchive.seal(
            bundle: bundle,
            passphrase: "amber cedar harbor lantern",
            iterations: 2_000
        )
        #expect(archive.range(of: Data("SUPER_PRIVATE_AIRDROP_991".utf8)) == nil)

        // Wrong passphrase must fail
        #expect(throws: VaultTransferError.self) {
            _ = try EncryptedBackupArchive.open(data: archive, passphrase: "wrong-passphrase")
        }

        // 1-bit tamper must fail
        var tampered = archive
        tampered[tampered.count - 5] ^= 0x01
        #expect(throws: Error.self) {
            _ = try EncryptedBackupArchive.open(data: tampered, passphrase: "amber cedar harbor lantern")
        }

        // Import onto brand-new phone vault engine and verify shared root + Home Box URL
        let newVault = CryptoKitVaultEngine(fileURL: tempDir.appending(path: "new.vhrn"), kdfIterations: 2_000)
        let newStore = SanctuaryStore(engine: newVault)
        let ok = await newStore.importEncryptedBackupData(
            archive,
            passphrase: "amber cedar harbor lantern",
            enableBiometrics: false
        )
        #expect(ok == true)
        #expect(try await newVault.exportRealRootKey() == oldRoot)
        #expect(newStore.relayURL == "http://192.168.1.50:18770")
        #expect(newStore.journalEntries.first?.body == "SUPER_PRIVATE_AIRDROP_991")
    }

    @Test("Live LocalTransferServer enforces cryptographic proof, single-use shutdown, and exact root transfer")
    func liveLocalTransferServerSingleUseAndProofEnforcement() async throws {
        let root = Data(repeating: 0x3C, count: 32)
        let bundle = TransferredVaultBundle(
            primaryRoot: root,
            relayURL: "http://100.64.0.10:18770",
            entries: [
                JournalEntry(chamber: .myJournal, title: "Live QR Note", body: "Moved in 3 seconds over local Wi-Fi.", tags: ["qr"]),
            ]
        )
        let server = LocalTransferServer()
        let offer = try await server.start(bundle: bundle, ttlSeconds: 30, port: 0, overrideHost: "127.0.0.1")
        defer { server.stop() }

        let client = LocalTransferClient()

        // Tampered key in URI must be rejected
        let forgedURI = offer.uri.replacingOccurrences(of: "&k=", with: "&k=AAAA")
        await #expect(throws: Error.self) {
            _ = try await client.claim(uriString: forgedURI)
        }

        // Legitimate claim succeeds once and delivers exact root + notes
        let received = try await client.claim(uriString: offer.uri)
        #expect(try received.decodedPrimaryRoot() == root)
        #expect(received.relayURL == "http://100.64.0.10:18770")
        #expect(received.entries.first?.title == "Live QR Note")

        // Second claim on the same single-use URI must fail
        try? await Task.sleep(for: .milliseconds(50))
        await #expect(throws: Error.self) {
            _ = try await client.claim(uriString: offer.uri)
        }
    }

    @Test("24-word Home Box Recovery Capsule validates checksums, catches typos, and unwraps root key")
    func homeBox24WordRecoveryChecksumAndCapsuleRoundTrip() throws {
        let (words, entropy23) = HomeBoxRecoveryCapsule.generate24Words()
        #expect(words.count == 24)
        let parsed = try HomeBoxRecoveryCapsule.parse24Words(words.joined(separator: " "))
        #expect(parsed == entropy23)

        // Mutating one word must fail checksum validation
        var badWords = words
        badWords[0] = (badWords[0] == "acorn") ? "alder" : "acorn"
        #expect(throws: VaultTransferError.self) {
            _ = try HomeBoxRecoveryCapsule.parse24Words(badWords.joined(separator: " "))
        }

        let root = Data((0..<32).map { UInt8($0 + 7) })
        let (capsuleId, blob) = try HomeBoxRecoveryCapsule.sealCapsule(rootKey: root, entropy23: entropy23)
        #expect(capsuleId.count == 64)
        let unwrapped = try HomeBoxRecoveryCapsule.openCapsule(blob: blob, entropy23: entropy23)
        #expect(unwrapped == root)
    }

    @Test("Live Home Box (vahren-node) 24-word disaster restore recovers full vault without old device")
    func liveHomeBox24WordDisasterRestoreEndToEnd() async throws {
        guard let nodeURL = ProcessInfo.processInfo.environment["VAHREN_DISASTER_NODE_URL"], !nodeURL.isEmpty else {
            return
        }
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-disaster-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        // Old Phone: create vault, write notes, upload 24-word Home Box Recovery Key + sync 4 KiB frames
        let oldEngine = CryptoKitVaultEngine(fileURL: tempDir.appending(path: "lost-phone.vhrn"), kdfIterations: 2_000)
        let oldStore = SanctuaryStore(engine: oldEngine)
        await oldStore.createSanctuary(passphrase: "old-phone-vault-pass")
        await oldStore.saveQuickEntry(in: .myJournal, title: "Life Note One", body: "Survived phone loss via Home Box!", tags: ["homebox"])
        await oldStore.saveQuickEntry(in: .myJournal, title: "Life Note Two", body: "Zero cloud company involved.", tags: ["sovereign"])
        oldStore.relayURL = nodeURL
        let expectedRoot = try await oldEngine.exportRealRootKey()
        let recoveryWords = try await oldStore.createHomeBoxRecoveryKey()
        #expect(recoveryWords.count == 24)

        // Brand-New Phone (completely empty vault file, zero state from Old Phone!)
        let newEngine = CryptoKitVaultEngine(fileURL: tempDir.appending(path: "brand-new-phone.vhrn"), kdfIterations: 2_000)
        let newStore = SanctuaryStore(engine: newEngine)
        let restored = await newStore.restoreFromHomeBox(
            wordsInput: recoveryWords.joined(separator: " "),
            relayURL: nodeURL,
            enableBiometrics: false
        )
        #expect(restored == true)
        #expect(try await newEngine.exportRealRootKey() == expectedRoot)
        #expect(newStore.journalEntries.count == 2)
        let titles = Set(newStore.journalEntries.map(\.title))
        #expect(titles == ["Life Note One", "Life Note Two"])
    }

    @Test("Live Mac (Rust) to iPhone (Swift) QR transfer interop when VAHREN_LIVE_TRANSFER_URI is set")
    func liveMacToIosTransferClaim() async throws {
        guard let uri = ProcessInfo.processInfo.environment["VAHREN_LIVE_TRANSFER_URI"], !uri.isEmpty else {
            return
        }
        let client = LocalTransferClient()
        let bundle = try await client.claim(uriString: uri)
        #expect(try bundle.decodedPrimaryRoot() == Data(repeating: 0x99, count: 32))
        #expect(bundle.relayURL == "http://192.168.1.50:18770")
        #expect(bundle.entries.first?.title == "Transferred From Mac")
    }

    @Test("Assume-Spyware per-note approval gate enforces single-note approval and blocks concurrent spyware floods")
    func assumeSpywarePerNoteApprovalGate() async throws {
        let engine = InMemoryVaultEngine()
        try await engine.createSanctuary(passphrase: "spyware-defense-pass")
        let slotHex = String(repeating: "ab", count: 32)
        var tokenBlob = Data("VHRNTK01".utf8)
        tokenBlob.append(Data(repeating: 0x11, count: 32))
        tokenBlob.append(Data(repeating: 0x22, count: 48))
        try await engine.putPresenceSlot(slotHex: slotHex, tokenBlob: tokenBlob)

        let store = SanctuaryStore(engine: engine)
        await store.unlock(passphrase: "spyware-defense-pass")
        store.requirePerNoteApproval = true
        await store.startMacPresenceBridge(port: 0)
        defer { store.stopMacPresenceBridge() }

        let baseURL = try #require(store.macBridgeURL)
        let client = RelaySyncClient()

        // Fire GET in background; should pause awaiting human tap on iPhone
        let firstFetch = Task {
            try await client.getPbeeSlot(baseURL: baseURL, slotHex: slotHex)
        }

        // Wait briefly for pending approval prompt to surface on iPhone
        for _ in 0..<25 where store.pendingPresenceApproval == nil {
            try? await Task.sleep(for: .milliseconds(20))
        }
        #expect(store.pendingPresenceApproval != nil)
        #expect(store.pendingPresenceApproval?.slotPrefix == "abababab")

        // A second concurrent request (spyware flood) MUST be rejected immediately with HTTP 429
        await #expect(throws: RelayClientError.self) {
            _ = try await client.getPbeeSlot(baseURL: baseURL, slotHex: slotHex)
        }

        // Human taps Approve 1 Note -> first request receives exact blob
        store.approvePendingPresenceRequest()
        let received = try await firstFetch.value
        #expect(received == tokenBlob)
        #expect(store.pendingPresenceApproval == nil)

        // Next request denied -> receives HTTP 403
        let secondFetch = Task {
            try await client.getPbeeSlot(baseURL: baseURL, slotHex: slotHex)
        }
        for _ in 0..<25 where store.pendingPresenceApproval == nil {
            try? await Task.sleep(for: .milliseconds(20))
        }
        store.denyPendingPresenceRequest()
        await #expect(throws: RelayClientError.self) {
            _ = try await secondFetch.value
        }
    }

    @Test("Rateless fountain-coded AnimatedURBridge recovers complete payload even when systematic QR frames are dropped")
    func animatedURFountainDropRecovery() throws {
        let original = Data((0..<1234).map { UInt8(($0 * 41 + 7) & 0xFF) })
        var encoder = try AnimatedUREncoder(payload: original, maxChunkBytes: 120)
        #expect(encoder.partCount == 11)

        // Generate 30 frames (11 systematic + 19 fountain XOR parity frames), then DROP frames 2, 5, 8!
        var frames: [String] = []
        for _ in 0..<30 {
            frames.append(encoder.nextFrame())
        }
        let droppedStream = frames.enumerated().compactMap { idx, frame in
            (idx == 1 || idx == 4 || idx == 7) ? nil : frame
        }

        var decoder = AnimatedURDecoder()
        for frame in droppedStream {
            let prog = try decoder.receiveFrame(frame)
            if prog.isComplete { break }
        }
        #expect(decoder.reconstructedPayload == original)
    }

    @Test("Cross-language VUR1 + VHRNBK01 optical air-gap interop matches Rust byte-for-byte")
    func crossLanguageVUR1AndVHRNBK01Interop() throws {
        // Deterministic wire-vector verified identically in Rust vahren-vault::ur_qr
        let detPayload = Data((0..<500).map { UInt8(($0 * 37 + 13) & 0xFF) })
        let enc = try AnimatedUREncoder(payload: detPayload, maxChunkBytes: 100)
        #expect(enc.partCount == 5)
        #expect(enc.digestHex == "A3996F5B")
        let f1 = enc.frame(forSeq: 1)
        let f6 = enc.frame(forSeq: 6)
        #expect(f1.hasPrefix("VUR1/1/5/500/A3996F5B/"))
        #expect(f6.hasPrefix("VUR1/6/5/500/A3996F5B/"))

        // Optional live Rust <-> Swift bidirectional VHRNBK01 + VUR1 drop-recovery exchange
        guard let dirPath = ProcessInfo.processInfo.environment["VAHREN_INTEROP_DIR"] else {
            return
        }
        let dir = URL(fileURLWithPath: dirPath, isDirectory: true)
        let rustIn = dir.appending(path: "rust_to_swift_vur1.txt")
        if FileManager.default.fileExists(atPath: rustIn.path) {
            let lines = try String(contentsOf: rustIn, encoding: .utf8)
                .split(separator: "\n")
                .map(String.init)
            var dec = AnimatedURDecoder()
            for frame in lines {
                let prog = try dec.receiveFrame(frame)
                if prog.isComplete { break }
            }
            let reconstructed = try #require(dec.reconstructedPayload)
            let bundle = try EncryptedBackupArchive.open(
                data: reconstructed,
                passphrase: "rust-swift-airgap-2026"
            )
            #expect(try bundle.decodedPrimaryRoot() == Data(repeating: 0x5A, count: 32))
            #expect(bundle.relayURL == "http://192.168.1.77:18770")
            #expect(bundle.entries.count == 2)
            #expect(bundle.entries[0].title == "Rust Optical Export")
        }

        // Emit Swift -> Rust VHRNBK01 + VUR1 stream with dropped systematic frames #2, #4
        let swiftBundle = TransferredVaultBundle(
            primaryRoot: Data(repeating: 0x7E, count: 32),
            relayURL: "http://192.168.1.88:18770",
            entries: [
                JournalEntry(
                    id: "swift-note-1",
                    chamber: .myJournal,
                    title: "Swift Optical Export",
                    body: "Sealed in pure Swift VHRNBK01 and transmitted over dropped VUR1 fountain frames to Rust!"
                ),
                JournalEntry(
                    id: "swift-note-2",
                    chamber: .myJournal,
                    title: "Second Swift Note",
                    body: "Additional optical block bytes verifying Rust peeling decoder and PBKDF2-HMAC-SHA256."
                ),
            ]
        )
        let archive = try EncryptedBackupArchive.seal(
            bundle: swiftBundle,
            passphrase: "swift-rust-airgap-2026",
            iterations: 2_000
        )
        var swiftEnc = try AnimatedUREncoder(payload: archive, maxChunkBytes: 100)
        var outFrames: [String] = []
        for seq in 1...(swiftEnc.partCount + 25) {
            let f = swiftEnc.nextFrame()
            if seq != 2 && seq != 4 {
                outFrames.append(f)
            }
        }
        let swiftOut = dir.appending(path: "swift_to_rust_vur1.txt")
        try outFrames.joined(separator: "\n").write(to: swiftOut, atomically: true, encoding: .utf8)

        // Verify Rust -> Swift single-note VHRNNT01 + emit Swift -> Rust single-note VHRNNT01
        let sharedRoot = Data(repeating: 0x5A, count: 32)
        let rustNoteIn = dir.appending(path: "rust_to_swift_note_vur1.txt")
        if FileManager.default.fileExists(atPath: rustNoteIn.path) {
            let lines = try String(contentsOf: rustNoteIn, encoding: .utf8)
                .split(separator: "\n")
                .map(String.init)
            var dec = AnimatedURDecoder()
            for frame in lines {
                let p = try dec.receiveFrame(frame)
                if p.isComplete { break }
            }
            let payload = try #require(dec.reconstructedPayload)
            #expect(OpticalPayloadKind.detect(payload) == .singleNote)
            let note = try OpticalNoteEnvelope.open(data: payload, primaryRoot: sharedRoot)
            #expect(note.id == "rust-cold-note-1")
            #expect(note.title == "Rust Single-Note Optical")
        }

        let swiftColdNote = JournalEntry(
            id: "swift-cold-note-1",
            chamber: .myJournal,
            title: "Swift Cold Phone Edit",
            body: "Edited on an offline Cold iPhone kernel and returned to Mac via VHRNNT01 + VUR1!",
            tags: ["coldphone", "verified"]
        )
        let sealedSwiftNote = try OpticalNoteEnvelope.seal(entry: swiftColdNote, primaryRoot: sharedRoot)
        var noteEnc = try AnimatedUREncoder(payload: sealedSwiftNote, maxChunkBytes: 120)
        var noteFrames: [String] = []
        for seq in 1...(noteEnc.partCount + 8) {
            let f = noteEnc.nextFrame()
            if seq != 1 || noteEnc.partCount == 1 {
                noteFrames.append(f)
            }
        }
        try noteFrames.joined(separator: "\n").write(
            to: dir.appending(path: "swift_to_rust_note_vur1.txt"),
            atomically: true,
            encoding: .utf8
        )
    }

    @Test("Cold Phone Mode blocks all network paths, flags active radios, and round-trips VHRNNT01 optical notes")
    func coldPhoneModeAndSingleNoteOpticalEnvelope() async throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-coldphone-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let engineA = CryptoKitVaultEngine(fileURL: tempDir.appending(path: "cold.vhrn"), kdfIterations: 2_000)
        try await engineA.createSanctuary(passphrase: "cold-phone-pass-2026")
        let sharedRoot = try await engineA.exportRealRootKey()

        // Second device linked to the exact same primary_root
        let engineB = CryptoKitVaultEngine(fileURL: tempDir.appending(path: "mac.vhrn"), kdfIterations: 2_000)
        try await engineB.importVault(rootKey: sharedRoot, entries: [], relayURL: nil, passphrase: "cold-phone-pass-2026")

        let storeA = SanctuaryStore(engine: engineA)
        defer { storeA.protectionLevel = .everyday }
        await storeA.unlock(passphrase: "cold-phone-pass-2026")
        storeA.protectionLevel = .pairedPhone
        #expect(storeA.protectionLevel == .pairedPhone)
        #expect(storeA.requirePerNoteApproval == true)
        #expect(storeA.coldSanctuaryMode == false)

        storeA.protectionLevel = .offlinePhone
        #expect(storeA.protectionLevel == .offlinePhone)
        #expect(storeA.coldSanctuaryMode == true)
        storeA.radioMonitor.setSimulatedStateForTests(isActive: true, interfaces: ["Wi-Fi"])
        #expect(storeA.radioMonitor.isNetworkActive == true)
        #expect(storeA.radioMonitor.summaryLabel == "Wi-Fi")

        // All network actions must be blocked cleanly in Cold Phone Mode
        await storeA.startMacPresenceBridge(port: 0)
        #expect(storeA.isMacBridgeRunning == false)
        #expect(storeA.errorMessage?.contains("Cold Sanctuary Mode") == true)

        await storeA.startLocalDeviceTransfer()
        #expect(storeA.activeTransferOffer == nil)
        #expect(storeA.errorMessage?.contains("Cold Sanctuary Mode") == true)

        // Single-note optical QR (VHRNNT01) seals under primary_root and survives dropped VUR1 frames
        let note = JournalEntry(
            id: "cold-note-42",
            chamber: .myJournal,
            title: "Edited Strictly Offline",
            body: "Written on a permanently offline iPhone kernel with zero radios.",
            tags: ["cold", "airgap"]
        )
        let sealed = try await storeA.exportSingleNoteOpticalData(note)
        #expect(OpticalPayloadKind.detect(sealed) == .singleNote)

        // Wrong root key MUST reject VHRNNT01 envelope
        let wrongRoot = Data(repeating: 0xFF, count: 32)
        #expect(throws: AnimatedURError.opticalNoteAuthFailed) {
            _ = try OpticalNoteEnvelope.open(data: sealed, primaryRoot: wrongRoot)
        }

        // Transmit over VUR1 fountain frames, drop frame #1, decode and import onto linked device B
        var enc = try AnimatedUREncoder(payload: sealed, maxChunkBytes: 80)
        var dec = AnimatedURDecoder()
        for seq in 1...(enc.partCount + 12) {
            let f = enc.nextFrame()
            if seq == 1 && enc.partCount > 1 { continue }
            let p = try dec.receiveFrame(f)
            if p.isComplete { break }
        }
        let reconstructed = try #require(dec.reconstructedPayload)
        let storeB = SanctuaryStore(engine: engineB)
        await storeB.unlock(passphrase: "cold-phone-pass-2026")
        let imported = try await storeB.importSingleNoteOpticalData(reconstructed)
        #expect(imported.id == "cold-note-42")
        #expect(imported.title == "Edited Strictly Offline")
        #expect(storeB.journalEntries.count == 1)
    }

    @Test("Keyed-BLAKE3 LAN auth rejects missing, tampered, and stale requests with 401 and accepts valid signed requests")
    func keyedBlake3LanAuthEnforces401AndAcceptsSignedMac() async throws {
        let authKey = Data(repeating: 0x42, count: 32)
        let body = Data("hello-vahren-pbee".utf8)
        let mac = LocalPresenceServer.computePairAuthMAC(
            authKey: authKey,
            method: "PUT",
            path: "/v1/pbee/abcdef0123456789",
            timestampSeconds: 1_797_366_481,
            body: body
        )
        #expect(mac == "a4919c43c0c636e7c7b29be765eaec84ec5d6864e9998487ff42e40c4d482b2b")
        #expect(LocalPresenceServer.verifyPairAuthMAC(
            authKey: authKey,
            method: "PUT",
            path: "/v1/pbee/abcdef0123456789",
            timestampHeader: "1797366481",
            macHeader: mac,
            body: body,
            nowSeconds: 1_797_366_500
        ))
        // Stale (>60s skew) rejected
        #expect(!LocalPresenceServer.verifyPairAuthMAC(
            authKey: authKey,
            method: "PUT",
            path: "/v1/pbee/abcdef0123456789",
            timestampHeader: "1797366481",
            macHeader: mac,
            body: body,
            nowSeconds: 1_797_366_600
        ))
        // Tampered body rejected
        #expect(!LocalPresenceServer.verifyPairAuthMAC(
            authKey: authKey,
            method: "PUT",
            path: "/v1/pbee/abcdef0123456789",
            timestampHeader: "1797366481",
            macHeader: mac,
            body: Data("tampered".utf8),
            nowSeconds: 1_797_366_500
        ))

        // Live loopback LocalPresenceServer with pairingAuthKey configured
        let engine = InMemoryVaultEngine()
        try await engine.createSanctuary(passphrase: "lan-auth-test-2026")
        let server = LocalPresenceServer(engine: engine)
        let port = try await server.start(
            port: 0,
            advertiseBonjour: false,
            serviceName: "Vahren-test42",
            pairingAuthKey: authKey
        )
        defer { server.stop() }

        let healthURL = URL(string: "http://127.0.0.1:\(port)/v1/health")!
        // 1. Missing headers -> 401 Unauthorized
        let (_, unauthResp) = try await URLSession.shared.data(from: healthURL)
        #expect((unauthResp as? HTTPURLResponse)?.statusCode == 401)

        // 2. Wrong MAC -> 401 Unauthorized
        var badReq = URLRequest(url: healthURL)
        let nowTs = Int64(Date().timeIntervalSince1970)
        badReq.setValue("\(nowTs)", forHTTPHeaderField: "X-Vahren-Pair-Ts")
        badReq.setValue(String(repeating: "0", count: 64), forHTTPHeaderField: "X-Vahren-Pair-Auth")
        let (_, badResp) = try await URLSession.shared.data(for: badReq)
        #expect((badResp as? HTTPURLResponse)?.statusCode == 401)

        // 3. Stale timestamp -> 401 Unauthorized
        let staleTs = nowTs - 120
        let staleMac = LocalPresenceServer.computePairAuthMAC(
            authKey: authKey,
            method: "GET",
            path: "/v1/health",
            timestampSeconds: staleTs,
            body: Data()
        )
        var staleReq = URLRequest(url: healthURL)
        staleReq.setValue("\(staleTs)", forHTTPHeaderField: "X-Vahren-Pair-Ts")
        staleReq.setValue(staleMac, forHTTPHeaderField: "X-Vahren-Pair-Auth")
        let (_, staleResp) = try await URLSession.shared.data(for: staleReq)
        #expect((staleResp as? HTTPURLResponse)?.statusCode == 401)

        // 4. Valid signed GET /v1/health -> 200 OK
        let validMac = LocalPresenceServer.computePairAuthMAC(
            authKey: authKey,
            method: "GET",
            path: "/v1/health",
            timestampSeconds: nowTs,
            body: Data()
        )
        var okReq = URLRequest(url: healthURL)
        okReq.setValue("\(nowTs)", forHTTPHeaderField: "X-Vahren-Pair-Ts")
        okReq.setValue(validMac, forHTTPHeaderField: "X-Vahren-Pair-Auth")
        let (_, okResp) = try await URLSession.shared.data(for: okReq)
        #expect((okResp as? HTTPURLResponse)?.statusCode == 200)

        // 5. Valid signed PUT & GET /v1/pbee/{slot} -> 201 Created then 200 OK
        let slotHex = String(repeating: "ab", count: 16)
        let tokenBlob = vahrenTokenShareMagic + Data(repeating: 0x55, count: 64)
        let slotPath = "/v1/pbee/\(slotHex)"
        let slotURL = URL(string: "http://127.0.0.1:\(port)\(slotPath)")!
        var putReq = URLRequest(url: slotURL)
        putReq.httpMethod = "PUT"
        putReq.httpBody = tokenBlob
        putReq.setValue("\(nowTs)", forHTTPHeaderField: "X-Vahren-Pair-Ts")
        putReq.setValue(
            LocalPresenceServer.computePairAuthMAC(
                authKey: authKey,
                method: "PUT",
                path: slotPath,
                timestampSeconds: nowTs,
                body: tokenBlob
            ),
            forHTTPHeaderField: "X-Vahren-Pair-Auth"
        )
        let (_, putResp) = try await URLSession.shared.data(for: putReq)
        #expect((putResp as? HTTPURLResponse)?.statusCode == 201)

        var getReq = URLRequest(url: slotURL)
        getReq.setValue("\(nowTs)", forHTTPHeaderField: "X-Vahren-Pair-Ts")
        getReq.setValue(
            LocalPresenceServer.computePairAuthMAC(
                authKey: authKey,
                method: "GET",
                path: slotPath,
                timestampSeconds: nowTs,
                body: Data()
            ),
            forHTTPHeaderField: "X-Vahren-Pair-Auth"
        )
        let (fetched, getResp) = try await URLSession.shared.data(for: getReq)
        #expect((getResp as? HTTPURLResponse)?.statusCode == 200)
        #expect(fetched == tokenBlob)
    }

    @Test("Unified 1-scan vahren://pair-max onboarding claims vault, persists auth key across lock/unlock, and enforces LAN auth")
    func unifiedPairMaxOnboardingPersistsAuthKeyAndStartsBridge() async throws {
        let tempDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-pairmax-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let macRoot = Data(repeating: 0x3C, count: 32)
        let macSecondary = Data(repeating: 0x7A, count: 32)
        let authKey = Data(repeating: 0x99, count: 32)
        let authKeyHex = authKey.map { String(format: "%02x", $0) }.joined()
        let bundle = TransferredVaultBundle(
            primaryRoot: macRoot,
            secondaryRoot: macSecondary,
            relayURL: nil,
            entries: [
                JournalEntry(
                    id: "mac-note-1",
                    chamber: .myJournal,
                    title: "Created on Mac",
                    body: "Linked to iPhone in 1 scan for Max Security."
                )
            ],
            pairingAuthKeyHex: authKeyHex
        )

        let server = LocalTransferServer()
        let offer = try await server.start(
            bundle: bundle,
            ttlSeconds: 60,
            port: 0,
            overrideHost: "127.0.0.1",
            pairMax: true
        )
        defer { server.stop() }
        #expect(LocalTransferClient.isPairMaxURI(offer.uri))

        let vaultFile = tempDir.appending(path: "paired-iphone.vhrn")
        let engine = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        let store = SanctuaryStore(engine: engine)
        defer {
            store.stopMacPresenceBridge()
            store.protectionLevel = .everyday
        }

        let linked = await store.claimMaxSecurityMacLink(
            uri: offer.uri,
            enableBiometrics: false,
            bridgePort: 0,
            overrideHost: "127.0.0.1"
        )
        #expect(linked == true)
        #expect(store.isUnlocked == true)
        #expect(store.isMaxSecurityLinked == true)
        #expect(store.isMacBridgeRunning == true)
        #expect(store.protectionLevel == .pairedPhone)
        #expect(store.requirePerNoteApproval == true)
        #expect(store.journalEntries.count == 1)
        let serviceName = try #require(store.companionServiceName)
        #expect(serviceName.hasPrefix("Vahren-"))

        // Verify the live bridge rejects unauthenticated LAN requests with 401 and accepts valid MAC with 200
        let bridgeBase = try #require(store.macBridgeURL)
        let healthURL = URL(string: "\(bridgeBase)/v1/health")!
        let (_, unauthResp) = try await URLSession.shared.data(from: healthURL)
        #expect((unauthResp as? HTTPURLResponse)?.statusCode == 401)

        let nowTs = Int64(Date().timeIntervalSince1970)
        var signedReq = URLRequest(url: healthURL)
        signedReq.setValue("\(nowTs)", forHTTPHeaderField: "X-Vahren-Pair-Ts")
        signedReq.setValue(
            LocalPresenceServer.computePairAuthMAC(
                authKey: authKey,
                method: "GET",
                path: "/v1/health",
                timestampSeconds: nowTs,
                body: Data()
            ),
            forHTTPHeaderField: "X-Vahren-Pair-Auth"
        )
        let (_, signedResp) = try await URLSession.shared.data(for: signedReq)
        #expect((signedResp as? HTTPURLResponse)?.statusCode == 200)

        // Lock and reopen from disk to prove pairingAuthKey + companionId persisted inside the encrypted vault
        await store.lock()
        let reopenedEngine = CryptoKitVaultEngine(fileURL: vaultFile, kdfIterations: 2_000)
        try await reopenedEngine.unlockWithRootKey(macRoot)
        let persistedKey = await reopenedEngine.getPairingAuthKey()
        let persistedCid = await reopenedEngine.currentCompanionId()
        #expect(persistedKey == authKey)
        #expect("Vahren-\(persistedCid ?? "")" == serviceName)
    }
}
