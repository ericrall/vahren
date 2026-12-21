import SwiftUI

/// Borderless editorial note editor with optional progressive tags and contextual QR handoff.
public struct EntryEditorView: View {
    @Environment(\.dismiss) private var dismiss
    @Bindable private var store: SanctuaryStore
    private let existingEntry: JournalEntry?
    private let chamber: VaultChamber

    @State private var title: String
    @State private var bodyText: String
    @State private var tagsText: String
    @State private var showTagsField: Bool
    @State private var opticalNotePayload: Data?
    @State private var showOpticalSheet = false
    @State private var opticalError: String?

    public init(
        store: SanctuaryStore,
        chamber: VaultChamber = .myJournal,
        existingEntry: JournalEntry? = nil,
        initialTitle: String = "",
        initialBody: String = "",
        initialTags: [String] = []
    ) {
        self.store = store
        self.chamber = chamber
        self.existingEntry = existingEntry
        _title = State(initialValue: existingEntry?.title ?? initialTitle)
        _bodyText = State(initialValue: existingEntry?.body ?? initialBody)
        let tags = existingEntry?.tags ?? initialTags
        _tagsText = State(initialValue: tags.joined(separator: ", "))
        _showTagsField = State(initialValue: !tags.isEmpty)
    }

    private var isBlank: Bool {
        title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && bodyText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    private var wordCount: Int {
        bodyText.split { $0.isWhitespace || $0.isNewline }.count
    }

    public var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                TextField("Title", text: $title, axis: .vertical)
                    .font(.system(.title, design: .serif).weight(.semibold))
                    .foregroundStyle(SanctuaryTheme.inkPrimary)

                if showTagsField {
                    HStack(spacing: 8) {
                        Image(systemName: "tag")
                            .font(.caption)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                        TextField("Add tags (comma-separated)", text: $tagsText)
                            .font(.subheadline)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                            .autocorrectionDisabled()
                            #if os(iOS)
                            .textInputAutocapitalization(.never)
                            #endif
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(SanctuaryTheme.cardBackground, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
                } else {
                    Button {
                        showTagsField = true
                    } label: {
                        Label("Add tag", systemImage: "plus")
                            .font(.caption.weight(.medium))
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                    }
                    .buttonStyle(.plain)
                }

                Divider()
                    .overlay(SanctuaryTheme.borderSubtle)

                ZStack(alignment: .topLeading) {
                    if bodyText.isEmpty {
                        Text("Write freely...")
                            .font(.body)
                            .foregroundStyle(SanctuaryTheme.inkSecondary.opacity(0.55))
                            .padding(.top, 8)
                            .padding(.leading, 4)
                            .allowsHitTesting(false)
                    }
                    TextEditor(text: $bodyText)
                        .font(.body)
                        .foregroundStyle(SanctuaryTheme.inkPrimary)
                        .scrollContentBackground(.hidden)
                        .frame(minHeight: 360)
                }

                if let opticalError {
                    Label(opticalError, systemImage: "exclamationmark.triangle.fill")
                        .font(.footnote)
                        .foregroundStyle(.red)
                }

                HStack {
                    Text("\(wordCount) word\(wordCount == 1 ? "" : "s")")
                        .font(.caption2.monospacedDigit())
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                    Spacer()
                    if existingEntry != nil {
                        Text("Encrypted on device")
                            .font(.caption2)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                    }
                }
                .padding(.top, 4)
            }
            .padding(.horizontal, 20)
            .padding(.top, 16)
            .padding(.bottom, 32)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
        .navigationTitle(existingEntry == nil ? "New Note" : "")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .toolbar {
            if store.activeMode == .real && chamber == .myJournal && store.journey.showOpticalQRControls {
                ToolbarItem(placement: .secondaryAction) {
                    Button("Send via Camera QR", systemImage: "qrcode") {
                        sendCurrentNoteViaOpticalQR()
                    }
                    .disabled(isBlank)
                }
            }
            ToolbarItem(placement: .confirmationAction) {
                Button("Save") {
                    saveAndDismiss()
                }
                .fontWeight(.semibold)
                .disabled(isBlank)
            }
        }
        .onChange(of: opticalNotePayload) { _, payload in
            showOpticalSheet = payload != nil
        }
        .sheet(isPresented: $showOpticalSheet, onDismiss: {
            opticalNotePayload = nil
        }) {
            if let payload = opticalNotePayload {
                AnimatedOpticalQRPlayerSheet(
                    payload: payload,
                    title: "Send to Other Device",
                    subtitle: "Point your Mac camera or linked iPhone here. No Wi-Fi needed."
                ) {
                    showOpticalSheet = false
                    opticalNotePayload = nil
                }
            }
        }
    }

    private func sendCurrentNoteViaOpticalQR() {
        let cleanTags = tagsText
            .split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "#")).lowercased() }
            .filter { !$0.isEmpty }
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let finalTitle = trimmedTitle.isEmpty ? "Untitled Note" : trimmedTitle
        let note = JournalEntry(
            id: existingEntry?.id ?? UUID().uuidString.lowercased(),
            chamber: chamber,
            title: finalTitle,
            body: bodyText,
            tags: cleanTags,
            createdAt: existingEntry?.createdAt ?? Date(),
            updatedAt: Date()
        )
        opticalError = nil
        Task {
            do {
                opticalNotePayload = try await store.exportSingleNoteOpticalData(note)
            } catch {
                opticalError = error.localizedDescription
            }
        }
    }

    private func saveAndDismiss() {
        let cleanTags = tagsText
            .split(separator: ",")
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "#")).lowercased() }
            .filter { !$0.isEmpty }
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let finalTitle = trimmedTitle.isEmpty ? "Untitled Note" : trimmedTitle

        Task {
            if var updated = existingEntry {
                updated.title = finalTitle
                updated.body = bodyText
                updated.tags = cleanTags
                await store.saveEntry(updated)
            } else {
                await store.saveQuickEntry(
                    in: chamber,
                    title: finalTitle,
                    body: bodyText,
                    tags: cleanTags
                )
            }
            dismiss()
        }
    }
}
