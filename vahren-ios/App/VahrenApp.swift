import SwiftUI
import VahrenMobileKit

@main
struct VahrenApp: App {
    @State private var store = VahrenApp.makeInitialStore()

    var body: some Scene {
        WindowGroup {
            SanctuaryRootView(store: store, initialTab: VahrenApp.initialTab())
        }
    }

    private static func initialTab() -> Int {
        #if DEBUG
        if ProcessInfo.processInfo.arguments.contains("--vahren-demo-tab-mackey") { return 2 }
        if ProcessInfo.processInfo.arguments.contains("--vahren-demo-tab-settings") { return 3 }
        #endif
        return 0
    }

    @MainActor
    private static func makeInitialStore() -> SanctuaryStore {
        #if DEBUG
        if ProcessInfo.processInfo.arguments.contains("--vahren-demo-screenshots") {
            let demoEngine = InMemoryVaultEngine()
            let demoStore = SanctuaryStore(engine: demoEngine)
            if ProcessInfo.processInfo.arguments.contains("--vahren-demo-tab-mackey")
                || ProcessInfo.processInfo.arguments.contains("--vahren-demo-locked-paired") {
                demoStore.protectionLevel = .pairedPhone
            }
            Task { @MainActor in
                await demoStore.createSanctuary(passphrase: "demo-preview-pass")
                demoStore.showLinkMacOnboardingSheet = false
                await demoStore.saveQuickEntry(
                    in: .myJournal,
                    title: "Q3 Career Pivot & Board Questions",
                    body: "Key questions for Tuesday's conversation with counsel: equity vesting acceleration, non-solicitation boundaries, and timeline before announcing transition.",
                    tags: ["work", "counsel"]
                )
                await demoStore.saveQuickEntry(
                    in: .myJournal,
                    title: "Therapy Takeaways & Sleep Notes",
                    body: "Noticed far clearer focus after stepping away from evening screens. Follow up with Dr. Patel on lab results next Thursday.",
                    tags: ["health", "therapy"]
                )
                await demoStore.saveQuickEntry(
                    in: .myJournal,
                    title: "Book Outline: Chapter Four",
                    body: "Working draft on architectural permanence and why real ownership changes how honestly we write.",
                    tags: ["writing", "drafts"]
                )
                if ProcessInfo.processInfo.arguments.contains("--vahren-demo-tab-mackey") {
                    demoStore.protectionLevel = .pairedPhone
                    await demoStore.startMacPresenceBridge(port: 18771)
                }
                if ProcessInfo.processInfo.arguments.contains("--vahren-demo-locked")
                    || ProcessInfo.processInfo.arguments.contains("--vahren-demo-locked-paired") {
                    await demoStore.lock()
                }
            }
            return demoStore
        }
        #endif
        return SanctuaryStore(engine: CryptoKitVaultEngine())
    }
}
