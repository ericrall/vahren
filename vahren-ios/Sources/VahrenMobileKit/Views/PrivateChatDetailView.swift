import SwiftUI

/// Active multi-turn Private Chat conversation view with live token streaming,
/// in-RAM Vault Memory citations, pinned Vault Notes sheet, and Save-to-Vault promotion.
public struct PrivateChatDetailView: View {
    @Bindable private var store: SanctuaryStore
    private let threadId: String
    @State private var draftPrompt: String
    @State private var showPinNotesSheet = false
    @State private var copiedMessageId: String?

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
                        LazyVStack(alignment: .leading, spacing: 14) {
                            if thread.payload.messages.isEmpty && !isStreamingThisThread {
                                Text("Type below to start your encrypted conversation. Toggle Vault Memory or Attach Note below to ground replies strictly in volatile RAM.")
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                                    .padding(16)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                    .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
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
                        .padding(16)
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

                Divider()
                controlsBar(thread: thread)
                composerBar(thread: thread)
            } else {
                ContentUnavailableView("Chat Deleted", systemImage: "bubble.left.and.exclamationmark.bubble.right")
            }
        }
        .background(SanctuaryTheme.paperBackground)
        .navigationTitle(thread?.title ?? "Private Chat")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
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
            VStack(alignment: .leading, spacing: 8) {
                if isUser {
                    Text(msg.content)
                        .font(.body)
                        .foregroundStyle(.primary)
                        .textSelection(.enabled)
                } else {
                    Text(LocalizedStringKey(msg.content))
                        .font(.body)
                        .foregroundStyle(.primary)
                        .textSelection(.enabled)
                }

                if !msg.citations.isEmpty {
                    Divider()
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(msg.citations) { cite in
                            Label("Vault Source: \(cite.title)", systemImage: "doc.text")
                                .font(.caption2.weight(.medium))
                                .foregroundStyle(SanctuaryTheme.familySage)
                        }
                    }
                }
            }
            .padding(13)
            .frame(maxWidth: isUser ? 300 : .infinity, alignment: .leading)
            .background(
                isUser ? SanctuaryTheme.vaultGold.opacity(0.16) : SanctuaryTheme.cardBackground,
                in: RoundedRectangle(cornerRadius: 15, style: .continuous)
            )

            if !isUser {
                HStack(spacing: 12) {
                    Text("\(msg.model ?? "Local AI") · \(msg.tier?.displayLabel ?? "On-Device")")
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                    Spacer()
                    Button("Save to Vault", systemImage: "bookmark") {
                        Task {
                            _ = await store.promoteChatMessageToNote(
                                threadId: threadId,
                                messageId: msg.id
                            )
                        }
                    }
                    .font(.caption2.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.vaultGold)
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 4)
            }
        }
        .frame(maxWidth: .infinity, alignment: isUser ? .trailing : .leading)
    }

    private var streamingBubble: some View {
        VStack(alignment: .leading, spacing: 6) {
            Group {
                if store.streamingChatText.isEmpty {
                    HStack(spacing: 8) {
                        ProgressView()
                            .controlSize(.small)
                        Text("Thinking privately on your hardware...")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    Text(LocalizedStringKey(store.streamingChatText))
                        .font(.body)
                        .foregroundStyle(.primary)
                }
            }
            .padding(13)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 15, style: .continuous))
        }
    }

    private func controlsBar(thread: ChatThread) -> some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                Button {
                    Task {
                        await store.updateChatThreadSettings(
                            threadId: thread.id,
                            useVaultMemory: !thread.payload.useVaultMemory
                        )
                    }
                } label: {
                    Label(
                        thread.payload.useVaultMemory ? "Vault Memory On" : "Vault Memory",
                        systemImage: "brain.head.profile"
                    )
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(
                        thread.payload.useVaultMemory
                            ? SanctuaryTheme.familySage.opacity(0.18)
                            : SanctuaryTheme.cardBackground,
                        in: Capsule()
                    )
                    .foregroundStyle(thread.payload.useVaultMemory ? SanctuaryTheme.familySage : .secondary)
                }
                .buttonStyle(.plain)

                Button {
                    showPinNotesSheet = true
                } label: {
                    let count = thread.payload.pinnedRecordIds.count
                    Label(
                        count > 0 ? "Pinned Notes (\(count))" : "Attach Note",
                        systemImage: "paperclip"
                    )
                    .font(.caption.weight(.semibold))
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(
                        count > 0
                            ? SanctuaryTheme.vaultGold.opacity(0.18)
                            : SanctuaryTheme.cardBackground,
                        in: Capsule()
                    )
                    .foregroundStyle(count > 0 ? SanctuaryTheme.vaultGold : .secondary)
                }
                .buttonStyle(.plain)

                if !store.coldSanctuaryMode {
                    Menu {
                        Button("On-Device iPhone AI (Offline)") {
                            store.selectedChatTier = .appleFoundation
                        }
                        Button("Home Box LAN GPU") {
                            store.selectedChatTier = .homeBoxLan
                        }
                    } label: {
                        Label(
                            store.selectedChatTier == .homeBoxLan ? "Home Box GPU" : "iPhone AI",
                            systemImage: "cpu"
                        )
                        .font(.caption.weight(.semibold))
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(SanctuaryTheme.cardBackground, in: Capsule())
                        .foregroundStyle(.secondary)
                    }
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
        }
        .background(SanctuaryTheme.paperBackground)
    }

    private func composerBar(thread: ChatThread) -> some View {
        HStack(alignment: .bottom, spacing: 10) {
            TextField("Message Vahren Private AI...", text: $draftPrompt, axis: .vertical)
                .lineLimit(1...5)
                .padding(.horizontal, 12)
                .padding(.vertical, 9)
                .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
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
                .foregroundStyle(canSend ? SanctuaryTheme.vaultGold : .secondary.opacity(0.4))
                .disabled(!canSend)
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 4)
        .padding(.bottom, 10)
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
                    Text("Pinned notes are decrypted strictly in volatile RAM for this conversation. Zero disk indexes or temp files are ever written.")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }

                if notes.isEmpty {
                    Section {
                        Text("No notes in My Vault yet. Add a note in My Vault first.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                } else {
                    Section("My Vault Notes") {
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
                                            .foregroundStyle(.primary)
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
