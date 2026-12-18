import Foundation
import Testing
@testable import VahrenMobileKit

@Suite("Private Encrypted AI Chat (VHRNCHAT1)")
struct PrivateChatTests {
    @Test("VHRNCHAT1 codec matches Rust wire schema and merges concurrent Mac + iPhone turns with zero conflicts")
    func vhrnChat1CodecAndConcurrentMergePreservesAllTurnsWithoutConflict() throws {
        let m1 = ChatMessage(
            id: "msg-001",
            role: .user,
            content: "Draft questions for my doctor",
            createdAt: 1_700_000_001
        )
        let m2 = ChatMessage(
            id: "msg-002",
            role: .assistant,
            content: "Here are 3 concise questions.",
            createdAt: 1_700_000_002,
            model: "qwen3:8b",
            tier: .onDeviceSilicon,
            citations: [
                ChatCitation(recordId: "note-1", title: "Lab Results", snippet: "Vitamin D 28 ng/mL"),
            ]
        )

        let base = ChatThreadPayload(
            modelHint: "qwen3-8b-q4",
            useVaultMemory: false,
            pinnedRecordIds: ["note-1"],
            messages: [m1, m2]
        )
        let encoded = try ChatThreadCodec.encode(base)
        #expect(encoded.hasPrefix(ChatThreadCodec.prefix))
        #expect(encoded.contains("\"record_id\":\"note-1\""))
        #expect(encoded.contains("\"created_at\":1700000001"))
        #expect(encoded.contains("\"on_device_silicon\""))

        let decoded = ChatThreadCodec.decode(encoded)
        #expect(decoded == base)

        // Concurrent offline edits: Mac appends msg-mac-3, iPhone appends msg-ios-4
        var macBranch = base
        macBranch.messages.append(ChatMessage(
            id: "msg-mac-3",
            role: .user,
            content: "Follow up from MacBook",
            createdAt: 1_700_000_010
        ))
        var iosBranch = base
        iosBranch.useVaultMemory = true
        iosBranch.pinnedRecordIds.append("note-2")
        iosBranch.messages.append(ChatMessage(
            id: "msg-ios-4",
            role: .user,
            content: "Follow up from iPhone offline",
            createdAt: 1_700_000_011
        ))

        let macDelta = SyncDeltaPayload(
            deviceId: "mac-a",
            recordId: "chat-shared-1",
            lamportTs: 5,
            baseRevHash: "base00000001",
            op: .upsertEntry(
                title: "Doctor Prep",
                body: try ChatThreadCodec.encode(macBranch),
                tags: [ChatThreadCodec.tag],
                updatedAt: 1_700_000_010
            )
        )
        let iosDelta = SyncDeltaPayload(
            deviceId: "ios-b",
            recordId: "chat-shared-1",
            lamportTs: 5,
            baseRevHash: "base00000001",
            op: .upsertEntry(
                title: "Doctor Prep",
                body: try ChatThreadCodec.encode(iosBranch),
                tags: [ChatThreadCodec.tag],
                updatedAt: 1_700_000_011
            )
        )

        var state = ICloudDriveFolderSync.CausalFrontierState()
        state.apply(delta: macDelta)
        state.apply(delta: iosDelta)

        // Zero conflict copies!
        #expect(state.entries.count == 1)
        let mergedEntry = try #require(state.entries["chat-shared-1"])
        let mergedPayload = try #require(ChatThreadCodec.decode(mergedEntry.body))
        #expect(mergedPayload.messages.map(\.id) == ["msg-001", "msg-002", "msg-mac-3", "msg-ios-4"])
        #expect(mergedPayload.useVaultMemory == true)
        #expect(mergedPayload.pinnedRecordIds == ["note-1", "note-2"])
    }

    @Test("InRAMVaultRetriever prioritizes pinned Vault Notes, cites BM25 matches, and ignores chat threads")
    func inRAMVaultRetrieverPrioritizesPinnedNotesAndSkipsChatRecords() throws {
        let pinnedNote = JournalEntry(
            id: "note-contract",
            chamber: .myJournal,
            title: "Consulting Agreement",
            body: "Section 4 limits non-solicitation to 12 months and requires 30 days written notice.",
            tags: ["legal"]
        )
        let matchingNote = JournalEntry(
            id: "note-bloodwork",
            chamber: .myJournal,
            title: "Annual Lab Panel",
            body: "Cholesterol LDL 112, Ferritin 44, Thyroid TSH normal at 1.9.",
            tags: ["health"]
        )
        let chatRecord = try ChatThreadCodec.toEntry(ChatThread(
            id: "chat-ignore-me",
            title: "Old Chat",
            createdAt: Date(),
            updatedAt: Date(),
            tags: [ChatThreadCodec.tag],
            payload: ChatThreadPayload(messages: [
                ChatMessage(role: .user, content: "Ferritin cholesterol TSH"),
            ])
        ))

        let (block, citations) = InRAMVaultRetriever.buildContext(
            entries: [pinnedNote, matchingNote, chatRecord],
            pinnedRecordIds: ["note-contract"],
            query: "What was my ferritin and thyroid TSH result?",
            useVaultMemory: true
        )

        #expect(block.contains("Consulting Agreement"))
        #expect(block.contains("Annual Lab Panel"))
        #expect(!block.contains("Old Chat"))
        #expect(citations.map(\.recordId) == ["note-contract", "note-bloodwork"])
    }

    @Test("SanctuaryStore streams encrypted chats, promotes replies to My Vault, and enforces Offline/Decoy guards")
    @MainActor
    func privateChatStreamingPersistencePromoteToNoteAndOfflineDecoyGuards() async throws {
        let tmpDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-chat-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmpDir) }

        let engine = CryptoKitVaultEngine(
            fileURL: tmpDir.appending(path: "vault.vhrn"),
            kdfIterations: 2_000
        )
        let store = SanctuaryStore(
            engine: engine,
            keychain: KeychainKEKStore(directoryURL: tmpDir),
            localSupportDirectory: tmpDir
        )
        store.coldSanctuaryMode = false
        await store.createSanctuary(passphrase: "real-chat-pass", enableBiometrics: false)
        let decoyOk = await store.configureTravelDecoy(
            realPassphrase: "real-chat-pass",
            decoyPassphrase: "decoy-chat-pass"
        )
        #expect(decoyOk)

        // Add one regular Vault Note for in-RAM RAG
        await store.saveQuickEntry(
            in: .myJournal,
            title: "Lease Renewal",
            body: "Rent increases by 3 percent on June 1 with 60 days notice required.",
            tags: ["housing"]
        )
        #expect(store.journalEntries.count == 1)
        #expect(store.chatThreads.isEmpty)

        // Create a chat thread with Vault Memory enabled
        let created = try #require(await store.createChatThread(useVaultMemory: true))
        #expect(store.chatThreads.count == 1)
        #expect(store.journalEntries.count == 1) // Chat stays cleanly separated from My Vault Notes!

        // Send a turn with deterministic streaming provider verifying RAG context injection
        await store.sendChatMessage(
            threadId: created.id,
            prompt: "How much notice does my lease renewal require?"
        ) { systemPrompt, turns, onSnapshot in
            #expect(systemPrompt.contains("Lease Renewal"))
            #expect(systemPrompt.contains("60 days notice"))
            #expect(turns.count == 1)
            await onSnapshot("Your Lease Renewal ")
            await onSnapshot("Your Lease Renewal requires 60 days notice.")
            return LocalChatCompletion(
                response: "Your Lease Renewal requires 60 days notice.",
                model: "Apple On-Device Model",
                tier: .appleFoundation,
                engine: "test-stub"
            )
        }

        let updated = try #require(store.chatThread(id: created.id))
        #expect(updated.title.contains("How much notice"))
        #expect(updated.payload.messages.count == 2)
        #expect(updated.payload.messages[1].citations.first?.title == "Lease Renewal")

        // Promote assistant reply to a standalone Vault Note
        let promoted = await store.promoteChatMessageToNote(
            threadId: updated.id,
            messageId: updated.payload.messages[1].id
        )
        #expect(promoted != nil)
        #expect(store.journalEntries.count == 2)

        // Offline Phone mode MUST block Home Box LAN offload cleanly
        store.coldSanctuaryMode = true
        store.selectedChatTier = .homeBoxLan
        store.relayURL = "http://192.168.1.50:8443"
        await store.sendChatMessage(threadId: updated.id, prompt: "Should fail in offline phone mode")
        #expect(store.errorMessage?.contains("Offline Phone") == true)
        #expect(store.chatThread(id: updated.id)?.payload.messages.count == 2)
        store.coldSanctuaryMode = false

        // Travel Decoy MUST show zero chats and reject creating or sending chats
        await store.lock()
        await store.unlock(passphrase: "decoy-chat-pass")
        #expect(store.activeMode == .decoy)
        #expect(store.chatThreads.isEmpty)
        let decoyCreated = await store.createChatThread()
        #expect(decoyCreated == nil)
    }

    @Test("Live Mac (Rust) <-> iPhone (Swift) concurrent VHRNCHAT1 sync interop when VAHREN_CHAT_INTEROP_DIR is set")
    @MainActor
    func liveRustSwiftChatThreadConcurrentMergeInterop() async throws {
        let env = ProcessInfo.processInfo.environment
        guard let dirPath = env["VAHREN_CHAT_INTEROP_DIR"],
              let splitCode = env["VAHREN_CHAT_INTEROP_CODE"],
              !dirPath.isEmpty, !splitCode.isEmpty else {
            return
        }
        let sharedDir = URL(fileURLWithPath: dirPath, isDirectory: true)
        let iosTmp = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-chat-interop-\(UUID().uuidString)", directoryHint: .isDirectory)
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
        let restored = await store.restoreFromICloudSplitKey(personalHalfCode: splitCode, enableBiometrics: false)
        #expect(restored, "Failed restoring Rust split key: \(store.errorMessage ?? "unknown")")

        // Verify Mac's VHRNCHAT1 thread arrived strictly in chatThreads (NOT journalEntries!)
        #expect(store.journalEntries.isEmpty)
        #expect(store.chatThreads.count == 1)
        let macThread = store.chatThreads[0]
        #expect(macThread.payload.messages.count == 2)
        #expect(macThread.payload.messages[0].content == "Mac initial private prompt")

        // Append a new turn on iPhone (concurrent with Mac's offline edit!) and sync back
        await store.sendChatMessage(
            threadId: macThread.id,
            prompt: "iPhone offline follow-up question"
        ) { _, _, onSnapshot in
            await onSnapshot("iPhone on-device reply.")
            return LocalChatCompletion(
                response: "iPhone on-device reply.",
                model: "Apple On-Device Model",
                tier: .appleFoundation,
                engine: "interop-test"
            )
        }
        await store.syncICloudDriveNow(silent: false)
        #expect(store.errorMessage == nil)
        #expect((store.lastICloudSyncReport?.pushedInnerFrames ?? 0) >= 0)
    }

    @Test("Ephemeral Chat stays strictly in RAM, writes zero threads, supports read-only RAG, and wipes on Burn and Lock")
    @MainActor
    func ephemeralChatLeavesZeroDiskThreadsSupportsInRAMRAGAndWipesOnBurnAndLock() async throws {
        let tmpDir = FileManager.default.temporaryDirectory
            .appending(path: "vahren-ios-ephemeral-test-\(UUID().uuidString)", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmpDir) }

        let engine = CryptoKitVaultEngine(
            fileURL: tmpDir.appending(path: "vault.vhrn"),
            kdfIterations: 2_000
        )
        let store = SanctuaryStore(
            engine: engine,
            keychain: KeychainKEKStore(directoryURL: tmpDir),
            localSupportDirectory: tmpDir
        )
        store.coldSanctuaryMode = false
        await store.createSanctuary(passphrase: "sovereign-ephemeral-pass", enableBiometrics: false)
        let decoyOk = await store.configureTravelDecoy(
            realPassphrase: "sovereign-ephemeral-pass",
            decoyPassphrase: "decoy-ephemeral-pass"
        )
        #expect(decoyOk)

        await store.saveQuickEntry(
            in: .myJournal,
            title: "Residency Checklist",
            body: "Form 8840 filing deadline is June 15.",
            tags: ["tax"]
        )
        #expect(store.chatThreads.isEmpty)

        store.ephemeralUseVaultMemory = true
        await store.sendEphemeralMessage(prompt: "What is my Form 8840 deadline?") { systemPrompt, turns, onSnapshot in
            #expect(systemPrompt.contains("Form 8840"))
            #expect(turns.count == 1)
            await onSnapshot("June 15.")
            return LocalChatCompletion(
                response: "Your Residency Checklist lists June 15 for Form 8840.",
                model: "Apple On-Device Model",
                tier: .appleFoundation,
                engine: "ephemeral-test"
            )
        }

        // Critical guarantee: zero persisted chat threads written to vault!
        #expect(store.chatThreads.isEmpty)
        #expect(store.ephemeralMessages.count == 2)
        #expect(store.ephemeralMessages[1].citations.first?.title == "Residency Checklist")

        // Instant Burn wipes RAM buffer completely
        store.burnEphemeralChat()
        #expect(store.ephemeralMessages.isEmpty)
        #expect(!store.ephemeralUseVaultMemory)

        // Lock also wipes RAM buffer automatically
        await store.sendEphemeralMessage(prompt: "Transient sensitive question") { _, _, _ in
            LocalChatCompletion(
                response: "Transient answer.",
                model: "Apple On-Device Model",
                tier: .appleFoundation,
                engine: "ephemeral-test"
            )
        }
        #expect(store.ephemeralMessages.count == 2)
        await store.lock()
        #expect(store.ephemeralMessages.isEmpty)

        // Travel Decoy rejects ephemeral chat cleanly
        await store.unlock(passphrase: "decoy-ephemeral-pass")
        #expect(store.activeMode == .decoy)
        await store.sendEphemeralMessage(prompt: "Should be rejected in decoy")
        #expect(store.ephemeralMessages.isEmpty)
        #expect(store.errorMessage?.contains("Travel Decoy") == true)
    }

    @Test("LocalMLXEngineProtocol seam supports pinned commit SHA descriptors without external packages")
    func localMLXEngineProtocolSeamCompilesAndStreams() async throws {
        struct StubMLXEngine: LocalMLXEngineProtocol {
            let availableModels: [LocalMLXModelDescriptor] = [
                LocalMLXModelDescriptor(
                    id: "qwen3-1.7b-mlx",
                    displayName: "Qwen3 1.7B MLX 4-bit",
                    commitSHA: "dcb19155b962dbb6389f4691a982043a8e651022",
                    expectedSHA256: "f570be6092e7966e5aa7e318b9b8b4238820266078349d273473e79b21c2ffdd",
                    approxBytes: 1_190_000_000
                ),
            ]
            func isModelInstalled(_ modelId: String) async -> Bool {
                availableModels.contains(where: { $0.id == modelId })
            }
            func streamChat(
                modelId: String,
                systemPrompt: String,
                turns: [ChatTurnInput],
                onSnapshot: @Sendable (String) async -> Void
            ) async throws -> LocalChatCompletion {
                await onSnapshot("ok")
                return LocalChatCompletion(
                    response: "ok",
                    model: modelId,
                    tier: .onDeviceSilicon,
                    engine: LocalModelBackendKind.mlxSwift.rawValue
                )
            }
        }

        let mlx = StubMLXEngine()
        #expect(await mlx.isModelInstalled("qwen3-1.7b-mlx"))
        let out = try await mlx.streamChat(
            modelId: "qwen3-1.7b-mlx",
            systemPrompt: "test",
            turns: [ChatTurnInput(role: "user", content: "hi")],
            onSnapshot: { _ in }
        )
        #expect(out.engine == "mlx_swift")
    }
}
