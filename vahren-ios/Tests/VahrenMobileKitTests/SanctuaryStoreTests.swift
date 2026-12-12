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
}
