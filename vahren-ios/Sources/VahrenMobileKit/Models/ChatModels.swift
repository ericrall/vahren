import Foundation

/// Role of a single turn inside an encrypted `VHRNCHAT1` conversation thread.
/// Wire values match Rust `vahren_vault::chat::ChatRole` byte-for-byte.
public enum ChatRole: String, Codable, Sendable, Equatable {
    case user
    case assistant
    case system
}

/// Hardware execution tier recorded per assistant turn inside `VHRNCHAT1`.
/// Wire values match Rust `vahren_vault::chat::ChatInferenceTier` byte-for-byte.
public enum ChatInferenceTier: String, Codable, Sendable, Equatable, CaseIterable, Identifiable {
    case onDeviceSilicon = "on_device_silicon"
    case appleFoundation = "apple_foundation"
    case homeBoxLan = "home_box_lan"
    case confidentialBurst = "confidential_burst"
    case imported = "imported"

    public var id: String { rawValue }

    public var displayLabel: String {
        switch self {
        case .onDeviceSilicon: return "On-Device Silicon"
        case .appleFoundation: return "On-Device iPhone AI"
        case .homeBoxLan: return "Home Box LAN GPU"
        case .confidentialBurst: return "Confidential Burst"
        case .imported: return "Imported Offline"
        }
    }
}

/// Source citation referencing a private Vault Note used in volatile RAM during a chat turn.
public struct ChatCitation: Codable, Sendable, Equatable, Hashable, Identifiable {
    public let recordId: String
    public let title: String
    public let snippet: String

    public var id: String { recordId }

    enum CodingKeys: String, CodingKey {
        case recordId = "record_id"
        case title
        case snippet
    }

    public init(recordId: String, title: String, snippet: String) {
        self.recordId = recordId
        self.title = title
        self.snippet = snippet
    }
}

/// One message turn inside an encrypted `VHRNCHAT1` thread.
public struct ChatMessage: Codable, Sendable, Equatable, Identifiable {
    public let id: String
    public let role: ChatRole
    public let content: String
    public let createdAt: UInt64
    public let model: String?
    public let tier: ChatInferenceTier?
    public let citations: [ChatCitation]

    enum CodingKeys: String, CodingKey {
        case id
        case role
        case content
        case createdAt = "created_at"
        case model
        case tier
        case citations
    }

    public init(
        id: String = "msg-\(UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased())",
        role: ChatRole,
        content: String,
        createdAt: UInt64 = UInt64(Date().timeIntervalSince1970),
        model: String? = nil,
        tier: ChatInferenceTier? = nil,
        citations: [ChatCitation] = []
    ) {
        self.id = id
        self.role = role
        self.content = content
        self.createdAt = createdAt
        self.model = model
        self.tier = tier
        self.citations = citations
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        role = try c.decode(ChatRole.self, forKey: .role)
        content = try c.decode(String.self, forKey: .content)
        createdAt = try c.decode(UInt64.self, forKey: .createdAt)
        model = try c.decodeIfPresent(String.self, forKey: .model)
        tier = try c.decodeIfPresent(ChatInferenceTier.self, forKey: .tier)
        citations = try c.decodeIfPresent([ChatCitation].self, forKey: .citations) ?? []
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(id, forKey: .id)
        try c.encode(role, forKey: .role)
        try c.encode(content, forKey: .content)
        try c.encode(createdAt, forKey: .createdAt)
        try c.encodeIfPresent(model, forKey: .model)
        try c.encodeIfPresent(tier, forKey: .tier)
        if !citations.isEmpty {
            try c.encode(citations, forKey: .citations)
        }
    }
}

/// Encrypted JSON payload stored inside a `JournalEntry.body` with `<!--VHRNCHAT1-->` prefix.
public struct ChatThreadPayload: Codable, Sendable, Equatable {
    public var format: String
    public var modelHint: String?
    public var useVaultMemory: Bool
    public var pinnedRecordIds: [String]
    public var sourceExternalId: String?
    public var messages: [ChatMessage]

    enum CodingKeys: String, CodingKey {
        case format
        case modelHint = "model_hint"
        case useVaultMemory = "use_vault_memory"
        case pinnedRecordIds = "pinned_record_ids"
        case sourceExternalId = "source_external_id"
        case messages
    }

    public init(
        format: String = "VHRNCHAT1",
        modelHint: String? = nil,
        useVaultMemory: Bool = false,
        pinnedRecordIds: [String] = [],
        sourceExternalId: String? = nil,
        messages: [ChatMessage] = []
    ) {
        self.format = format
        self.modelHint = modelHint
        self.useVaultMemory = useVaultMemory
        self.pinnedRecordIds = pinnedRecordIds
        self.sourceExternalId = sourceExternalId
        self.messages = messages
    }

    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        format = try c.decodeIfPresent(String.self, forKey: .format) ?? "VHRNCHAT1"
        modelHint = try c.decodeIfPresent(String.self, forKey: .modelHint)
        useVaultMemory = try c.decodeIfPresent(Bool.self, forKey: .useVaultMemory) ?? false
        pinnedRecordIds = try c.decodeIfPresent([String].self, forKey: .pinnedRecordIds) ?? []
        sourceExternalId = try c.decodeIfPresent(String.self, forKey: .sourceExternalId)
        messages = try c.decodeIfPresent([ChatMessage].self, forKey: .messages) ?? []
    }

    public func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(format, forKey: .format)
        try c.encodeIfPresent(modelHint, forKey: .modelHint)
        try c.encode(useVaultMemory, forKey: .useVaultMemory)
        if !pinnedRecordIds.isEmpty {
            try c.encode(pinnedRecordIds, forKey: .pinnedRecordIds)
        }
        try c.encodeIfPresent(sourceExternalId, forKey: .sourceExternalId)
        try c.encode(messages, forKey: .messages)
    }
}

/// Decrypted Private Chat conversation thread projected from an encrypted `JournalEntry`.
public struct ChatThread: Identifiable, Sendable, Equatable {
    public let id: String
    public var title: String
    public let createdAt: Date
    public var updatedAt: Date
    public var tags: [String]
    public var payload: ChatThreadPayload

    public init(
        id: String,
        title: String,
        createdAt: Date,
        updatedAt: Date,
        tags: [String],
        payload: ChatThreadPayload
    ) {
        self.id = id
        self.title = title
        self.createdAt = createdAt
        self.updatedAt = updatedAt
        self.tags = tags
        self.payload = payload
    }

    public var preview: String {
        guard let last = payload.messages.last else { return "Empty chat" }
        let singleLine = last.content
            .components(separatedBy: .whitespacesAndNewlines)
            .filter { !$0.isEmpty }
            .joined(separator: " ")
        if singleLine.count <= 110 { return singleLine }
        return String(singleLine.prefix(110)) + "..."
    }

    public var sourceLabel: String? {
        if tags.contains("chatgpt") { return "ChatGPT" }
        if tags.contains("claude") { return "Claude" }
        return nil
    }
}

/// Codec & deterministic Mac <-> iPhone merge helpers for `VHRNCHAT1` chat records.
public enum ChatThreadCodec {
    public static let prefix = "<!--VHRNCHAT1-->"
    public static let tag = "__vahren_chat__"
    public static let recordIdPrefix = "chat-"

    public static func newThreadId() -> String {
        recordIdPrefix + UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
    }

    public static func isChatEntry(_ entry: JournalEntry) -> Bool {
        entry.id.hasPrefix(recordIdPrefix)
            || entry.tags.contains(tag)
            || entry.body.hasPrefix(prefix)
    }

    public static func encode(_ payload: ChatThreadPayload) throws -> String {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.withoutEscapingSlashes, .sortedKeys]
        let data = try encoder.encode(payload)
        guard let json = String(data: data, encoding: .utf8) else {
            throw CocoaError(.fileWriteInapplicableStringEncoding)
        }
        return prefix + json
    }

    public static func decode(_ body: String) -> ChatThreadPayload? {
        guard body.hasPrefix(prefix) else { return nil }
        let jsonStr = String(body.dropFirst(prefix.count))
        guard let data = jsonStr.data(using: .utf8) else { return nil }
        let decoded = try? JSONDecoder().decode(ChatThreadPayload.self, from: data)
        guard let payload = decoded, payload.format == "VHRNCHAT1" else { return nil }
        return payload
    }

    public static func fromEntry(_ entry: JournalEntry) -> ChatThread? {
        guard isChatEntry(entry) else { return nil }
        let payload = decode(entry.body) ?? ChatThreadPayload()
        return ChatThread(
            id: entry.id,
            title: entry.title,
            createdAt: entry.createdAt,
            updatedAt: entry.updatedAt,
            tags: entry.tags,
            payload: payload
        )
    }

    public static func toEntry(_ thread: ChatThread) throws -> JournalEntry {
        var tags = thread.tags
        if !tags.contains(tag) {
            tags.insert(tag, at: 0)
        }
        let body = try encode(thread.payload)
        return JournalEntry(
            id: thread.id,
            chamber: .myJournal,
            title: thread.title,
            body: body,
            tags: tags,
            createdAt: thread.createdAt,
            updatedAt: thread.updatedAt
        )
    }

    /// Deterministic union merge matching Rust `vahren_vault::chat::merge_chat_threads`:
    /// deduplicates messages by `id`, sorts chronologically by `(createdAt, id)`, and unions pins.
    public static func mergeThreads(
        primary: ChatThreadPayload,
        secondary: ChatThreadPayload
    ) -> ChatThreadPayload {
        var byId: [String: ChatMessage] = [:]
        for msg in secondary.messages {
            byId[msg.id] = msg
        }
        for msg in primary.messages {
            byId[msg.id] = msg
        }
        let mergedMessages = byId.values.sorted { lhs, rhs in
            if lhs.createdAt != rhs.createdAt {
                return lhs.createdAt < rhs.createdAt
            }
            return lhs.id < rhs.id
        }
        let mergedPins = Array(Set(primary.pinnedRecordIds).union(secondary.pinnedRecordIds)).sorted()
        return ChatThreadPayload(
            format: "VHRNCHAT1",
            modelHint: primary.modelHint ?? secondary.modelHint,
            useVaultMemory: primary.useVaultMemory || secondary.useVaultMemory,
            pinnedRecordIds: mergedPins,
            sourceExternalId: primary.sourceExternalId ?? secondary.sourceExternalId,
            messages: mergedMessages
        )
    }

    public static func tryMergeChatBodies(primary: String, secondary: String) -> String? {
        guard let a = decode(primary), let b = decode(secondary) else { return nil }
        let merged = mergeThreads(primary: a, secondary: b)
        return try? encode(merged)
    }

    public static func deriveTitle(from prompt: String) -> String {
        let collapsed = prompt
            .components(separatedBy: .whitespacesAndNewlines)
            .filter { !$0.isEmpty }
            .joined(separator: " ")
        guard !collapsed.isEmpty else { return "New Private Chat" }
        if collapsed.count <= 52 { return collapsed }
        return String(collapsed.prefix(52)).trimmingCharacters(in: .whitespaces) + "..."
    }
}
