import SwiftUI

/// Full-screen note editor supporting create, edit, and tag management.
public struct EntryEditorView: View {
    @Environment(\.dismiss) private var dismiss
    @Bindable private var store: SanctuaryStore
    private let existingEntry: JournalEntry?
    private let chamber: VaultChamber

    @State private var title: String
    @State private var bodyText: String
    @State private var tagsText: String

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
    }

    public var body: some View {
        Form {
            Section("Title") {
                TextField("Give this note a title...", text: $title)
                    .font(.headline)
            }

            Section("Tags (optional, comma-separated)") {
                TextField("health, work, personal", text: $tagsText)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.never)
                    #endif
            }

            Section("Private Note") {
                TextEditor(text: $bodyText)
                    .frame(minHeight: 240)
            }
        }
        .navigationTitle(existingEntry == nil ? "New Note" : "Edit Note")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button("Save") {
                    saveAndDismiss()
                }
                .disabled(
                    title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                        && bodyText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                )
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
