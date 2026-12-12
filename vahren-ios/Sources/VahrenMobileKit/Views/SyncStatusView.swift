import SwiftUI

/// Plain-English zero-knowledge sync & security overview for everyday iOS users.
public struct SyncStatusView: View {
    @Bindable private var store: SanctuaryStore

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            List {
                Section("Encrypted Sync (Mac + iPhone)") {
                    LabeledContent("Mode", value: store.syncStatus.modeLabel)
                    LabeledContent("Pending Encrypted Frames", value: "\(store.syncStatus.pendingEncryptedFrames)")
                    Label(
                        "Every synced update is locked in uniform 4 KiB encrypted blocks before leaving your iPhone — unreadable even to Vahren.",
                        systemImage: "checkmark.shield.fill"
                    )
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.familySage)
                }

                Section("Why Vahren Is Different") {
                    Label("Zero RSA · Quantum-ready local encryption", systemImage: "lock.shield")
                    Label("Private Journal & Family Folder use separate keys", systemImage: "key.horizontal")
                    Label("Built to never be sold, mined, or trained on", systemImage: "hand.raised.fill")
                }

                Section {
                    Button("Lock Sanctuary Now", systemImage: "lock.fill", role: .destructive) {
                        Task { await store.lock() }
                    }
                }
            }
            .navigationTitle("Sync & Privacy")
        }
    }
}
