import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Strictly volatile-RAM Ephemeral Chat view.
/// Zero disk writes, zero SQLite records, zero iCloud sync frames, instant Burn Now,
/// and automatic wipe whenever the vault locks.
public struct EphemeralChatView: View {
    @Bindable private var store: SanctuaryStore
    @State private var draftPrompt = ""

    public init(store: SanctuaryStore) {
        self.store = store
    }

    private var isStreamingEphemeral: Bool {
        store.isStreamingChat && store.streamingChatThreadId == SanctuaryStore.ephemeralStreamId
    }

    public var body: some View {
        VStack(spacing: 0) {
            ephemeralBanner

            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 18) {
                        if store.ephemeralMessages.isEmpty && !isStreamingEphemeral {
                            VStack(spacing: 8) {
                                Image(systemName: "flame.fill")
                                    .font(.title2)
                                    .foregroundStyle(SanctuaryTheme.vaultGold)
                                Text("Ephemeral Chat (RAM Only)")
                                    .font(.system(.title3, design: .serif).weight(.semibold))
                                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                                Text("Nothing typed here is written to your encrypted vault or synced to iCloud. Tap Burn Now or lock Vahren to erase immediately.")
                                    .font(.footnote)
                                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                                    .multilineTextAlignment(.center)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 44)
                            .padding(.horizontal, 16)
                        }

                        ForEach(store.ephemeralMessages) { msg in
                            messageBubble(msg)
                                .id(msg.id)
                        }

                        if isStreamingEphemeral {
                            streamingBubble
                                .id("ephemeral-streaming-bubble")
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
                .onChange(of: store.ephemeralMessages.count) { _, _ in
                    if let lastId = store.ephemeralMessages.last?.id {
                        withAnimation(.easeOut(duration: 0.18)) {
                            proxy.scrollTo(lastId, anchor: .bottom)
                        }
                    }
                }
                .onChange(of: store.streamingChatText) { _, _ in
                    if isStreamingEphemeral {
                        proxy.scrollTo("ephemeral-streaming-bubble", anchor: .bottom)
                    }
                }
            }

            if store.ephemeralUseVaultMemory {
                HStack {
                    Button {
                        store.ephemeralUseVaultMemory = false
                    } label: {
                        Label("Vault Memory On (Read-Only RAM)", systemImage: "checkmark.circle.fill")
                            .font(.caption.weight(.medium))
                            .padding(.horizontal, 10)
                            .padding(.vertical, 5)
                            .background(SanctuaryTheme.familySage.opacity(0.14), in: Capsule())
                            .foregroundStyle(SanctuaryTheme.familySage)
                    }
                    .buttonStyle(.plain)
                    Spacer()
                }
                .padding(.horizontal, 16)
                .padding(.bottom, 6)
            }

            composerBar
        }
        .background(SanctuaryTheme.paperBackground)
        .navigationTitle("Ephemeral Chat")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .toolbar {
            if !store.ephemeralMessages.isEmpty {
                ToolbarItem(placement: .primaryAction) {
                    Button("Burn Now", systemImage: "flame.fill", role: .destructive) {
                        #if canImport(UIKit)
                        UINotificationFeedbackGenerator().notificationOccurred(.warning)
                        #endif
                        store.burnEphemeralChat()
                    }
                }
            }
        }
    }

    private var ephemeralBanner: some View {
        HStack(spacing: 8) {
            Image(systemName: "flame.fill")
                .font(.caption.weight(.semibold))
                .foregroundStyle(SanctuaryTheme.vaultGold)
            Text("RAM Only: zero disk writes, zero sync.")
                .font(.caption.weight(.medium))
                .foregroundStyle(SanctuaryTheme.inkPrimary)
            Spacer()
            if !store.ephemeralMessages.isEmpty {
                Button("Burn") {
                    #if canImport(UIKit)
                    UINotificationFeedbackGenerator().notificationOccurred(.warning)
                    #endif
                    store.burnEphemeralChat()
                }
                .font(.caption.weight(.semibold))
                .foregroundStyle(.red)
                .buttonStyle(.plain)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 9)
        .background(SanctuaryTheme.vaultGold.opacity(0.12))
    }

    private func messageBubble(_ msg: ChatMessage) -> some View {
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
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)

                Text("\(msg.model ?? "Local AI") · Memory only")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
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
                    Text("Thinking locally in RAM...")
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

    private var composerBar: some View {
        HStack(alignment: .bottom, spacing: 8) {
            if store.journey.showVaultContextInChat {
                Button {
                    store.ephemeralUseVaultMemory.toggle()
                } label: {
                    Image(systemName: store.ephemeralUseVaultMemory ? "sparkles.rectangle.stack.fill" : "sparkles")
                        .font(.system(size: 22))
                        .foregroundStyle(store.ephemeralUseVaultMemory ? SanctuaryTheme.familySage : SanctuaryTheme.inkSecondary)
                        .frame(minWidth: 36, minHeight: 36)
                }
                .accessibilityLabel(store.ephemeralUseVaultMemory ? "Turn Off Read-Only Vault Memory" : "Turn On Read-Only Vault Memory")
            }

            TextField("Ask ephemerally (zero disk trace)...", text: $draftPrompt, axis: .vertical)
                .lineLimit(1...5)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 20, style: .continuous)
                        .stroke(SanctuaryTheme.vaultGold.opacity(0.45), lineWidth: 1)
                )
                .disabled(isStreamingEphemeral)

            if isStreamingEphemeral {
                Button("Stop Generating", systemImage: "stop.circle.fill") {
                    store.stopChatStreaming()
                }
                .labelStyle(.iconOnly)
                .font(.system(size: 32))
                .foregroundStyle(.red)
            } else {
                let canSend = !draftPrompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                Button("Send Ephemeral Message", systemImage: "arrow.up.circle.fill") {
                    let message = draftPrompt
                    draftPrompt = ""
                    Task {
                        await store.sendEphemeralMessage(prompt: message)
                    }
                }
                .labelStyle(.iconOnly)
                .font(.system(size: 32))
                .foregroundStyle(canSend ? SanctuaryTheme.vaultGold : .secondary.opacity(0.35))
                .disabled(!canSend)
            }
        }
        .padding(.horizontal, 14)
        .padding(.top, 8)
        .padding(.bottom, 12)
        .background(SanctuaryTheme.paperBackground)
    }
}
