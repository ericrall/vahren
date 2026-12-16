import SwiftUI

/// Primary landing tab for encrypted multi-turn Private AI Chat on iPhone.
/// Runs strictly on-device via Apple Foundation Models (iOS 26+) or offloads over LAN/Tailscale
/// to the user's own Home Box GPU, storing all conversations inside the uniform encrypted vault.
public struct PrivateChatView: View {
    @Bindable private var store: SanctuaryStore
    @State private var searchText = ""
    @State private var navigationPath: [String] = []
    @State private var pendingStarterPrompt: String?

    private struct StarterPrompt: Identifiable {
        let id: String
        let title: String
        let subtitle: String
        let prompt: String
    }

    private let starters: [StarterPrompt] = [
        StarterPrompt(
            id: "decision",
            title: "Think Through a Hard Decision",
            subtitle: "Weigh options candidly with zero cloud logs.",
            prompt: "Help me think through a difficult personal or career decision objectively. Ask me 3 sharp clarifying questions first."
        ),
        StarterPrompt(
            id: "visit",
            title: "Prep for a Doctor or Attorney",
            subtitle: "Organize key facts and questions before your appointment.",
            prompt: "Help me organize a clear timeline of facts and focused questions to bring to my upcoming appointment."
        ),
        StarterPrompt(
            id: "draft",
            title: "Draft & Brainstorm Privately",
            subtitle: "Work through raw ideas that never leave your hardware.",
            prompt: "I want to brainstorm freely on a confidential project. Help me turn rough notes into a clear one-page plan."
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

    private var activeTierSummary: String {
        if store.coldSanctuaryMode {
            return store.appleFoundationAvailability.isAvailable
                ? "Offline Phone · On-Device iPhone AI Ready"
                : "Offline Phone · Zero Network Radios"
        }
        switch store.selectedChatTier {
        case .homeBoxLan:
            if let hb = store.homeBoxAIStatus, hb.available {
                return "Home Box GPU · \(hb.activeModel ?? "Connected")"
            }
            return store.relayURL.isEmpty ? "Home Box GPU · Configure in Settings" : "Home Box GPU · Ready to Probe"
        default:
            return store.appleFoundationAvailability.isAvailable
                ? "On-Device iPhone AI · 100% Offline"
                : "On-Device AI Unavailable · Use Home Box or Mac Sync"
        }
    }

    public var body: some View {
        NavigationStack(path: $navigationPath) {
            List {
                Section {
                    tierHeaderCard
                }
                .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16))
                .listRowBackground(Color.clear)

                if let error = store.errorMessage, !error.isEmpty {
                    Section {
                        Text(error)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                }

                if filteredThreads.isEmpty {
                    Section {
                        emptyStateCard
                    }
                    .listRowInsets(EdgeInsets(top: 8, leading: 16, bottom: 12, trailing: 16))
                    .listRowBackground(Color.clear)
                } else {
                    Section("Encrypted Conversations (\(filteredThreads.count))") {
                        ForEach(filteredThreads) { thread in
                            NavigationLink(value: thread.id) {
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
            }
            .navigationTitle("Private Chat")
            .searchable(text: $searchText, prompt: "Search chats")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button("New Chat", systemImage: "square.and.pencil") {
                        Task {
                            pendingStarterPrompt = nil
                            if let created = await store.createChatThread() {
                                navigationPath.append(created.id)
                            }
                        }
                    }
                }
            }
            .navigationDestination(for: String.self) { threadId in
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
    }

    private var tierHeaderCard: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Circle()
                    .fill(isTierReady ? SanctuaryTheme.familySage : SanctuaryTheme.vaultGold)
                    .frame(width: 8, height: 8)
                Text(activeTierSummary)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.primary)
                Spacer()
                if !store.coldSanctuaryMode {
                    Menu {
                        Button {
                            store.selectedChatTier = .appleFoundation
                        } label: {
                            Label("On-Device iPhone AI (Offline)", systemImage: "iphone")
                        }
                        Button {
                            store.selectedChatTier = .homeBoxLan
                            if !store.relayURL.isEmpty && store.homeBoxAIStatus == nil {
                                Task { await store.probeHomeBoxAI() }
                            }
                        } label: {
                            Label("Home Box LAN GPU", systemImage: "desktopcomputer")
                        }
                    } label: {
                        Label("Engine", systemImage: "cpu")
                            .font(.caption.weight(.semibold))
                            .foregroundStyle(SanctuaryTheme.vaultGold)
                    }
                }
            }

            if store.selectedChatTier == .appleFoundation && !store.appleFoundationAvailability.isAvailable {
                Text(store.appleFoundationAvailability.detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else if store.selectedChatTier == .homeBoxLan && !store.coldSanctuaryMode {
                HStack(spacing: 10) {
                    Text(
                        store.relayURL.isEmpty
                            ? "Set your Home Box URL in Settings -> Home Box to run larger local models over Wi-Fi or Tailscale."
                            : "Home Box: \(store.relayURL)"
                    )
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    Spacer()
                    if !store.relayURL.isEmpty {
                        Button(store.isProbingHomeBoxAI ? "Checking..." : "Probe") {
                            Task { await store.probeHomeBoxAI() }
                        }
                        .font(.caption.weight(.semibold))
                        .buttonStyle(.bordered)
                        .disabled(store.isProbingHomeBoxAI)
                    }
                }
            }
        }
        .padding(14)
        .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    }

    private var isTierReady: Bool {
        if store.selectedChatTier == .homeBoxLan && !store.coldSanctuaryMode {
            return store.homeBoxAIStatus?.available == true
        }
        return store.appleFoundationAvailability.isAvailable
    }

    private var emptyStateCard: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("ENCRYPTED PRIVATE AI")
                .font(.caption2.weight(.bold))
                .tracking(0.8)
                .foregroundStyle(SanctuaryTheme.familySage)

            Text("Ask anything privately.")
                .font(.title2.weight(.bold))
                .foregroundStyle(.primary)

            Text("Conversations stay on your own hardware and sync end-to-end encrypted with Vahren on your Mac. Zero cloud logs and zero model training.")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            VStack(spacing: 8) {
                ForEach(starters) { starter in
                    Button {
                        Task {
                            pendingStarterPrompt = starter.prompt
                            if let created = await store.createChatThread() {
                                navigationPath.append(created.id)
                            }
                        }
                    } label: {
                        VStack(alignment: .leading, spacing: 3) {
                            Text(starter.title)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.primary)
                            Text(starter.subtitle)
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(12)
                        .background(SanctuaryTheme.paperBackground, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(18)
        .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
    }

    private func threadRow(_ thread: ChatThread) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(thread.title)
                    .font(.headline)
                    .lineLimit(1)
                Spacer()
                Text(thread.updatedAt, style: .relative)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
            }
            Text(thread.preview)
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .lineLimit(2)
            HStack(spacing: 6) {
                Text("\(thread.payload.messages.count) msg")
                    .font(.caption2.weight(.medium))
                    .padding(.horizontal, 7)
                    .padding(.vertical, 2)
                    .background(SanctuaryTheme.paperBackground, in: Capsule())
                    .foregroundStyle(.secondary)
                if let source = thread.sourceLabel {
                    Text(source)
                        .font(.caption2.weight(.semibold))
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(SanctuaryTheme.vaultGold.opacity(0.16), in: Capsule())
                        .foregroundStyle(SanctuaryTheme.vaultGold)
                }
                if thread.payload.useVaultMemory {
                    Label("Vault Memory", systemImage: "brain.head.profile")
                        .font(.caption2)
                        .foregroundStyle(SanctuaryTheme.familySage)
                }
            }
        }
        .padding(.vertical, 4)
    }
}
