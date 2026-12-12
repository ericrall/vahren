import SwiftUI

/// Top-level root view switching cleanly between the Face ID Lock Screen and the 3-tab Sanctuary.
public struct SanctuaryRootView: View {
    @Bindable private var store: SanctuaryStore

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        Group {
            if store.isUnlocked {
                TabView {
                    Tab("My Journal", systemImage: "book.closed.fill") {
                        QuickCaptureJournalView(store: store)
                    }
                    Tab("Family Folder", systemImage: "folder.badge.person.crop") {
                        FamilyFolderView(store: store)
                    }
                    Tab("Sync & Privacy", systemImage: "checkmark.shield.fill") {
                        SyncStatusView(store: store)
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
    }
}
