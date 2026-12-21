import Foundation
import Testing
@testable import VahrenMobileKit

/// Deterministic in-memory Apple iCloud Keychain KEK store for `swift test` runs.
final class InMemoryCloudKeychainStore: CloudKeychainKEKStoring, @unchecked Sendable {
    private let lock = NSLock()
    private var items: [String: Data] = [:]

    func hasKEK(keyId: String) -> Bool {
        lock.withLock { items[keyId] != nil }
    }

    func storeKEK(keyId: String, kek32: Data, reason: String) async throws {
        guard kek32.count == 32 else { throw CloudBackupKeyError.invalidRootLength }
        lock.withLock { items[keyId] = kek32 }
    }

    func readKEK(keyId: String, reason: String) async throws -> Data {
        guard let data = lock.withLock({ items[keyId] }) else {
            throw CloudBackupKeyError.keychainNotFound
        }
        return data
    }

    func deleteKEK(keyId: String) {
        lock.withLock { _ = items.removeValue(forKey: keyId) }
    }

    var count: Int {
        lock.withLock { items.count }
    }
}

@Suite("iCloud Drive Shared Container & VHRNICBK1 Backup Key")
struct ICloudDriveSyncTests {
    @Test("Mode A (iCloud Keychain E2EE) backup key roundtrip, tamper rejection, and zero-secret Trust Card")
    func keychainBackupKeyRoundtripAndTamperRejection() throws {
        let primary = Data(repeating: 0x1A, count: 32)
        let secondary = Data(repeating: 0x2B, count: 32)

        let (env, kek) = try CloudBackupKeyService.sealKeychainBackupKey(
            primaryRoot: primary,
            secondaryRoot: secondary
        )
        #expect(env.format == "VHRNICBK1")
        #expect(env.mode == .icloudKeychainE2ee)
        #expect(env.cloudHalfHex == nil)
        #expect(env.vaultFingerprint.count == 12)

        let opened = try CloudBackupKeyService.openKeychainBackupKey(envelope: env, kek32: kek)
        #expect(opened.primaryRoot == primary)
        #expect(opened.secondaryRoot == secondary)

        // Wrong KEK fails Poly1305 authentication
        var badKek = kek
        badKek[0] ^= 0xFF
        #expect(throws: CloudBackupKeyError.authenticationFailed) {
            _ = try CloudBackupKeyService.openKeychainBackupKey(envelope: env, kek32: badKek)
        }

        // Tampering with AAD-bound vaultFingerprint fails authentication
        let tampered = CloudBackupKeyEnvelope(
            format: env.format,
            mode: env.mode,
            keyId: env.keyId,
            vaultFingerprint: "000000000000",
            createdAtUtc: env.createdAtUtc,
            cloudHalfHex: env.cloudHalfHex,
            nonceHex: env.nonceHex,
            wrappedRootsHex: env.wrappedRootsHex
        )
        #expect(throws: CloudBackupKeyError.authenticationFailed) {
            _ = try CloudBackupKeyService.openKeychainBackupKey(envelope: tampered, kek32: kek)
        }

        // Offline Trust Card contains strict zero-network CSP and zero raw key material
        let html = CloudBackupKeyService.renderTrustCardHTML(
            envelope: env,
            lastVerifiedUTC: "2026-12-16T04:00:00Z"
        )
        #expect(html.contains("default-src 'none'"))
        #expect(html.contains(env.vaultFingerprint))
        #expect(!html.contains(CloudBackupKeyService.hexEncode(kek)))
        #expect(!html.contains(CloudBackupKeyService.hexEncode(primary)))
    }

    @Test("Mode B (2-of-2 Split Zero-Apple) Crockford Base32 checksum, normalization, and isolation")
    func split2Of2BackupKeyRoundtripAndChecksum() throws {
        let primary = Data((0..<32).map { UInt8($0 + 1) })
        let secondary = Data((0..<32).map { UInt8(0xF0 - $0) })

        let (env, code) = try CloudBackupKeyService.sealSplitBackupKey(
            primaryRoot: primary,
            secondaryRoot: secondary
        )
        #expect(env.mode == .split2Of2ZeroApple)
        #expect(env.cloudHalfHex?.count == 64)
        #expect(code.hasPrefix("VHRN-K2-"))

        // Accepts lowercase and spaces instead of hyphens
        let normalizedInput = code.lowercased().replacingOccurrences(of: "-", with: " ")
        let opened = try CloudBackupKeyService.openSplitBackupKey(envelope: env, personalHalfCode: normalizedInput)
        #expect(opened.primaryRoot == primary)
        #expect(opened.secondaryRoot == secondary)

        // Single-character typo rejected by 16-bit BLAKE3 checksum
        var chars = Array(code)
        let lastIdx = chars.count - 1
        chars[lastIdx] = chars[lastIdx] == "A" ? "B" : "A"
        let typoCode = String(chars)
        #expect(throws: CloudBackupKeyError.self) {
            _ = try CloudBackupKeyService.openSplitBackupKey(envelope: env, personalHalfCode: typoCode)
        }
    }

    @Test("Shared iCloud Drive folder sync converges Mac/iPhone devices, propagates deletes, and leaks zero plaintext")
    @MainActor
    func multiDeviceICloudSyncRestoreAndDeletePropagation() async throws {
        let tmpRoot = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-icloud-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tmpRoot, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmpRoot) }

        let sharedCloudDir = tmpRoot.appending(path: "iCloud-Vahren", directoryHint: .isDirectory)
        let devASupport = tmpRoot.appending(path: "devA", directoryHint: .isDirectory)
        let devBSupport = tmpRoot.appending(path: "devB", directoryHint: .isDirectory)
        let sharedKeychain = InMemoryCloudKeychainStore()

        // Device A creates a vault, saves notes in both chambers, and turns on iCloud Drive Sync & Key
        let engineA = CryptoKitVaultEngine(
            fileURL: devASupport.appending(path: "vault.vhrn"),
            kdfIterations: 2_000
        )
        let storeA = SanctuaryStore(
            engine: engineA,
            keychain: KeychainKEKStore(directoryURL: devASupport),
            cloudKeychain: sharedKeychain,
            icloudFolderOverrideURL: sharedCloudDir,
            localSupportDirectory: devASupport
        )
        storeA.coldSanctuaryMode = false
        await storeA.createSanctuary(passphrase: "device-a-master-key", enableBiometrics: false)
        await storeA.saveQuickEntry(
            in: .myJournal,
            title: "Private Journal Note",
            body: "UNIQUE_ZERO_TRUST_BODY_7719",
            tags: ["private"]
        )
        await storeA.saveQuickEntry(
            in: .familyFolder,
            title: "Family Will Location",
            body: "UNIQUE_FAMILY_ESTATE_BODY_8821",
            tags: ["estate"]
        )
        let enabled = await storeA.enableICloudDriveSyncWithKeychain()
        #expect(enabled)
        #expect(sharedKeychain.count == 1)

        // Forensic check: ZERO plaintext titles or bodies appear anywhere inside the iCloud Drive folder
        let enumerator = FileManager.default.enumerator(at: sharedCloudDir, includingPropertiesForKeys: nil)
        while let fileURL = enumerator?.nextObject() as? URL {
            guard !fileURL.hasDirectoryPath, let raw = try? Data(contentsOf: fileURL) else { continue }
            let rawStr = String(decoding: raw, as: UTF8.self)
            #expect(!rawStr.contains("UNIQUE_ZERO_TRUST_BODY_7719"))
            #expect(!rawStr.contains("UNIQUE_FAMILY_ESTATE_BODY_8821"))
            #expect(!rawStr.contains("Private Journal Note"))
        }

        // Fresh Device B probes the shared container, restores in 1 tap via iCloud Keychain, and gets both notes!
        let engineB = CryptoKitVaultEngine(
            fileURL: devBSupport.appending(path: "vault.vhrn"),
            kdfIterations: 2_000
        )
        let storeB = SanctuaryStore(
            engine: engineB,
            keychain: KeychainKEKStore(directoryURL: devBSupport),
            cloudKeychain: sharedKeychain,
            icloudFolderOverrideURL: sharedCloudDir,
            localSupportDirectory: devBSupport
        )
        storeB.coldSanctuaryMode = false
        await storeB.refreshInitialization()
        #expect(storeB.icloudProbe.backupKeyFound)
        #expect(storeB.icloudProbe.backupKeyMode == .icloudKeychainE2ee)
        #expect(storeB.icloudProbe.keychainKeyAvailable)
        #expect(storeB.icloudProbe.frameCount == 2)

        let restored = await storeB.restoreFromICloudKeychain(enableBiometrics: false)
        #expect(restored)
        #expect(storeB.isUnlocked)
        #expect(storeB.journalEntries.count == 1)
        #expect(storeB.journalEntries[0].body == "UNIQUE_ZERO_TRUST_BODY_7719")
        #expect(storeB.familyEntries.count == 1)
        #expect(storeB.familyEntries[0].body == "UNIQUE_FAMILY_ESTATE_BODY_8821")

        // Device B edits the note cleanly and syncs back; Device A pulls the exact causal update with zero conflicts!
        var edited = storeB.journalEntries[0]
        edited.body = "UPDATED_ON_IPHONE_B_9933"
        await storeB.saveEntry(edited)
        await storeB.syncICloudDriveNow(silent: false)

        await storeA.syncICloudDriveNow(silent: false)
        #expect(storeA.journalEntries.count == 1)
        #expect(storeA.journalEntries[0].body == "UPDATED_ON_IPHONE_B_9933")
        #expect(storeA.lastICloudSyncReport?.conflictsCreated == 0)

        // Device A upgrades to Mode B (2-of-2 Split): Apple iCloud Keychain KEK is purged immediately
        let splitCode = await storeA.enableICloudDriveSyncWithSplitKey()
        #expect(splitCode?.hasPrefix("VHRN-K2-") == true)
        #expect(sharedKeychain.count == 0)

        // Device B deletes the note and syncs; Device A pulls the causal SoftDelete cleanly
        await storeB.deleteEntry(storeB.journalEntries[0])
        await storeB.syncICloudDriveNow(silent: false)
        await storeA.syncICloudDriveNow(silent: false)
        #expect(storeA.journalEntries.isEmpty)
    }

    @Test("Travel Decoy and Offline Phone (Cold Mode) are structurally barred from iCloud Drive sync")
    @MainActor
    func decoyAndOfflineModeCannotSyncToICloud() async throws {
        let tmpRoot = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-icloud-ban-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tmpRoot, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmpRoot) }

        let sharedCloudDir = tmpRoot.appending(path: "iCloud-Ban", directoryHint: .isDirectory)
        let sharedKeychain = InMemoryCloudKeychainStore()

        let engine = CryptoKitVaultEngine(
            fileURL: tmpRoot.appending(path: "vault.vhrn"),
            kdfIterations: 2_000
        )
        let store = SanctuaryStore(
            engine: engine,
            keychain: KeychainKEKStore(directoryURL: tmpRoot),
            cloudKeychain: sharedKeychain,
            icloudFolderOverrideURL: sharedCloudDir,
            localSupportDirectory: tmpRoot
        )
        store.coldSanctuaryMode = false
        await store.createSanctuary(passphrase: "real-sanctuary-pass", enableBiometrics: false)
        let decoyOk = await store.configureTravelDecoy(
            realPassphrase: "real-sanctuary-pass",
            decoyPassphrase: "travel-decoy-pass"
        )
        #expect(decoyOk)

        // Unlock Travel Decoy -> iCloud Drive sync MUST fail and write zero files
        await store.lock()
        await store.unlock(passphrase: "travel-decoy-pass")
        #expect(store.activeMode == .decoy)
        let decoySyncOk = await store.enableICloudDriveSyncWithKeychain()
        #expect(!decoySyncOk)
        #expect(sharedKeychain.count == 0)
        #expect(!FileManager.default.fileExists(atPath: sharedCloudDir.path(percentEncoded: false)))

        // Unlock Real vault and enable Offline Phone mode -> iCloud Drive sync MUST be blocked
        await store.lock()
        await store.unlock(passphrase: "real-sanctuary-pass")
        store.coldSanctuaryMode = true
        let coldSyncOk = await store.enableICloudDriveSyncWithKeychain()
        #expect(!coldSyncOk)
        #expect(sharedKeychain.count == 0)
        #expect(!FileManager.default.fileExists(atPath: sharedCloudDir.path(percentEncoded: false)))
        store.coldSanctuaryMode = false
    }

    @Test("Live Mac (Rust) <-> iPhone (Swift) shared iCloud folder interop when VAHREN_ICLOUD_INTEROP_DIR is set")
    @MainActor
    func liveRustSwiftICloudFolderInterop() async throws {
        let env = ProcessInfo.processInfo.environment
        guard let dirPath = env["VAHREN_ICLOUD_INTEROP_DIR"],
              let splitCode = env["VAHREN_ICLOUD_INTEROP_CODE"],
              !dirPath.isEmpty, !splitCode.isEmpty else {
            return
        }
        let sharedDir = URL(fileURLWithPath: dirPath, isDirectory: true)
        let iosTmp = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-interop-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: iosTmp, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: iosTmp) }

        let engine = CryptoKitVaultEngine(
            fileURL: iosTmp.appending(path: "vault.vhrn"),
            kdfIterations: 2_000
        )
        let store = SanctuaryStore(
            engine: engine,
            keychain: KeychainKEKStore(directoryURL: iosTmp),
            cloudKeychain: InMemoryCloudKeychainStore(),
            icloudFolderOverrideURL: sharedDir,
            localSupportDirectory: iosTmp
        )
        store.coldSanctuaryMode = false
        await store.refreshInitialization()
        #expect(store.icloudProbe.backupKeyFound)
        #expect(store.icloudProbe.backupKeyMode == .split2Of2ZeroApple)

        let ok = await store.restoreFromICloudSplitKey(personalHalfCode: splitCode, enableBiometrics: false)
        #expect(ok, "Swift failed restoring Rust-sealed VHRNICBK1 Backup Key: \(store.errorMessage ?? "unknown")")
        #expect(store.journalEntries.count == 1)
        #expect(store.journalEntries[0].title == "From Mac Rust")
        #expect(store.journalEntries[0].body == "MAC_RUST_INITIAL_BODY_4412")
        #expect(store.familyEntries.count == 1)
        #expect(store.familyEntries[0].title == "Family Binder Note")

        // Edit Mac's note cleanly on iPhone (tests byte-for-byte Rust<->Swift rev_hash causality!)
        var edited = store.journalEntries[0]
        edited.body = "EDITED_CAUSALLY_ON_IPHONE_SWIFT_8899"
        await store.saveEntry(edited)
        // Add a brand-new note written on iPhone
        await store.saveQuickEntry(
            in: .myJournal,
            title: "From iPhone Swift",
            body: "IPHONE_SWIFT_NEW_NOTE_5521",
            tags: ["mobile", "synced"]
        )
        await store.syncICloudDriveNow(silent: false)
        #expect(store.errorMessage == nil)
    }
}
