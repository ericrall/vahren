import SwiftUI

/// Distraction-free multi-turn Private Chat conversation view.
/// Vault Memory and Attach Note unlock cleanly inside the `+` composer menu once Stage 4
/// (`store.journey.showVaultContextInChat`) is earned by saving at least one Vault note.
public struct PrivateChatDetailView: View {
    @Bindable private var store: SanctuaryStore
    private let threadId: String
    @State private var draftPrompt: String
    @State private var showPinNotesSheet = false
    @State private var savedMessageIds: Set<String> = []

    public init(store: SanctuaryStore, threadId: String, initialDraft: String = "") {
        self.store = store
        self.threadId = threadId
        _draftPrompt = State(initialValue: initialDraft)
    }

    private var thread: ChatThread? {
        store.chatThread(id: threadId)
    }

    private var isStreamingThisThread: Bool {
        store.isStreamingChat && store.streamingChatThreadId == threadId
    }

    public var body: some View {
        VStack(spacing: 0) {
            if let thread {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 18) {
                            if thread.payload.messages.isEmpty && !isStreamingThisThread {
                                VStack(spacing: 6) {
                                    Text("Ask anything privately.")
                                        .font(.system(.title3, design: .serif).weight(.semibold))
                                        .foregroundStyle(SanctuaryTheme.inkPrimary)
                                    Text("Runs offline on your device.")
                                        .font(.footnote)
                                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                                }
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 44)
                            }

                            ForEach(thread.payload.messages) { msg in
                                messageBubble(msg, threadId: thread.id)
                                    .id(msg.id)
                            }

                            if isStreamingThisThread {
                                streamingBubble
                                    .id("streaming-bubble")
                            }

                            if let err = store.errorMessage, !err.isEmpty {
                                Text(err)
                                    .font(.footnote)
                                    .foregroundStyle(.red)
                                    .padding(10)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(Color.red.opacity(0.08), in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                            }
                        }
                        .padding(.horizontal, 18)
                        .padding(.vertical, 16)
                    }
                    .onChange(of: thread.payload.messages.count) { _, _ in
                        if let lastId = thread.payload.messages.last?.id {
                            withAnimation(.easeOut(duration: 0.18)) {
                                proxy.scrollTo(lastId, anchor: .bottom)
                            }
                        }
                    }
                    .onChange(of: store.streamingChatText) { _, _ in
                        if isStreamingThisThread {
                            proxy.scrollTo("streaming-bubble", anchor: .bottom)
                        }
                    }
                }

                activeContextChips(thread: thread)
                composerBar(thread: thread)
            } else {
                ContentUnavailableView("Chat Deleted", systemImage: "bubble.left.and.exclamationmark.bubble.right")
            }
        }
        .background(SanctuaryTheme.paperBackground)
        .navigationTitle(thread?.title ?? "Chat")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .toolbar {
            if !store.coldSanctuaryMode && store.journey.showEngineSwitcher {
                ToolbarItem(placement: .primaryAction) {
                    Menu {
                        Button("On-Device iPhone AI", systemImage: "iphone") {
                            store.selectedChatTier = .appleFoundation
                        }
                        Button("Home Box LAN GPU", systemImage: "desktopcomputer") {
                            store.selectedChatTier = .homeBoxLan
                        }
                    } label: {
                        Label("Switch Engine", systemImage: "cpu")
                    }
                }
            }
        }
        .sheet(isPresented: $showPinNotesSheet) {
            if let thread {
                PinVaultNotesSheet(
                    notes: store.journalEntries,
                    initialSelection: Set(thread.payload.pinnedRecordIds)
                ) { updated in
                    Task {
                        await store.updateChatThreadSettings(
                            threadId: thread.id,
                            pinnedRecordIds: Array(updated).sorted()
                        )
                    }
                }
            }
        }
    }

    private func messageBubble(_ msg: ChatMessage, threadId: String) -> some View {
        let isUser = msg.role == .user
        return VStack(alignment: isUser ? .trailing : .leading, spacing: 6) {
            if isUser {
                Text(msg.content)
                    .font(.body)
                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                    .textSelection(.enabled)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 11)
                    .frame(maxWidth: 300, alignment: .leading)
                    .background(SanctuaryTheme.subtleFill, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    Text(LocalizedStringKey(msg.content))
                        .font(.body)
                        .foregroundStyle(SanctuaryTheme.inkPrimary)
                        .lineSpacing(3)
                        .textSelection(.enabled)

                    if !msg.citations.isEmpty {
                        ScrollView(.horizontal, showsIndicators: false) {
                            HStack(spacing: 6) {
                                ForEach(msg.citations) { cite in
                                    Label(cite.title, systemImage: "doc.text")
                                        .font(.caption2.weight(.medium))
                                        .lineLimit(1)
                                        .padding(.horizontal, 8)
                                        .padding(.vertical, 4)
                                        .background(SanctuaryTheme.cardBackground, in: Capsule())
                                        .overlay(Capsule().stroke(SanctuaryTheme.borderSubtle, lineWidth: 1))
                                        .foregroundStyle(SanctuaryTheme.familySage)
                                }
                            }
                        }
                        .padding(.top, 2)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                HStack(spacing: 12) {
                    Text(msg.model ?? "Local AI")
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    Spacer()
                    let isSaved = savedMessageIds.contains(msg.id)
                    Button(
                        isSaved ? "Saved to Vault" : "Save to Vault",
                        systemImage: isSaved ? "checkmark.circle.fill" : "bookmark"
                    ) {
                        Task {
                            if await store.promoteChatMessageToNote(
                                threadId: threadId,
                                messageId: msg.id
                            ) != nil {
                                savedMessageIds.insert(msg.id)
                            }
                        }
                    }
                    .font(.caption2.weight(.medium))
                    .foregroundStyle(isSaved ? SanctuaryTheme.familySage : SanctuaryTheme.vaultGold)
                    .buttonStyle(.plain)
                    .disabled(isSaved)
                }
                .padding(.top, 2)
            }
        }
        .frame(maxWidth: .infinity, alignment: isUser ? .trailing : .leading)
    }

    private var streamingBubble: some View {
        Group {
            if store.streamingChatText.isEmpty {
                HStack(spacing: 8) {
                    ProgressView()
                        .controlSize(.small)
                    Text("Thinking locally...")
                        .font(.subheadline)
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                }
            } else {
                Text(LocalizedStringKey(store.streamingChatText))
                    .font(.body)
                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                    .lineSpacing(3)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private func activeContextChips(thread: ChatThread) -> some View {
        let count = thread.payload.pinnedRecordIds.count
        if thread.payload.useVaultMemory || count > 0 {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    if thread.payload.useVaultMemory {
                        Button {
                            Task {
                                await store.updateChatThreadSettings(
                                    threadId: thread.id,
                                    useVaultMemory: false
                                )
                            }
                        } label: {
                            Label("Vault Memory On", systemImage: "checkmark.circle.fill")
                                .font(.caption.weight(.medium))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(SanctuaryTheme.familySage.opacity(0.14), in: Capsule())
                                .foregroundStyle(SanctuaryTheme.familySage)
                        }
                        .buttonStyle(.plain)
                    }
                    if count > 0 {
                        Button {
                            showPinNotesSheet = true
                        } label: {
                            Label("\(count) Vault Note\(count == 1 ? "" : "s") Attached", systemImage: "paperclip")
                                .font(.caption.weight(.medium))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(SanctuaryTheme.cardBackground, in: Capsule())
                                .overlay(Capsule().stroke(SanctuaryTheme.borderSubtle, lineWidth: 1))
                                .foregroundStyle(SanctuaryTheme.inkSecondary)
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 6)
            }
        }
    }

    private func composerBar(thread: ChatThread) -> some View {
        HStack(alignment: .bottom, spacing: 8) {
            if store.journey.showVaultContextInChat {
                Menu {
                    Button {
                        showPinNotesSheet = true
                    } label: {
                        Label("Attach Vault Note", systemImage: "paperclip")
                    }
                    Button {
                        Task {
                            await store.updateChatThreadSettings(
                                threadId: thread.id,
                                useVaultMemory: !thread.payload.useVaultMemory
                            )
                        }
                    } label: {
                        Label(
                            thread.payload.useVaultMemory ? "Turn Off Vault Memory" : "Turn On Vault Memory",
                            systemImage: "sparkles"
                        )
                    }
                } label: {
                    Image(systemName: "plus.circle.fill")
                        .font(.system(size: 28))
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                        .frame(minWidth: 36, minHeight: 36)
                }
                .accessibilityLabel("Add Vault context")
            }

            TextField("Ask anything privately...", text: $draftPrompt, axis: .vertical)
                .lineLimit(1...5)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 20, style: .continuous)
                        .stroke(SanctuaryTheme.borderSubtle, lineWidth: 1)
                )
                .disabled(isStreamingThisThread)

            if isStreamingThisThread {
                Button("Stop Generating", systemImage: "stop.circle.fill") {
                    store.stopChatStreaming()
                }
                .labelStyle(.iconOnly)
                .font(.system(size: 32))
                .foregroundStyle(.red)
            } else {
                let canSend = !draftPrompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                Button("Send Message", systemImage: "arrow.up.circle.fill") {
                    let message = draftPrompt
                    draftPrompt = ""
                    Task {
                        await store.sendChatMessage(threadId: thread.id, prompt: message)
                    }
                }
                .labelStyle(.iconOnly)
                .font(.system(size: 32))
                .foregroundStyle(canSend ? SanctuaryTheme.inkPrimary : .secondary.opacity(0.35))
                .disabled(!canSend)
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 8)
        .padding(.bottom, 12)
        .background(SanctuaryTheme.paperBackground)
    }
}

/// Modal picker allowing users to pin specific encrypted Vault Notes into volatile RAM for a chat.
private struct PinVaultNotesSheet: View {
    @Environment(\.dismiss) private var dismiss
    let notes: [JournalEntry]
    @State private var selectedIds: Set<String>
    let onApply: (Set<String>) -> Void

    init(
        notes: [JournalEntry],
        initialSelection: Set<String>,
        onApply: @escaping (Set<String>) -> Void
    ) {
        self.notes = notes
        _selectedIds = State(initialValue: initialSelection)
        self.onApply = onApply
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Text("Attached notes are decrypted strictly in volatile RAM for this conversation.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }

                Section("Vault Notes") {
                    ForEach(notes) { note in
                        Button {
                            if selectedIds.contains(note.id) {
                                selectedIds.remove(note.id)
                            } else {
                                selectedIds.insert(note.id)
                            }
                        } label: {
                            HStack {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(note.title)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(SanctuaryTheme.inkPrimary)
                                    Text(note.updatedAt, style: .date)
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                }
                                Spacer()
                                if selectedIds.contains(note.id) {
                                    Image(systemName: "checkmark.circle.fill")
                                        .foregroundStyle(SanctuaryTheme.familySage)
                                }
                            }
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .navigationTitle("Attach Vault Notes")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Apply") {
                        onApply(selectedIds)
                        dismiss()
                    }
                }
            }
        }
    }
}
