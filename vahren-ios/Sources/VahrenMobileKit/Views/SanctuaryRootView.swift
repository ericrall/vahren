import SwiftUI

/// Top-level root view switching cleanly between the Lock Screen and the 3-tab Vault,
/// with automatic locking and Mac Presence Bridge teardown when backgrounded.
public struct SanctuaryRootView: View {
    @Environment(\.scenePhase) private var scenePhase
    @Bindable private var store: SanctuaryStore
    @State private var selectedTab: Int

    public init(store: SanctuaryStore, initialTab: Int = 0) {
        self.store = store
        _selectedTab = State(initialValue: initialTab)
    }

    public var body: some View {
        Group {
            if store.isUnlocked {
                TabView(selection: $selectedTab) {
                    Tab("My Vault", systemImage: "book.closed.fill", value: 0) {
                        QuickCaptureJournalView(store: store)
                    }
                    Tab("Mac Key", systemImage: "iphone.radiowaves.left.and.right", value: 1) {
                        MacPresenceView(store: store)
                    }
                    Tab("Settings", systemImage: "gearshape.fill", value: 2) {
                        SettingsView(store: store)
                    }
                }
                .tint(SanctuaryTheme.vaultGold)
            } else {
                LockScreenView(store: store)
            }
        }
        .task {
            await store.refreshInitialization()
        }
        .onChange(of: scenePhase) { _, newPhase in
            if newPhase == .background && store.isUnlocked {
                Task { await store.lock() }
            }
        }
    }
}
