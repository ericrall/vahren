import SwiftUI

/// Plain-English end-to-end encrypted blind-relay sync & privacy overview for iOS users.
public struct SyncStatusView: View {
    @Bindable private var store: SanctuaryStore

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            List {
                Section("Home Sanctuary Box / Blind Relay (Optional)") {
                    LabeledContent("Mode", value: store.syncStatus.modeLabel)
                    LabeledContent("Pending Encrypted Frames", value: "\(store.syncStatus.pendingEncryptedFrames)")
                    TextField("http://192.168.1.50:18770", text: $store.relayURL)
                        .autocorrectionDisabled()
                    Button(store.isProbingRelay ? "Checking…" : "Test Home Node Connection") {
                        Task { await store.probeConfiguredRelay() }
                    }
                    .disabled(store.isProbingRelay || store.relayURL.trimmingCharacters(in: .whitespaces).isEmpty)

                    if let health = store.relayHealth {
                        LabeledContent("Connected Node", value: "\(health.service) v\(health.version)")
                        LabeledContent("Stored Encrypted Frames", value: "\(health.framesCount)")
                    }
                    if let err = store.errorMessage {
                        Text(err)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                    Label(
                        "Synced updates are locked in uniform 4 KiB encrypted blocks before leaving your iPhone — your Home Node or relay sees zero plaintext.",
                        systemImage: "checkmark.shield.fill"
                    )
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.familySage)
                }

                Section("Privacy Boundaries") {
                    Label("100% offline by default · zero cloud account required", systemImage: "lock.shield")
                    Label("Private Journal & Family Folder use separate root keys", systemImage: "key.horizontal")
                    Label("Open-source Apache-2.0 · pre-audit preview", systemImage: "doc.text.magnifyingglass")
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
