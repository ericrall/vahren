import SwiftUI

/// Primary landing tab for encrypted multi-turn Private AI Chat on iPhone.
/// Opens directly to a centered editorial prompt canvas; engine switcher and safety net
/// unlock strictly after the user's primary actions.
public struct PrivateChatView: View {
    private enum ChatDestination: Hashable {
        case thread(String)
        case ephemeral
    }

    @Bindable private var store: SanctuaryStore
    @State private var searchText = ""
    @State private var navigationPath: [ChatDestination] = []
    @State private var pendingStarterPrompt: String?
    @State private var showBackupPassphraseSheet = false

    private struct StarterPrompt: Identifiable {
        let id: String
        let title: String
        let prompt: String
    }

    private let starters: [StarterPrompt] = [
        StarterPrompt(
            id: "decision",
            title: "Think through a decision",
            prompt: "Help me think through an important decision objectively. Ask me 3 sharp clarifying questions first."
        ),
        StarterPrompt(
            id: "visit",
            title: "Prep for an appointment",
            prompt: "Help me organize a clear timeline of facts and focused questions to bring to my upcoming appointment."
        ),
        StarterPrompt(
            id: "draft",
            title: "Draft a private note",
            prompt: "Help me turn my rough notes into a clear, structured one-page brief."
        ),
    ]

    public init(store: SanctuaryStore) {
        self.store = store
    }

    private var filteredThreads: [ChatThread] {
        let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return store.chatThreads }
        return store.chatThreads.filter {
            $0.title.lowercased().contains(q) || $0.preview.lowercased().contains(q)
        }
    }

    private var shouldShowEngineBanner: Bool {
        if store.journey.showEngineSwitcher { return true }
        if !store.appleFoundationAvailability.isAvailable { return true }
        return false
    }

    public var body: some View {
        NavigationStack(path: $navigationPath) {
            Group {
                if store.chatThreads.isEmpty {
                    emptyLandingCanvas
                } else {
                    threadsListView
                }
            }
            .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
            .navigationTitle("Chat")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button("Ephemeral Chat", systemImage: "flame") {
                        navigationPath.append(.ephemeral)
                    }
                }
                ToolbarItem(placement: .primaryAction) {
                    Button("New Chat", systemImage: "square.and.pencil") {
                        Task {
                            pendingStarterPrompt = nil
                            if let created = await store.createChatThread() {
                                navigationPath.append(.thread(created.id))
                            }
                        }
                    }
                }
            }
            .navigationDestination(for: ChatDestination.self) { dest in
                switch dest {
                case .ephemeral:
                    EphemeralChatView(store: store)
                case .thread(let threadId):
                    PrivateChatDetailView(
                        store: store,
                        threadId: threadId,
                        initialDraft: pendingStarterPrompt ?? ""
                    )
                    .onAppear {
                        pendingStarterPrompt = nil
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

    private var emptyLandingCanvas: some View {
        ScrollView {
            VStack(spacing: 22) {
                Spacer(minLength: 48)

                VStack(spacing: 8) {
                    Text("Ask anything privately.")
                        .font(.system(.title, design: .serif).weight(.semibold))
                        .foregroundStyle(SanctuaryTheme.inkPrimary)
                        .multilineTextAlignment(.center)

                    Text("Runs on your iPhone. Never leaves your hardware.")
                        .font(.subheadline)
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                        .multilineTextAlignment(.center)
                }

                VStack(spacing: 10) {
                    ForEach(starters) { starter in
                        Button {
                            Task {
                                pendingStarterPrompt = starter.prompt
                                if let created = await store.createChatThread() {
                                    navigationPath.append(.thread(created.id))
                                }
                            }
                        } label: {
                            HStack {
                                Text(starter.title)
                                    .font(.subheadline.weight(.medium))
                                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                                Spacer()
                                Image(systemName: "arrow.up.right")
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
                .padding(.top, 4)

                Button {
                    Task {
                        pendingStarterPrompt = nil
                        if let created = await store.createChatThread() {
                            navigationPath.append(.thread(created.id))
                        }
                    }
                } label: {
                    Label("Start a Private Chat", systemImage: "bubble.left.fill")
                        .font(.headline)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .tint(SanctuaryTheme.vaultGold)

                Button {
                    navigationPath.append(.ephemeral)
                } label: {
                    Label("Ephemeral Chat (RAM Only)", systemImage: "flame")
                        .font(.subheadline.weight(.medium))
                }
                .buttonStyle(.bordered)
                .controlSize(.regular)

                if shouldShowEngineBanner {
                    tierHeaderCard
                }
            }
            .padding(.horizontal, 22)
            .padding(.bottom, 32)
        }
    }

    private var threadsListView: some View {
        List {
            if store.journey.showSafetyNudge && !store.coldSanctuaryMode {
                Section {
                    safetyNudgeCard
                }
                .listRowBackground(SanctuaryTheme.cardBackground)
            }

            if shouldShowEngineBanner {
                Section {
                    tierHeaderCard
                }
                .listRowInsets(EdgeInsets(top: 6, leading: 16, bottom: 6, trailing: 16))
                .listRowBackground(Color.clear)
            }

            if let error = store.errorMessage, !error.isEmpty {
                Section {
                    Text(error)
                        .font(.footnote)
                        .foregroundStyle(.red)
                }
            }

            Section {
                ForEach(filteredThreads) { thread in
                    NavigationLink(value: ChatDestination.thread(thread.id)) {
                        threadRow(thread)
                    }
                    .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                        Button("Delete", systemImage: "trash", role: .destructive) {
                            Task { await store.deleteChatThread(id: thread.id) }
                        }
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .searchable(text: $searchText, prompt: "Search chats")
    }

    private var safetyNudgeCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Keep your vault backed up?")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(SanctuaryTheme.inkPrimary)
            Text("Your first private entry is saved on this iPhone. Turn on encrypted iCloud Backup or add a passphrase.")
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

    private var tierHeaderCard: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Circle()
                    .fill(isTierReady ? SanctuaryTheme.familySage : SanctuaryTheme.vaultGold)
                    .frame(width: 8, height: 8)
                Text(activeTierSummary)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                Spacer()
                if !store.coldSanctuaryMode && store.journey.showEngineSwitcher {
                    Menu {
                        Button("On-Device iPhone AI", systemImage: "iphone") {
                            store.selectedChatTier = .appleFoundation
                        }
                        Button("Home Box LAN GPU", systemImage: "desktopcomputer") {
                            store.selectedChatTier = .homeBoxLan
                            if !store.relayURL.isEmpty && store.homeBoxAIStatus == nil {
                                Task { await store.probeHomeBoxAI() }
                            }
                        }
                    } label: {
                        Label("Switch", systemImage: "cpu")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(SanctuaryTheme.vaultGold)
                    }
                }
            }

            if store.selectedChatTier == .appleFoundation && !store.appleFoundationAvailability.isAvailable {
                Text(store.appleFoundationAvailability.detail)
                    .font(.caption)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
            }
        }
        .padding(14)
        .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(SanctuaryTheme.borderSubtle, lineWidth: 1)
        )
    }

    private var activeTierSummary: String {
        if store.selectedChatTier == .homeBoxLan && !store.coldSanctuaryMode {
            if let hb = store.homeBoxAIStatus, hb.available {
                return "Home Box · \(hb.activeModel ?? "Connected")"
            }
            return "Home Box GPU"
        }
        return store.appleFoundationAvailability.isAvailable
            ? "Apple On-Device AI · Offline"
            : "On-Device AI Unavailable"
    }

    private var isTierReady: Bool {
        if store.selectedChatTier == .homeBoxLan && !store.coldSanctuaryMode {
            return store.homeBoxAIStatus?.available == true
        }
        return store.appleFoundationAvailability.isAvailable
    }

    private func threadRow(_ thread: ChatThread) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(thread.title)
                    .font(.headline)
                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                    .lineLimit(1)
                Spacer()
                Text(thread.updatedAt, style: .relative)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
            Text(thread.preview)
                .font(.subheadline)
                .foregroundStyle(SanctuaryTheme.inkSecondary)
                .lineLimit(2)
        }
        .padding(.vertical, 4)
    }
}
