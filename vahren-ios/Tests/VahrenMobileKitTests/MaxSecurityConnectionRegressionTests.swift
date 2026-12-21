import Foundation
import Testing
@testable import VahrenMobileKit

@Suite("Mac-iPhone Connection & Application Support Path Regression Tests")
struct MaxSecurityConnectionRegressionTests {

    private func makeSpacedSupportDir(tag: String) throws -> URL {
        let dir = FileManager.default.temporaryDirectory
            .appending(path: "Vahren-\(tag)-\(UUID().uuidString)")
            .appending(path: "Application Support", directoryHint: .isDirectory)
            .appending(path: "Vahren", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    @Test("CryptoKitVaultEngine.isInitialized detects vault inside Application Support (space in path)")
    func vaultIsInitializedWithSpaceInPath() async throws {
        let dir = try makeSpacedSupportDir(tag: "init")
        defer { try? FileManager.default.removeItem(at: dir.deletingLastPathComponent().deletingLastPathComponent()) }

        let vaultURL = dir.appending(path: "vahren-ios-vault.vhrn")
        let engine = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        _ = try await engine.createSanctuaryWithRandomRoot()

        // Fresh engine simulating app relaunch
        let relaunched = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        let initialized = await relaunched.isInitialized()
        #expect(initialized == true, "Vault inside 'Application Support/Vahren' MUST be detected after relaunch")
    }

    @Test("KeychainKEKStore.isEnabled detects wrap file inside Application Support (space in path)")
    func keychainWrapIsEnabledWithSpaceInPath() throws {
        let dir = try makeSpacedSupportDir(tag: "kek")
        defer { try? FileManager.default.removeItem(at: dir.deletingLastPathComponent().deletingLastPathComponent()) }

        let wrapURL = dir.appending(path: "vahren-biowrap.vhrn")
        try Data(repeating: 0xAB, count: 60).write(to: wrapURL)

        let store = KeychainKEKStore(directoryURL: dir)
        #expect(store.isEnabled() == true, "Wrap file inside 'Application Support/Vahren' MUST be detected")
    }

    @Test("Re-linking while locked with the same primaryRoot preserves all 2-of-2 PBEE presenceSlots and passphrase")
    func relinkWhileLockedPreservesPresenceSlotsAndPassphrase() async throws {
        let dir = try makeSpacedSupportDir(tag: "relink")
        defer { try? FileManager.default.removeItem(at: dir.deletingLastPathComponent().deletingLastPathComponent()) }

        let vaultURL = dir.appending(path: "vahren-ios-vault.vhrn")
        let primaryRoot = Data((0..<32).map { UInt8($0) })
        let secondaryRoot = Data((32..<64).map { UInt8($0) })
        let slotHex = String(repeating: "a1", count: 32)
        let tokenBlob = Data("VHRNTK01".utf8) + Data(repeating: 0x42, count: 64)

        let engine1 = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        try await engine1.importVaultWithRoots(
            primaryRoot: primaryRoot,
            secondaryRoot: secondaryRoot,
            entries: [JournalEntry(chamber: .myJournal, title: "Existing Local Note", body: "Keep me")],
            relayURL: "http://192.168.1.99:18770",
            passphrase: "backup-passphrase-test"
        )
        try await engine1.putPresenceSlot(slotHex: slotHex, tokenBlob: tokenBlob)
        let countBefore = await engine1.presenceSlotCount()
        #expect(countBefore == 1)

        // Simulate app restart / lock where cachedPayload == nil, then re-linking with Mac using same root
        let engine2 = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        try await engine2.importVaultWithRoots(
            primaryRoot: primaryRoot,
            secondaryRoot: secondaryRoot,
            entries: [],
            relayURL: nil,
            passphrase: nil
        )

        let recoveredSlot = try await engine2.getPresenceSlot(slotHex: slotHex)
        #expect(recoveredSlot == tokenBlob, "2-of-2 PBEE slot MUST survive re-link while locked with same root")
        let preservedNotes = try await engine2.listEntries(in: .myJournal)
        #expect(preservedNotes.count == 1)
        let preservedRelay = await engine2.getRelayURL()
        #expect(preservedRelay == "http://192.168.1.99:18770")
        let preservedPass = await engine2.hasPassphrase()
        #expect(preservedPass == true, "Existing Backup Passphrase MUST survive re-link when incoming passphrase is nil")
    }

    @Test("LocalPresenceServer restarts cleanly on the same port without EADDRINUSE")
    func localPresenceServerQuickRestartOnSamePort() async throws {
        let engine = InMemoryVaultEngine()
        try await engine.createSanctuary(passphrase: "restart-test-pass")
        let server = LocalPresenceServer(engine: engine)
        let p1 = try await server.start(port: 0, advertiseBonjour: false)
        server.stop()
        let p2 = try await server.start(port: p1, advertiseBonjour: false)
        #expect(p2 == p1)
        server.stop()
    }

    @Test("Live Rust Mac <-> Swift iPhone pair-max, 2-of-2 split note, relaunch, and locked re-link E2E")
    @MainActor
    func liveRustMacToSwiftIphonePairMaxEndToEnd() async throws {
        let env = ProcessInfo.processInfo.environment
        guard let step1URI = env["VAHREN_LIVE_PAIRMAX_STEP1_URI"], !step1URI.isEmpty,
              let stateDirPath = env["VAHREN_LIVE_PAIRMAX_STATE_DIR"], !stateDirPath.isEmpty,
              let controlDirPath = env["VAHREN_LIVE_PAIRMAX_CONTROL_DIR"], !controlDirPath.isEmpty else {
            return
        }

        let stateDir = URL(fileURLWithPath: stateDirPath, isDirectory: true)
        let controlDir = URL(fileURLWithPath: controlDirPath, isDirectory: true)
        try FileManager.default.createDirectory(at: stateDir, withIntermediateDirectories: true)
        let vaultURL = stateDir.appending(path: "vahren-ios-vault.vhrn")
        let bridgePort = UInt16(env["VAHREN_LIVE_PAIRMAX_PORT"] ?? "0") ?? 0

        ConnectionDiagnosticsLog.shared.clear()

        // Helper to wait for a file in controlDir (max 25s)
        func waitForFile(_ name: String) async throws -> String {
            let target = controlDir.appending(path: name)
            for _ in 0..<500 {
                if FileManager.default.fileExists(atPath: target.path(percentEncoded: false)) {
                    return (try? String(contentsOf: target, encoding: .utf8)) ?? ""
                }
                try await Task.sleep(for: .milliseconds(50))
            }
            throw CancellationError()
        }

        func writeFlag(_ name: String, content: String = "ok") throws {
            let target = controlDir.appending(path: name)
            try Data(content.utf8).write(to: target, options: .atomic)
        }

        // Phase 1: Initial 1-scan Max Security link from Mac QR URI
        let engine1 = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        let store1 = SanctuaryStore(
            engine: engine1,
            keychain: KeychainKEKStore(directoryURL: stateDir),
            localSupportDirectory: stateDir
        )
        let linked1 = await store1.claimMaxSecurityMacLink(
            uri: step1URI,
            enableBiometrics: false,
            bridgePort: bridgePort,
            overrideHost: "127.0.0.1"
        )
        #expect(linked1 == true, "Phase 1 pair-max link failed: \(store1.errorMessage ?? "none")")
        #expect(store1.isMacBridgeRunning == true)
        #expect(store1.isMaxSecurityLinked == true)
        let actualPort: UInt16 = {
            if let urlStr = store1.macBridgeURL, let url = URL(string: urlStr), let p = url.port {
                return UInt16(p)
            }
            return bridgePort
        }()

        // Add a backup passphrase so Phase 2 exercises the full SanctuaryStore.unlock() lifecycle cleanly
        let passSaved = await store1.setInitialBackupPassphrase("test-backup-passphrase")
        #expect(passSaved == true)

        // Wait for Rust Mac to save 2-of-2 split note + chat, then signal lock + relaunch
        _ = try await waitForFile("phase2_lock_relaunch_unlock.flag")
        #expect(await engine1.presenceSlotCount() >= 2, "iPhone should hold both note and chat 2-of-2 slots")
        await store1.lock()

        // Phase 2: Fresh CryptoKitVaultEngine + SanctuaryStore simulating full app kill & relaunch
        let engine2 = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        let store2 = SanctuaryStore(
            engine: engine2,
            keychain: KeychainKEKStore(directoryURL: stateDir),
            localSupportDirectory: stateDir
        )
        await store2.refreshInitialization()
        #expect(store2.isInitialized == true, "Fresh instance MUST detect vault inside Application Support")
        #expect(store2.hasPassphrase == true)

        await store2.unlock(passphrase: "test-backup-passphrase")
        #expect(store2.isUnlocked == true, "Relaunched vault MUST unlock cleanly: \(store2.errorMessage ?? "none")")
        // Ensure bridge is listening on the exact port Mac expects
        await store2.startMacPresenceBridge(port: actualPort)
        #expect(store2.isMacBridgeRunning == true)

        // Background approver for Phase 2 note open
        let approver2 = Task { @MainActor in
            for _ in 0..<200 {
                if store2.pendingPresenceApproval != nil {
                    store2.approvePendingPresenceRequest()
                    return
                }
                try? await Task.sleep(for: .milliseconds(25))
            }
        }
        try writeFlag("phase2_ready.flag", content: "\(actualPort)")

        _ = try await waitForFile("phase3_lock.flag")
        await approver2.value
        await store2.lock()
        try writeFlag("phase3_locked.flag")

        // Phase 3: Fresh locked SanctuaryStore re-linking with Mac via a 2nd vahren://pair-max QR
        let step2URI = try await waitForFile("phase3_relink_uri.txt").trimmingCharacters(in: .whitespacesAndNewlines)
        let engine3 = CryptoKitVaultEngine(fileURL: vaultURL, kdfIterations: 1_000)
        let store3 = SanctuaryStore(
            engine: engine3,
            keychain: KeychainKEKStore(directoryURL: stateDir),
            localSupportDirectory: stateDir
        )
        await store3.refreshInitialization()
        #expect(store3.isInitialized == true)
        let relinked = await store3.claimMaxSecurityMacLink(
            uri: step2URI,
            enableBiometrics: false,
            bridgePort: actualPort,
            overrideHost: "127.0.0.1"
        )
        #expect(relinked == true, "Phase 3 locked re-link failed: \(store3.errorMessage ?? "none")")
        #expect(store3.hasPassphrase == true, "Backup passphrase MUST survive locked re-link")
        #expect(await engine3.presenceSlotCount() >= 2, "Original 2-of-2 PBEE slots MUST survive locked re-link")

        // Background approver for Phase 3 opening of the ORIGINAL 2-of-2 note!
        let approver3 = Task { @MainActor in
            for _ in 0..<200 {
                if store3.pendingPresenceApproval != nil {
                    store3.approvePendingPresenceRequest()
                    return
                }
                try? await Task.sleep(for: .milliseconds(25))
            }
        }

        _ = try await waitForFile("done.flag")
        await approver3.value
        let report = store3.copyableDiagnosticsReport()
        try writeFlag("ios_diagnostics.txt", content: report)
        await store3.lock()
    }
}
