import Foundation

/// Wire-compatible health response returned by `vahren-relay` / `vahren-node` (`GET /v1/health`).
public struct RelayHealthPayload: Codable, Sendable, Equatable {
    public let service: String
    public let version: String
    public let streamsCount: Int
    public let framesCount: Int
    public let backupsCount: Int
    public let hsmGatesCount: Int
    public let pbeeSlotsCount: Int
    public let localAiReachable: Bool

    enum CodingKeys: String, CodingKey {
        case service
        case version
        case streamsCount = "streams_count"
        case framesCount = "frames_count"
        case backupsCount = "backups_count"
        case hsmGatesCount = "hsm_gates_count"
        case pbeeSlotsCount = "pbee_slots_count"
        case localAiReachable = "local_ai_reachable"
    }
}

/// Wire-compatible opaque 4 KiB-padded sync frame matching `vahren_sync::envelope::UniformSyncFrame`.
public struct OpaqueSyncFramePayload: Codable, Sendable, Equatable {
    public let streamId: [UInt8]
    public let seq: UInt64
    public let prevFrameHash: [UInt8]
    public let nonce: [UInt8]
    public let ciphertext: [UInt8]
    public let frameHash: [UInt8]

    enum CodingKeys: String, CodingKey {
        case streamId = "stream_id"
        case seq
        case prevFrameHash = "prev_frame_hash"
        case nonce
        case ciphertext
        case frameHash = "frame_hash"
    }

    public init(
        streamId: [UInt8],
        seq: UInt64,
        prevFrameHash: [UInt8],
        nonce: [UInt8],
        ciphertext: [UInt8],
        frameHash: [UInt8]
    ) {
        self.streamId = streamId
        self.seq = seq
        self.prevFrameHash = prevFrameHash
        self.nonce = nonce
        self.ciphertext = ciphertext
        self.frameHash = frameHash
    }
}

/// Wire-compatible backup receipt returned by `vahren-relay` / `vahren-node` (`PUT /v1/backups/{id}`).
public struct BackupReceiptPayload: Codable, Sendable, Equatable {
    public let backupIdHex: String
    public let bytes: Int
    public let sha256Hex: String
    public let uploadedAtUtc: String

    enum CodingKeys: String, CodingKey {
        case backupIdHex = "backup_id_hex"
        case bytes
        case sha256Hex = "sha256_hex"
        case uploadedAtUtc = "uploaded_at_utc"
    }
}

public enum RelayClientError: Error, LocalizedError, Sendable {
    case invalidURL
    case httpStatus(Int, String)

    public var errorDescription: String? {
        switch self {
        case .invalidURL:
            return "Enter a valid Home Sanctuary Box or blind relay URL (e.g. http://192.168.1.50:18770)."
        case let .httpStatus(code, body):
            return "Relay responded with HTTP \(code): \(body)"
        }
    }
}

/// Strictly opt-in async client speaking the `vahren-relay` / `vahren-node` blind E2EE wire protocol.
public struct RelaySyncClient: Sendable {
    private let session: URLSession

    public init(session: URLSession = .shared) {
        self.session = session
    }

    public static func normalizedBaseURL(_ raw: String) throws -> URL {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard let url = URL(string: trimmed),
              let scheme = url.scheme?.lowercased(),
              scheme == "http" || scheme == "https",
              url.host != nil else {
            throw RelayClientError.invalidURL
        }
        return url
    }

    public func checkHealth(baseURL rawURL: String) async throws -> RelayHealthPayload {
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/health")
        let (data, response) = try await session.data(from: endpoint)
        try Self.validateHTTP(response: response, data: data)
        return try JSONDecoder().decode(RelayHealthPayload.self, from: data)
    }

    public func pullFrames(
        baseURL rawURL: String,
        streamIdHex: String,
        afterSeq: UInt64 = 0
    ) async throws -> [OpaqueSyncFramePayload] {
        let base = try Self.normalizedBaseURL(rawURL)
        guard var components = URLComponents(
            url: base.appending(path: "v1/streams/\(streamIdHex)/frames"),
            resolvingAgainstBaseURL: false
        ) else {
            throw RelayClientError.invalidURL
        }
        components.queryItems = [URLQueryItem(name: "after", value: String(afterSeq))]
        guard let endpoint = components.url else {
            throw RelayClientError.invalidURL
        }
        let (data, response) = try await session.data(from: endpoint)
        try Self.validateHTTP(response: response, data: data)
        return try JSONDecoder().decode([OpaqueSyncFramePayload].self, from: data)
    }

    public func pushFrame(
        baseURL rawURL: String,
        streamIdHex: String,
        frame: OpaqueSyncFramePayload
    ) async throws -> UInt64 {
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/streams/\(streamIdHex)/frames")
        var req = URLRequest(url: endpoint)
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONEncoder().encode(frame)

        let (data, response) = try await session.data(for: req)
        try Self.validateHTTP(response: response, data: data)
        struct PushResp: Decodable { let seq: UInt64 }
        return try JSONDecoder().decode(PushResp.self, from: data).seq
    }

    public func putPbeeSlot(
        baseURL rawURL: String,
        slotHex: String,
        tokenBlob: Data
    ) async throws {
        try ProximityPresenceKey.validateSlotHex(slotHex)
        try ProximityPresenceKey.validateTokenBlob(tokenBlob)
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/pbee/\(slotHex)")
        var req = URLRequest(url: endpoint)
        req.httpMethod = "PUT"
        req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        req.httpBody = tokenBlob

        let (data, response) = try await session.data(for: req)
        try Self.validateHTTP(response: response, data: data)
    }

    public func getPbeeSlot(
        baseURL rawURL: String,
        slotHex: String
    ) async throws -> Data {
        try ProximityPresenceKey.validateSlotHex(slotHex)
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/pbee/\(slotHex)")
        let (data, response) = try await session.data(from: endpoint)
        try Self.validateHTTP(response: response, data: data)
        try ProximityPresenceKey.validateTokenBlob(data)
        return data
    }

    public func deletePbeeSlot(
        baseURL rawURL: String,
        slotHex: String
    ) async throws {
        try ProximityPresenceKey.validateSlotHex(slotHex)
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/pbee/\(slotHex)")
        var req = URLRequest(url: endpoint)
        req.httpMethod = "DELETE"
        let (data, response) = try await session.data(for: req)
        try Self.validateHTTP(response: response, data: data)
    }

    public func putBackup(
        baseURL rawURL: String,
        backupIdHex: String,
        blob: Data
    ) async throws -> BackupReceiptPayload {
        try ProximityPresenceKey.validateSlotHex(backupIdHex)
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/backups/\(backupIdHex)")
        var req = URLRequest(url: endpoint)
        req.httpMethod = "PUT"
        req.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        req.httpBody = blob
        let (data, response) = try await session.data(for: req)
        try Self.validateHTTP(response: response, data: data)
        return try JSONDecoder().decode(BackupReceiptPayload.self, from: data)
    }

    public func getBackup(
        baseURL rawURL: String,
        backupIdHex: String
    ) async throws -> Data {
        try ProximityPresenceKey.validateSlotHex(backupIdHex)
        let base = try Self.normalizedBaseURL(rawURL)
        let endpoint = base.appending(path: "v1/backups/\(backupIdHex)")
        let (data, response) = try await session.data(from: endpoint)
        try Self.validateHTTP(response: response, data: data)
        return data
    }

    private static func validateHTTP(response: URLResponse, data: Data) throws {
        guard let http = response as? HTTPURLResponse else {
            throw RelayClientError.httpStatus(0, "Non-HTTP response")
        }
        guard (200...299).contains(http.statusCode) else {
            let msg = String(data: data, encoding: .utf8) ?? ""
            throw RelayClientError.httpStatus(http.statusCode, msg)
        }
    }
}
