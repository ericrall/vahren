import SwiftUI

private struct VaultStarterPrompt: Identifiable {
    let id: String
    let title: String
    let draftTitle: String
    let draftBody: String
}

private let starterPrompts: [VaultStarterPrompt] = [
    VaultStarterPrompt(
        id: "decision",
        title: "Think through a decision",
        draftTitle: "Working Through a Decision",
        draftBody: "The choice in front of me:\n\nWhat I really want:\n\nOne clear next step:\n"
    ),
    VaultStarterPrompt(
        id: "health",
        title: "Health or appointment notes",
        draftTitle: "Health & Appointment Notes",
        draftBody: "Key notes:\n\nQuestions for my next visit:\n"
    ),
    VaultStarterPrompt(
        id: "records",
        title: "Vital personal record",
        draftTitle: "Personal Record",
        draftBody: ""
    ),
]

/// Minimalist encrypted Vault list with editorial empty state and progressive unlock of
/// Backup nudge and Optical QR scanning only when earned or opted into.
public struct QuickCaptureJournalView: View {
    @Bindable private var store: SanctuaryStore
    @State private var isComposing = false
    @State private var activeStarter: VaultStarterPrompt?
    @State private var showBackupPassphraseSheet = false
    @State private var showScanOpticalNote = false

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            Group {
                if store.journalEntries.isEmpty && store.searchQuery.isEmpty {
                    emptyVaultCanvas
                } else {
                    notesListView
                }
            }
            .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
            .navigationTitle("Vault")
            .toolbar {
                ToolbarItemGroup(placement: .primaryAction) {
                    if store.activeMode == .real && store.journey.showOpticalQRControls {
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
                UniversalQRScannerSheet(store: store) {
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
                        initialBody: tpl.draftBody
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

    private var emptyVaultCanvas: some View {
        ScrollView {
            VStack(spacing: 22) {
                Spacer(minLength: 48)

                VStack(spacing: 8) {
                    Text("Your private vault.")
                        .font(.system(.title, design: .serif).weight(.semibold))
                        .foregroundStyle(SanctuaryTheme.inkPrimary)

                    Text("Encrypted on this iPhone. Zero accounts, zero cloud.")
                        .font(.subheadline)
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                        .multilineTextAlignment(.center)
                }

                VStack(spacing: 10) {
                    ForEach(starterPrompts) { tpl in
                        Button {
                            activeStarter = tpl
                        } label: {
                            HStack {
                                Text(tpl.title)
                                    .font(.subheadline.weight(.medium))
                                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                                Spacer()
                                Image(systemName: "plus")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                            }
                            .padding(.horizontal, 16)
                            .padding(.vertical, 13)
                            .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                            .overlay(
                                RoundedRectangle(cornerRadius: 14, style: .continuous)
                                    .stroke(SanctuaryTheme.borderSubtle, lineWidth: 1)
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }

                Button {
                    isComposing = true
                } label: {
                    Label("Write a Note", systemImage: "square.and.pencil")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .tint(SanctuaryTheme.vaultGold)
            }
            .padding(.horizontal, 22)
            .padding(.bottom, 32)
        }
    }

    private var notesListView: some View {
        List {
            if store.activeMode == .real && store.coldSanctuaryMode && !store.radioMonitor.isNetworkActive {
                Section {
                    HStack(spacing: 10) {
                        Image(systemName: "airplane.circle.fill")
                            .font(.title3)
                            .foregroundStyle(SanctuaryTheme.familySage)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Offline Phone · All Radios Off")
                                .font(.subheadline.weight(.semibold))
                            Text("Move notes cleanly through the camera.")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        Spacer()
                        Button("Scan") {
                            showScanOpticalNote = true
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.small)
                    }
                }
            }

            if store.activeMode == .real && store.journey.showSafetyNudge && !store.coldSanctuaryMode {
                Section {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Keep your vault backed up?")
                            .font(.subheadline.weight(.semibold))
                            .foregroundStyle(SanctuaryTheme.inkPrimary)
                        Text("Turn on encrypted iCloud Backup or add a passphrase so you never lose your notes.")
                            .font(.caption)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                        HStack(spacing: 10) {
                            Button(store.isSyncingICloud ? "Setting up..." : "Turn On iCloud") {
                                Task { _ = await store.enableICloudDriveSyncWithKeychain() }
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(SanctuaryTheme.vaultGold)
                            .controlSize(.small)
                            .disabled(store.isSyncingICloud)

                            Button("Passphrase") {
                                showBackupPassphraseSheet = true
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.small)

                            Spacer()

                            Button("Not now") {
                                store.dismissedSafetyNudge = true
                            }
                            .font(.caption.weight(.medium))
                            .foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 4)
                }
                .listRowBackground(SanctuaryTheme.cardBackground)
            }

            if store.filteredVaultEntries.isEmpty {
                ContentUnavailableView.search(text: store.searchQuery)
            } else {
                ForEach(store.filteredVaultEntries) { entry in
                    NavigationLink {
                        EntryEditorView(store: store, chamber: .myJournal, existingEntry: entry)
                    } label: {
                        VStack(alignment: .leading, spacing: 5) {
                            Text(entry.title)
                                .font(.headline)
                                .foregroundStyle(SanctuaryTheme.inkPrimary)
                            if !entry.body.isEmpty {
                                Text(entry.body)
                                    .font(.subheadline)
                                    .foregroundStyle(SanctuaryTheme.inkSecondary)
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
        .scrollContentBackground(.hidden)
        .searchable(text: $store.searchQuery, prompt: "Search notes")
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
