import Foundation
#if canImport(FoundationModels)
import FoundationModels
#endif

/// On-device and LAN inference backends supported by Vahren on iOS.
public enum LocalModelBackendKind: String, Codable, Sendable, Equatable {
    case appleFoundation = "apple_foundation"
    case mlxSwift = "mlx_swift"
    case homeBoxLan = "home_box_lan"
}

/// Metadata describing an optional future on-device MLX Swift open-weight model (e.g. Qwen3 1.7B/4B)
/// pinned by immutable Hugging Face commit SHA and SHA-256 digest.
public struct LocalMLXModelDescriptor: Codable, Sendable, Equatable, Identifiable {
    public let id: String
    public let displayName: String
    public let commitSHA: String
    public let expectedSHA256: String
    public let approxBytes: UInt64

    public init(
        id: String,
        displayName: String,
        commitSHA: String,
        expectedSHA256: String,
        approxBytes: UInt64
    ) {
        self.id = id
        self.displayName = displayName
        self.commitSHA = commitSHA
        self.expectedSHA256 = expectedSHA256
        self.approxBytes = approxBytes
    }
}

/// Extension seam for future offline `mlx-swift` open-weight inference on iPhone (zero third-party
/// package dependencies required today; drop-in conformers implement streaming without altering UI).
public protocol LocalMLXEngineProtocol: Sendable {
    var availableModels: [LocalMLXModelDescriptor] { get }
    func isModelInstalled(_ modelId: String) async -> Bool
    func streamChat(
        modelId: String,
        systemPrompt: String,
        turns: [ChatTurnInput],
        onSnapshot: @Sendable (String) async -> Void
    ) async throws -> LocalChatCompletion
}

/// Single conversation turn passed to an on-device or Home Box LAN inference engine.
public struct ChatTurnInput: Codable, Sendable, Equatable {
    public let role: String
    public let content: String

    public init(role: String, content: String) {
        self.role = role
        self.content = content
    }
}

/// Completed assistant response returned by on-device Apple Foundation Models or Home Box LAN GPU.
public struct LocalChatCompletion: Sendable, Equatable {
    public let response: String
    public let model: String
    public let tier: ChatInferenceTier
    public let engine: String

    public init(response: String, model: String, tier: ChatInferenceTier, engine: String) {
        self.response = response
        self.model = model
        self.tier = tier
        self.engine = engine
    }
}

/// Response payload matching Rust `vahren_vault::local_ai::LocalAiStatus` returned by `GET /v1/ai/models`.
public struct HomeBoxAIModelsStatus: Codable, Sendable, Equatable {
    public let available: Bool
    public let endpoint: String
    public let activeModel: String?
    public let models: [String]
    public let detail: String

    enum CodingKeys: String, CodingKey {
        case available
        case endpoint
        case activeModel = "active_model"
        case models
        case detail
    }

    public init(
        available: Bool,
        endpoint: String,
        activeModel: String?,
        models: [String],
        detail: String
    ) {
        self.available = available
        self.endpoint = endpoint
        self.activeModel = activeModel
        self.models = models
        self.detail = detail
    }
}

public enum LocalChatError: LocalizedError, Sendable {
    case appleFoundationUnavailable(String)
    case homeBoxURLMissing
    case homeBoxInvalidURL
    case homeBoxBlockedInOfflineMode
    case decoyModeForbidden
    case homeBoxHTTPError(Int)
    case homeBoxStreamError(String)
    case emptyResponse

    public var errorDescription: String? {
        switch self {
        case .appleFoundationUnavailable(let detail):
            return detail
        case .homeBoxURLMissing:
            return "Set your Home Box LAN address in Settings -> Home Box before using Home Box GPU offload."
        case .homeBoxInvalidURL:
            return "Home Box address must be a valid http:// LAN or Tailscale URL."
        case .homeBoxBlockedInOfflineMode:
            return "Home Box LAN offload is blocked in Offline Phone mode. Use On-Device iPhone AI instead."
        case .decoyModeForbidden:
            return "Private Chat is unavailable in Travel Decoy mode."
        case .homeBoxHTTPError(let code):
            return "Home Box GPU returned HTTP \(code)."
        case .homeBoxStreamError(let message):
            return "Home Box GPU error: \(message)"
        case .emptyResponse:
            return "The local model returned an empty reply."
        }
    }
}

/// Pure-Swift volatile-RAM retriever over unlocked Vault Notes (zero disk index, zero temp files).
public enum InRAMVaultRetriever {
    private static let stopWords: Set<String> = [
        "the", "and", "for", "with", "that", "this", "from", "have", "your", "about",
        "into", "what", "when", "where", "which", "would", "could", "should", "there",
        "their", "been", "were", "will", "just", "than", "then", "also", "some", "more",
        "only", "very", "here", "make", "like", "know", "take", "over", "such", "does",
    ]

    public static func buildContext(
        entries: [JournalEntry],
        pinnedRecordIds: [String],
        query: String,
        useVaultMemory: Bool,
        maxChars: Int = 6_000
    ) -> (contextBlock: String, citations: [ChatCitation]) {
        let notes = entries.filter { !ChatThreadCodec.isChatEntry($0) }
        guard !notes.isEmpty else { return ("", []) }

        var blocks: [String] = []
        var citations: [ChatCitation] = []
        var usedChars = 0
        var seenIds: Set<String> = []

        func appendSource(note: JournalEntry, label: String, maxSnippetChars: Int) {
            guard !seenIds.contains(note.id), usedChars < maxChars else { return }
            let remaining = maxChars - usedChars
            guard remaining > 120 else { return }
            let trimmedBody = note.body.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmedBody.isEmpty else { return }
            let clip = String(trimmedBody.prefix(min(maxSnippetChars, remaining - 80)))
            let header = "[\(label): \(note.title)]"
            let block = "\(header)\n\(clip)"
            blocks.append(block)
            usedChars += block.count
            seenIds.insert(note.id)

            let shortSnippet = clip
                .components(separatedBy: .whitespacesAndNewlines)
                .filter { !$0.isEmpty }
                .joined(separator: " ")
            citations.append(ChatCitation(
                recordId: note.id,
                title: note.title,
                snippet: String(shortSnippet.prefix(140))
            ))
        }

        // 1. Explicitly pinned Vault Notes always take priority
        let notesById = Dictionary(uniqueKeysWithValues: notes.map { ($0.id, $0) })
        for pinId in pinnedRecordIds {
            if let pinned = notesById[pinId] {
                appendSource(note: pinned, label: "Pinned Vault Note", maxSnippetChars: 2_200)
            }
        }

        // 2. Optional in-RAM lexical relevance scan across My Vault
        if useVaultMemory {
            let queryTerms = tokenize(query)
            if !queryTerms.isEmpty {
                let scored: [(JournalEntry, Double)] = notes.compactMap { note in
                    guard !seenIds.contains(note.id) else { return nil }
                    let score = lexicalScore(queryTerms: queryTerms, note: note)
                    return score > 0 ? (note, score) : nil
                }
                .sorted { lhs, rhs in
                    if lhs.1 != rhs.1 { return lhs.1 > rhs.1 }
                    return lhs.0.updatedAt > rhs.0.updatedAt
                }
                for (note, _) in scored.prefix(4) {
                    appendSource(note: note, label: "Vault Memory", maxSnippetChars: 1_200)
                }
            }
        }

        return (blocks.joined(separator: "\n\n"), citations)
    }

    private static func tokenize(_ text: String) -> [String] {
        text.lowercased()
            .components(separatedBy: CharacterSet.alphanumerics.inverted)
            .filter { $0.count >= 3 && !stopWords.contains($0) }
    }

    private static func lexicalScore(queryTerms: [String], note: JournalEntry) -> Double {
        let titleTokens = Set(tokenize(note.title))
        let tagTokens = Set(note.tags.map { $0.lowercased() })
        let bodyTokens = tokenize(note.body)
        guard !bodyTokens.isEmpty || !titleTokens.isEmpty else { return 0 }

        var counts: [String: Int] = [:]
        for tok in bodyTokens {
            counts[tok, default: 0] += 1
        }
        let docLenNorm = max(1.0, log(Double(bodyTokens.count + 10)))
        var score = 0.0
        for term in Set(queryTerms) {
            if titleTokens.contains(term) { score += 3.0 }
            if tagTokens.contains(term) { score += 2.5 }
            if let tf = counts[term] {
                score += (Double(min(tf, 6)) * 1.4) / docLenNorm
            }
        }
        return score
    }
}

/// Strictly on-device Apple Foundation Models wrapper (`iOS 26+` / `macOS 26+`), explicitly bound to
/// `SystemLanguageModel.default` (never Private Cloud Compute) so it works 100% offline.
public enum AppleFoundationChatEngine {
    public struct Availability: Sendable, Equatable {
        public let isAvailable: Bool
        public let detail: String

        public init(isAvailable: Bool, detail: String) {
            self.isAvailable = isAvailable
            self.detail = detail
        }
    }

    public static func checkAvailability() -> Availability {
        #if canImport(FoundationModels)
        if #available(iOS 26.0, macOS 26.0, *) {
            switch SystemLanguageModel.default.availability {
            case .available:
                return Availability(
                    isAvailable: true,
                    detail: "On-device Apple Foundation Model is ready (100% offline)."
                )
            case .unavailable(let reason):
                return Availability(
                    isAvailable: false,
                    detail: "On-device Apple Foundation Model is unavailable on this device (\(String(describing: reason))). You can still use Home Box LAN GPU offload or sync chats from your Mac."
                )
            }
        }
        #endif
        return Availability(
            isAvailable: false,
            detail: "On-device Apple Foundation Models require iOS 26+ with Apple Intelligence hardware. You can still use Home Box LAN GPU offload or sync encrypted chats from your Mac."
        )
    }

    public static func streamChat(
        systemPrompt: String,
        turns: [ChatTurnInput],
        onSnapshot: @Sendable (String) async -> Void
    ) async throws -> LocalChatCompletion {
        #if canImport(FoundationModels)
        if #available(iOS 26.0, macOS 26.0, *) {
            let status = checkAvailability()
            guard status.isAvailable else {
                throw LocalChatError.appleFoundationUnavailable(status.detail)
            }
            let session = LanguageModelSession(
                model: SystemLanguageModel.default,
                instructions: systemPrompt
            )
            let composedPrompt = composeMultiTurnPrompt(turns)
            var latest = ""
            let stream = session.streamResponse(to: composedPrompt)
            for try await snapshot in stream {
                try Task.checkCancellation()
                latest = snapshot.content
                await onSnapshot(latest)
            }
            let trimmed = latest.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else {
                throw LocalChatError.emptyResponse
            }
            return LocalChatCompletion(
                response: trimmed,
                model: "Apple On-Device Model",
                tier: .appleFoundation,
                engine: "apple-foundation-models (offline)"
            )
        }
        #endif
        throw LocalChatError.appleFoundationUnavailable(checkAvailability().detail)
    }

    static func composeMultiTurnPrompt(_ turns: [ChatTurnInput]) -> String {
        guard turns.count > 1 else {
            return turns.last?.content ?? ""
        }
        let history = turns.dropLast().suffix(10)
        var parts: [String] = ["Conversation so far:"]
        for t in history {
            let speaker = t.role == "assistant" ? "Assistant" : "User"
            parts.append("\(speaker): \(t.content)")
        }
        if let latest = turns.last {
            parts.append("\nLatest message from User:\n\(latest.content)")
        }
        return parts.joined(separator: "\n")
    }
}

/// Streaming client for the user's own Home Box (`vahren-node` / `vahren-relay`) LAN GPU endpoints
/// (`GET /v1/ai/models` and NDJSON `POST /v1/ai/chat`).
public struct HomeBoxLANChatClient: Sendable {
    private let session: URLSession

    public init(session: URLSession = .shared) {
        self.session = session
    }

    public func probe(baseURL: String) async throws -> HomeBoxAIModelsStatus {
        let endpoint = try normalizedURL(baseURL: baseURL, path: "/v1/ai/models")
        var req = URLRequest(url: endpoint)
        req.httpMethod = "GET"
        req.timeoutInterval = 5
        let (data, response) = try await session.data(for: req)
        if let http = response as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
            throw LocalChatError.homeBoxHTTPError(http.statusCode)
        }
        return try JSONDecoder().decode(HomeBoxAIModelsStatus.self, from: data)
    }

    public func streamChat(
        baseURL: String,
        systemPrompt: String,
        turns: [ChatTurnInput],
        preferredModel: String? = nil,
        onSnapshot: @Sendable (String) async -> Void
    ) async throws -> LocalChatCompletion {
        let pqChannel = try await negotiatePQChannel(baseURL: baseURL)

        let endpoint = try normalizedURL(baseURL: baseURL, path: "/v1/ai/chat")
        var req = URLRequest(url: endpoint)
        req.httpMethod = "POST"
        req.timeoutInterval = 180

        struct WireRequest: Encodable {
            let system_prompt: String
            let model: String?
            let messages: [ChatTurnInput]
        }
        struct StreamLine: Decodable {
            let token: String?
            let done: Bool?
            let model: String?
            let engine: String?
            let error: String?
        }
        struct EncryptedStreamLine: Decodable {
            let seq: UInt64
            let nonce_b64: String
            let ct_b64: String
        }

        let plainBody = try JSONEncoder().encode(WireRequest(
            system_prompt: systemPrompt,
            model: preferredModel,
            messages: turns
        ))

        if let pqChannel {
            let sealed = try pqChannel.sealC2S(seq: 1, context: "POST /v1/ai/chat", plaintext: plainBody)
            req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
            req.setValue(pqChannel.sessionId, forHTTPHeaderField: "X-Vahren-PQ-Session")
            req.setValue("1", forHTTPHeaderField: "X-Vahren-PQ-Seq")
            req.setValue(sealed.nonce.base64EncodedString(), forHTTPHeaderField: "X-Vahren-PQ-Nonce")
            req.httpBody = sealed.ciphertext
        } else {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = plainBody
        }

        let (bytes, response) = try await session.bytes(for: req)
        if let http = response as? HTTPURLResponse {
            guard (200...299).contains(http.statusCode) else {
                throw LocalChatError.homeBoxHTTPError(http.statusCode)
            }
            if pqChannel != nil, http.value(forHTTPHeaderField: "X-Vahren-PQ-Encrypted") != "1" {
                throw LocalChatError.homeBoxStreamError("Home Box response was not PQ-encrypted after PQ handshake.")
            }
        }

        var accumulated = ""
        var resolvedModel = preferredModel ?? "home-box-llm"
        var resolvedEngine = "home-box-lan"
        var expectedSeq: UInt64 = 0

        for try await rawLine in bytes.lines {
            try Task.checkCancellation()
            let trimmed = rawLine.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty, let lineData = trimmed.data(using: .utf8) else { continue }

            let decodedJSONData: Data
            if let pqChannel {
                guard let enc = try? JSONDecoder().decode(EncryptedStreamLine.self, from: lineData),
                      enc.seq == expectedSeq,
                      let nonce = Data(base64Encoded: enc.nonce_b64),
                      nonce.count == 24,
                      let ct = Data(base64Encoded: enc.ct_b64) else {
                    throw LocalChatError.homeBoxStreamError("Corrupt or replayed PQ stream frame.")
                }
                expectedSeq += 1
                do {
                    decodedJSONData = try pqChannel.openS2C(
                        seq: enc.seq,
                        context: "POST /v1/ai/chat",
                        nonce: nonce,
                        ciphertext: ct
                    )
                } catch {
                    throw LocalChatError.homeBoxStreamError("Home Box PQ stream authentication failed.")
                }
            } else {
                decodedJSONData = lineData
            }

            guard let frame = try? JSONDecoder().decode(StreamLine.self, from: decodedJSONData) else { continue }
            if let err = frame.error, !err.isEmpty {
                throw LocalChatError.homeBoxStreamError(err)
            }
            if let tok = frame.token, !tok.isEmpty {
                accumulated += tok
                await onSnapshot(accumulated)
            }
            if frame.done == true {
                if let m = frame.model, !m.isEmpty { resolvedModel = m }
                if let e = frame.engine, !e.isEmpty { resolvedEngine = e }
                break
            }
        }

        let finalReply = accumulated.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !finalReply.isEmpty else {
            throw LocalChatError.emptyResponse
        }
        if let pqChannel, !resolvedEngine.contains("PQ") {
            resolvedEngine += " [PQ \(pqChannel.algorithm == .xwingMlKem1024 ? "X-Wing" : "X25519")]"
        }
        return LocalChatCompletion(
            response: finalReply,
            model: resolvedModel,
            tier: .homeBoxLan,
            engine: resolvedEngine
        )
    }

    private func negotiatePQChannel(baseURL: String) async throws -> PQChannelKeys? {
        struct PQKeyResp: Decodable {
            let key_id: String
            let kem_alg: String
            let x25519_pk_b64: String
            let mlkem1024_pk_b64: String?
        }
        struct PQHandshakeReq: Encodable {
            let key_id: String
            let kem_alg: String
            let x25519_ephemeral_pk_b64: String
            let mlkem1024_ct_b64: String?
        }
        struct PQHandshakeResp: Decodable {
            let pq_session_id: String
            let confirm_mac_hex: String
        }

        let keyURL = try normalizedURL(baseURL: baseURL, path: "/v1/pq/key")
        var keyReq = URLRequest(url: keyURL)
        keyReq.httpMethod = "GET"
        keyReq.timeoutInterval = 6
        let (keyData, keyResp) = try await session.data(for: keyReq)
        if let http = keyResp as? HTTPURLResponse {
            if http.statusCode == 404 {
                return nil
            }
            guard (200...299).contains(http.statusCode) else {
                throw LocalChatError.homeBoxHTTPError(http.statusCode)
            }
        }
        let parsedKey = try JSONDecoder().decode(PQKeyResp.self, from: keyData)
        guard let alg = HybridPQAlgorithm(rawValue: parsedKey.kem_alg),
              let xPk = Data(base64Encoded: parsedKey.x25519_pk_b64) else {
            throw LocalChatError.homeBoxStreamError("Invalid Home Box PQ public key.")
        }
        let mlPk = parsedKey.mlkem1024_pk_b64.flatMap { Data(base64Encoded: $0) }
        let peerPk = try HybridPQPublicKey(algorithm: alg, x25519PublicKey: xPk, mlkem1024PublicKey: mlPk)
        let enc = try HybridPQKEM.encapsulate(to: peerPk, psk: Data(repeating: 0, count: 32))

        let hsURL = try normalizedURL(baseURL: baseURL, path: "/v1/pq/handshake")
        var hsReq = URLRequest(url: hsURL)
        hsReq.httpMethod = "POST"
        hsReq.timeoutInterval = 6
        hsReq.setValue("application/json", forHTTPHeaderField: "Content-Type")
        hsReq.httpBody = try JSONEncoder().encode(PQHandshakeReq(
            key_id: parsedKey.key_id,
            kem_alg: enc.ciphertext.algorithm.rawValue,
            x25519_ephemeral_pk_b64: enc.ciphertext.x25519EphemeralPublicKey.base64EncodedString(),
            mlkem1024_ct_b64: enc.ciphertext.mlkem1024Ciphertext?.base64EncodedString()
        ))
        let (hsData, hsResp) = try await session.data(for: hsReq)
        if let http = hsResp as? HTTPURLResponse, !(200...299).contains(http.statusCode) {
            throw LocalChatError.homeBoxHTTPError(http.statusCode)
        }
        let parsedHS = try JSONDecoder().decode(PQHandshakeResp.self, from: hsData)
        let keys = PQChannelKeys(
            sessionKey: enc.sessionKey,
            sessionId: parsedHS.pq_session_id,
            algorithm: enc.ciphertext.algorithm
        )
        let expected = Array(keys.confirmMacHex.utf8)
        let actual = Array(parsedHS.confirm_mac_hex.lowercased().utf8)
        var diff: UInt8 = expected.count == actual.count ? 0 : 1
        for i in 0..<min(expected.count, actual.count) {
            diff |= expected[i] ^ actual[i]
        }
        guard diff == 0 else {
            throw LocalChatError.homeBoxStreamError("Home Box PQ handshake confirmation MAC mismatch.")
        }
        ConnectionDiagnosticsLog.shared.record(
            category: "ai",
            level: .info,
            "pq_lan_ai handshake alg=\(enc.ciphertext.algorithm.rawValue) ok"
        )
        return keys
    }

    private func normalizedURL(baseURL: String, path: String) throws -> URL {
        let trimmed = baseURL.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard !trimmed.isEmpty else { throw LocalChatError.homeBoxURLMissing }
        guard trimmed.lowercased().hasPrefix("http://") || trimmed.lowercased().hasPrefix("https://"),
              let url = URL(string: trimmed + path)
        else {
            throw LocalChatError.homeBoxInvalidURL
        }
        return url
    }
}
