import SwiftUI

private struct VaultStarterTemplate: Identifiable {
    let id: String
    let title: String
    let subtitle: String
    let icon: String
    let draftTitle: String
    let draftBody: String
    let tags: [String]
}

private let starterTemplates: [VaultStarterTemplate] = [
    VaultStarterTemplate(
        id: "decision",
        title: "Major Decision & Candid Writing",
        subtitle: "Career pivots, creative drafts, or personal crossroads kept wholly on device.",
        icon: "pencil.line",
        draftTitle: "Working Through a Decision",
        draftBody: "The choice in front of me:\n\nWhat I really want (unedited):\n\nOne clear next step:\n",
        tags: ["decision", "clarity"]
    ),
    VaultStarterTemplate(
        id: "health",
        title: "Health & Therapy Notes",
        subtitle: "Session takeaways, symptoms, and questions for your next appointment.",
        icon: "heart.text.clipboard",
        draftTitle: "Health & Therapy Notes",
        draftBody: "Key patterns I noticed:\n\nQuestions for my next visit:\n",
        tags: ["health", "therapy"]
    ),
    VaultStarterTemplate(
        id: "counsel",
        title: "Sensitive Work or Legal Prep",
        subtitle: "Negotiation timelines, board notes, or questions for retained counsel.",
        icon: "doc.text.magnifyingglass",
        draftTitle: "Confidential Timeline",
        draftBody: "Key dates and facts:\n\nQuestions for my attorney or advisor:\n",
        tags: ["work", "confidential"]
    ),
    VaultStarterTemplate(
        id: "records",
        title: "Vital Personal Records",
        subtitle: "Account details, reference numbers, and personal notes off the cloud.",
        icon: "lock.doc",
        draftTitle: "Vital Personal Records",
        draftBody: "Key details kept privately on device:\n\n- \n",
        tags: ["records"]
    ),
]

/// Primary encrypted vault list supporting search, starter prompts, full editing, and deletion.
public struct QuickCaptureJournalView: View {
    @Bindable private var store: SanctuaryStore
    @State private var isComposing = false
    @State private var activeStarter: VaultStarterTemplate?
    @State private var showBackupPassphraseSheet = false
    @State private var dismissedSafetyBanner = false
    @State private var showScanOpticalNote = false

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            List {
                if store.activeMode == .real && store.coldSanctuaryMode && !store.radioMonitor.isNetworkActive {
                    Section {
                        HStack(spacing: 10) {
                            Image(systemName: "airplane.circle.fill")
                                .font(.title3)
                                .foregroundStyle(SanctuaryTheme.familySage)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Cold Phone Mode · Offline Kernel")
                                    .font(.subheadline.weight(.semibold))
                                Text("All network radios off. Exchange notes strictly via Optical QR.")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Scan QR") {
                                showScanOpticalNote = true
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)
                        }
                        .padding(.vertical, 2)
                    }
                }

                if store.activeMode == .real
                    && !store.hasPassphrase
                    && !store.journalEntries.isEmpty
                    && !dismissedSafetyBanner
                {
                    Section {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 10) {
                                Image(systemName: "key.shield.fill")
                                    .font(.title3)
                                    .foregroundStyle(SanctuaryTheme.vaultGold)
                                Text("Add a Backup Passphrase")
                                    .font(.headline)
                                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                            }
                            Text("Right now, only Face ID on this iPhone can open your vault. Add a backup passphrase so you never lose your notes if you switch phones or reset Face ID.")
                                .font(.footnote)
                                .foregroundStyle(SanctuaryTheme.inkSecondary)
                            HStack(spacing: 12) {
                                Button("Set Backup Passphrase") {
                                    showBackupPassphraseSheet = true
                                }
                                .buttonStyle(.borderedProminent)
                                .tint(SanctuaryTheme.vaultGold)
                                .controlSize(.small)

                                Button("Later") {
                                    dismissedSafetyBanner = true
                                }
                                .font(.footnote.weight(.medium))
                                .foregroundStyle(.secondary)
                            }
                        }
                        .padding(.vertical, 6)
                    }
                }

                if store.filteredVaultEntries.isEmpty {
                    if store.searchQuery.isEmpty {
                        Section {
                            VStack(alignment: .leading, spacing: 8) {
                                Text("Your private vault is ready.")
                                    .font(.headline)
                                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                                Text("Every entry is encrypted with 256-bit ChaCha20-Poly1305 directly on this iPhone. Pick a starting point or tap the compose button above.")
                                    .font(.subheadline)
                                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                            }
                            .padding(.vertical, 6)
                        }

                        Section("Starting Points") {
                            ForEach(starterTemplates) { tpl in
                                Button {
                                    activeStarter = tpl
                                } label: {
                                    HStack(alignment: .top, spacing: 12) {
                                        Image(systemName: tpl.icon)
                                            .font(.title3)
                                            .foregroundStyle(SanctuaryTheme.vaultGold)
                                            .frame(width: 28)
                                        VStack(alignment: .leading, spacing: 3) {
                                            Text(tpl.title)
                                                .font(.subheadline.weight(.semibold))
                                                .foregroundStyle(SanctuaryTheme.inkPrimary)
                                            Text(tpl.subtitle)
                                                .font(.caption)
                                                .foregroundStyle(SanctuaryTheme.inkSecondary)
                                        }
                                    }
                                    .padding(.vertical, 4)
                                }
                            }
                        }
                    } else {
                        ContentUnavailableView.search(text: store.searchQuery)
                    }
                } else {
                    ForEach(store.filteredVaultEntries) { entry in
                        NavigationLink {
                            EntryEditorView(store: store, chamber: .myJournal, existingEntry: entry)
                        } label: {
                            VStack(alignment: .leading, spacing: 6) {
                                Text(entry.title)
                                    .font(.headline)
                                    .foregroundStyle(.primary)
                                if !entry.body.isEmpty {
                                    Text(entry.body)
                                        .font(.subheadline)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(2)
                                }
                                HStack(spacing: 8) {
                                    Text(entry.updatedAt.formatted(date: .abbreviated, time: .shortened))
                                        .font(.caption)
                                        .foregroundStyle(.tertiary)
                                    if !entry.tags.isEmpty {
                                        Text(entry.tags.prefix(3).map { "#\($0)" }.joined(separator: " "))
                                            .font(.caption)
                                            .foregroundStyle(SanctuaryTheme.vaultGold)
                                    }
                                }
                            }
                            .padding(.vertical, 4)
                        }
                    }
                    .onDelete(perform: deleteEntries)
                }
            }
            .searchable(text: $store.searchQuery, prompt: "Search encrypted notes")
            .navigationTitle("My Vault")
            .toolbar {
                ToolbarItemGroup(placement: .primaryAction) {
                    if store.activeMode == .real {
                        Button("Scan Optical Note QR", systemImage: "qrcode.viewfinder") {
                            showScanOpticalNote = true
                        }
                    }
                    Button("New Note", systemImage: "square.and.pencil") {
                        isComposing = true
                    }
                }
                ToolbarItem(placement: .cancellationAction) {
                    Button("Lock", systemImage: "lock.fill") {
                        Task { await store.lock() }
                    }
                }
            }
            .sheet(isPresented: $showScanOpticalNote) {
                ScanOpticalNoteSheet(store: store) {
                    showScanOpticalNote = false
                }
            }
            .sheet(isPresented: $isComposing) {
                NavigationStack {
                    EntryEditorView(store: store, chamber: .myJournal)
                        .toolbar {
                            ToolbarItem(placement: .cancellationAction) {
                                Button("Cancel") { isComposing = false }
                            }
                        }
                }
            }
            .sheet(item: $activeStarter) { tpl in
                NavigationStack {
                    EntryEditorView(
                        store: store,
                        chamber: .myJournal,
                        initialTitle: tpl.draftTitle,
                        initialBody: tpl.draftBody,
                        initialTags: tpl.tags
                    )
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { activeStarter = nil }
                        }
                    }
                }
            }
            .sheet(isPresented: $showBackupPassphraseSheet) {
                NavigationStack {
                    ScrollView {
                        PassphraseSetupView(
                            store: store,
                            mode: .addBackupPassphrase(reason: nil),
                            onComplete: { showBackupPassphraseSheet = false }
                        )
                        .padding()
                    }
                    .navigationTitle("Backup Passphrase")
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.inline)
                    #endif
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { showBackupPassphraseSheet = false }
                        }
                    }
                }
            }
        }
    }

    private func deleteEntries(at offsets: IndexSet) {
        let targets = offsets.map { store.filteredVaultEntries[$0] }
        Task {
            for entry in targets {
                await store.deleteEntry(entry)
            }
        }
    }
}
