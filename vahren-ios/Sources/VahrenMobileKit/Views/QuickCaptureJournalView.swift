import SwiftUI

/// Nightly quick-capture journal view optimized for effortless one-handed mobile writing.
public struct QuickCaptureJournalView: View {
    @Bindable private var store: SanctuaryStore
    @State private var isComposing = false
    @State private var draftTitle = ""
    @State private var draftBody = ""

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            List {
                if store.journalEntries.isEmpty {
                    ContentUnavailableView(
                        "A Quiet Page",
                        systemImage: "book.closed",
                        description: Text("Everything you write here stays locked for your eyes only — never shared, never trained on.")
                    )
                } else {
                    ForEach(store.journalEntries) { entry in
                        VStack(alignment: .leading, spacing: 6) {
                            Text(entry.title)
                                .font(.headline)
                                .foregroundStyle(.primary)
                            Text(entry.body)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .lineLimit(3)
                            Text(entry.updatedAt.formatted(date: .abbreviated, time: .shortened))
                                .font(.caption)
                                .foregroundStyle(.tertiary)
                        }
                        .padding(.vertical, 4)
                    }
                }
            }
            .navigationTitle("My Journal")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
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
            .sheet(isPresented: $isComposing) {
                NavigationStack {
                    Form {
                        TextField("Give this note a title…", text: $draftTitle)
                        TextEditor(text: $draftBody)
                            .frame(minHeight: 220)
                    }
                    .navigationTitle("New Private Note")
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") {
                                isComposing = false
                            }
                        }
                        ToolbarItem(placement: .confirmationAction) {
                            Button("Save Privately") {
                                let title = draftTitle
                                let body = draftBody
                                draftTitle = ""
                                draftBody = ""
                                isComposing = false
                                Task {
                                    await store.saveQuickEntry(
                                        in: .myJournal,
                                        title: title,
                                        body: body
                                    )
                                }
                            }
                            .disabled(
                                draftTitle.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty &&
                                draftBody.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            )
                        }
                    }
                }
            }
        }
    }
}
