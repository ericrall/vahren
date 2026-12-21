import SwiftUI

/// Separate Family Folder view backed by the isolated `EstateRoot` passed via Family Envelopes.
public struct FamilyFolderView: View {
    @Bindable private var store: SanctuaryStore
    @State private var isAdding = false
    @State private var draftTitle = ""
    @State private var draftBody = ""

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            List {
                Section {
                    Label(
                        "Only notes and PDFs in this folder unlock for your family via 3-of-5 Family Envelopes. Your personal journal stays sealed forever.",
                        systemImage: "heart.text.square"
                    )
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.familySage)
                }

                if store.familyEntries.isEmpty {
                    ContentUnavailableView(
                        "Family Folder Ready",
                        systemImage: "folder.badge.person.crop",
                        description: Text("Add essential contacts, insurance policies, wills, or letters for the people you love.")
                    )
                } else {
                    ForEach(store.familyEntries) { entry in
                        NavigationLink {
                            EntryEditorView(
                                store: store,
                                chamber: .familyFolder,
                                existingEntry: entry
                            )
                        } label: {
                            VStack(alignment: .leading, spacing: 6) {
                                Text(entry.title)
                                    .font(.headline)
                                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                                if !entry.body.isEmpty {
                                    Text(entry.body)
                                        .font(.subheadline)
                                        .foregroundStyle(.secondary)
                                        .lineLimit(3)
                                }
                            }
                            .padding(.vertical, 4)
                        }
                        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                            Button("Delete", systemImage: "trash", role: .destructive) {
                                Task { await store.deleteEntry(entry) }
                            }
                        }
                    }
                }
            }
            .navigationTitle("Family Folder")
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    Button("Add Family Note", systemImage: "plus") {
                        isAdding = true
                    }
                }
            }
            .sheet(isPresented: $isAdding) {
                NavigationStack {
                    Form {
                        TextField("Title (e.g. Insurance & Key Contacts)", text: $draftTitle)
                        TextEditor(text: $draftBody)
                            .frame(minHeight: 200)
                    }
                    .navigationTitle("Add to Family Folder")
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { isAdding = false }
                        }
                        ToolbarItem(placement: .confirmationAction) {
                            Button("Save") {
                                let t = draftTitle
                                let b = draftBody
                                draftTitle = ""
                                draftBody = ""
                                isAdding = false
                                Task {
                                    await store.saveQuickEntry(
                                        in: .familyFolder,
                                        title: t,
                                        body: b
                                    )
                                }
                            }
                            .disabled(
                                draftTitle.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                    && draftBody.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            )
                        }
                    }
                }
            }
        }
    }
}
