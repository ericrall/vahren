import CommonCrypto
import CryptoKit
import Foundation
import Network
import Security

/// Portable cross-platform Real vault payload shared across iPhone <-> iPhone and Mac <-> iPhone
/// transfers. Travel Decoy entries are strictly excluded from all transfers and Home Box backups.
public struct TransferredEntry: Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let body: String
    public let tags: [String]
    public let createdAt: UInt64
    public let updatedAt: UInt64

    enum CodingKeys: String, CodingKey {
        case id
        case title
        case body
        case tags
        case createdAt = "created_at"
        case updatedAt = "updated_at"
    }

    public init(from entry: JournalEntry) {
        self.id = entry.id
        self.title = entry.title
        self.body = entry.body
        self.tags = entry.tags
        self.createdAt = UInt64(max(0, Int64(entry.createdAt.timeIntervalSince1970)))
        self.updatedAt = UInt64(max(0, Int64(entry.updatedAt.timeIntervalSince1970)))
    }

    public func toJournalEntry() -> JournalEntry {
        JournalEntry(
            id: id,
            chamber: .myJournal,
            title: title,
            body: body,
            tags: tags,
            createdAt: Date(timeIntervalSince1970: TimeInterval(createdAt)),
            updatedAt: Date(timeIntervalSince1970: TimeInterval(updatedAt))
        )
    }
}

public struct TransferredVaultBundle: Codable, Sendable, Equatable {
    public let primaryRootB64: String
    public let secondaryRootB64: String?
    public let relayURL: String?
    public let entries: [TransferredEntry]
    public let pairingAuthKeyHex: String?

    enum CodingKeys: String, CodingKey {
        case primaryRootB64 = "primary_root_b64"
        case secondaryRootB64 = "secondary_root_b64"
        case relayURL = "relay_url"
        case entries
        case pairingAuthKeyHex = "pairing_auth_key_hex"
    }

    public init(
        primaryRoot: Data,
        secondaryRoot: Data? = nil,
        relayURL: String?,
        entries: [JournalEntry],
        pairingAuthKeyHex: String? = nil
    ) {
        self.primaryRootB64 = primaryRoot.base64EncodedString()
        self.secondaryRootB64 = secondaryRoot?.base64EncodedString()
        self.relayURL = relayURL
        self.entries = entries.map(TransferredEntry.init(from:))
        self.pairingAuthKeyHex = pairingAuthKeyHex
    }

    public func decodedPrimaryRoot() throws -> Data {
        guard let data = Data(base64Encoded: primaryRootB64), data.count == 32 else {
            throw VaultTransferError.corruptBundle
        }
        return data
    }

    public func decodedSecondaryRoot() -> Data? {
        guard let b64 = secondaryRootB64, let data = Data(base64Encoded: b64), data.count == 32 else {
            return nil
        }
        return data
    }

    public func decodedPairingAuthKey() -> Data? {
        guard let hex = pairingAuthKeyHex?.trimmingCharacters(in: .whitespacesAndNewlines),
              hex.count == 64 else {
            return nil
        }
        var out = Data(capacity: 32)
        var idx = hex.startIndex
        while idx < hex.endIndex {
            let next = hex.index(idx, offsetBy: 2)
            guard let byte = UInt8(hex[idx..<next], radix: 16) else { return nil }
            out.append(byte)
            idx = next
        }
        return out.count == 32 ? out : nil
    }
}

public enum VaultTransferError: Error, LocalizedError, Sendable {
    case invalidPassphrase
    case corruptArchive
    case corruptBundle
    case authenticationFailed
    case invalidTransferURI
    case transferRejected(String)
    case invalidRecoveryPhrase(String)
    case corruptRecoveryCapsule

    public var errorDescription: String? {
        switch self {
        case .invalidPassphrase:
            return "Choose a backup passphrase of at least 8 characters."
        case .corruptArchive:
            return "That file is not a valid Vahren encrypted backup (.vahren-backup)."
        case .corruptBundle:
            return "Transferred vault bundle failed integrity validation."
        case .authenticationFailed:
            return "Wrong passphrase or corrupted encrypted backup. No data was changed."
        case .invalidTransferURI:
            return "Invalid Vahren transfer QR or pairing code."
        case let .transferRejected(msg):
            return "Transfer session could not be claimed: \(msg)"
        case let .invalidRecoveryPhrase(msg):
            return msg
        case .corruptRecoveryCapsule:
            return "Recovery key did not match the encrypted Home Box capsule."
        }
    }
}

// MARK: - 1. Offline Encrypted Transfer Archive (.vahren-backup / VHRNBK01)

private struct EncryptedArchiveEnvelope: Codable, Sendable {
    let version: Int
    let saltB64: String
    let iterations: UInt32
    let nonceB64: String
    let ciphertextB64: String

    enum CodingKeys: String, CodingKey {
        case version
        case saltB64 = "salt_b64"
        case iterations
        case nonceB64 = "nonce_b64"
        case ciphertextB64 = "ciphertext_b64"
    }
}

/// Cross-platform passphrase-encrypted `.vahren-backup` (`VHRNBK01`) archive using
/// PBKDF2-HMAC-SHA256 + `XChaCha20-Poly1305` (AAD: `"VAHREN-TRANSFER-ARCHIVE-v1"`).
public enum EncryptedBackupArchive {
    private static let magic = Data("VHRNBK01".utf8)
    private static let aad = Data("VAHREN-TRANSFER-ARCHIVE-v1".utf8)

    public static func seal(
        bundle: TransferredVaultBundle,
        passphrase: String,
        iterations: UInt32 = 310_000
    ) throws -> Data {
        guard passphrase.trimmingCharacters(in: .whitespacesAndNewlines).count >= 8 else {
            throw VaultTransferError.invalidPassphrase
        }
        let salt = randomBytes(count: 16)
        let nonce = randomBytes(count: 24)
        let key = derivePBKDF2Key(passphrase: passphrase, salt: salt, iterations: iterations)
        let plaintext = try JSONEncoder().encode(bundle)
        let ciphertext = try XChaCha20Poly1305Cipher.seal(
            plaintext: plaintext,
            key: key,
            nonce24: nonce,
            authenticating: aad
        )
        let env = EncryptedArchiveEnvelope(
            version: 1,
            saltB64: salt.base64EncodedString(),
            iterations: iterations,
            nonceB64: nonce.base64EncodedString(),
            ciphertextB64: ciphertext.base64EncodedString()
        )
        var out = Data()
        out.append(magic)
        out.append(try JSONEncoder().encode(env))
        return out
    }

    public static func open(data: Data, passphrase: String) throws -> TransferredVaultBundle {
        guard data.count > magic.count, data.prefix(magic.count) == magic else {
            throw VaultTransferError.corruptArchive
        }
        let jsonData = data.dropFirst(magic.count)
        guard let env = try? JSONDecoder().decode(EncryptedArchiveEnvelope.self, from: jsonData),
              env.version == 1,
              let salt = Data(base64Encoded: env.saltB64), salt.count == 16,
              let nonce = Data(base64Encoded: env.nonceB64), nonce.count == 24,
              let ciphertext = Data(base64Encoded: env.ciphertextB64),
              env.iterations >= 1_000, env.iterations <= 2_000_000 else {
            throw VaultTransferError.corruptArchive
        }
        let key = derivePBKDF2Key(passphrase: passphrase, salt: salt, iterations: env.iterations)
        let plaintext: Data
        do {
            plaintext = try XChaCha20Poly1305Cipher.open(
                ciphertextWithTag: ciphertext,
                key: key,
                nonce24: nonce,
                authenticating: aad
            )
        } catch {
            throw VaultTransferError.authenticationFailed
        }
        guard let bundle = try? JSONDecoder().decode(TransferredVaultBundle.self, from: plaintext) else {
            throw VaultTransferError.corruptBundle
        }
        _ = try bundle.decodedPrimaryRoot()
        return bundle
    }

    private static func derivePBKDF2Key(passphrase: String, salt: Data, iterations: UInt32) -> Data {
        let passData = Data(passphrase.utf8)
        var derived = Data(count: 32)
        let status = derived.withUnsafeMutableBytes { outPtr in
            salt.withUnsafeBytes { saltPtr in
                passData.withUnsafeBytes { passPtr in
                    CCKeyDerivationPBKDF(
                        CCPBKDFAlgorithm(kCCPBKDF2),
                        passPtr.bindMemory(to: Int8.self).baseAddress,
                        passData.count,
                        saltPtr.bindMemory(to: UInt8.self).baseAddress,
                        salt.count,
                        CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256),
                        iterations,
                        outPtr.bindMemory(to: UInt8.self).baseAddress,
                        32
                    )
                }
            }
        }
        precondition(status == kCCSuccess, "PBKDF2 derivation failed")
        return derived
    }
}

// MARK: - 2. Live Single-Use 120s Local Wi-Fi Transfer Server & Client

public struct LocalTransferOffer: Sendable, Equatable {
    public let uri: String
    public let endpointURL: String
    public let sessionId: String
    public let expiresAt: Date
}

private struct TransferClaimRequest: Codable, Sendable {
    let sessionId: String
    let proofHex: String
    let companionId: String?
    let companionName: String?
    let presenceURL: String?
    let kemAlg: String?
    let x25519PkB64: String?
    let mlkem1024PkB64: String?

    enum CodingKeys: String, CodingKey {
        case sessionId = "session_id"
        case proofHex = "proof_hex"
        case companionId = "companion_id"
        case companionName = "companion_name"
        case presenceURL = "presence_url"
        case kemAlg = "kem_alg"
        case x25519PkB64 = "x25519_pk_b64"
        case mlkem1024PkB64 = "mlkem1024_pk_b64"
    }

    init(
        sessionId: String,
        proofHex: String,
        companionId: String? = nil,
        companionName: String? = nil,
        presenceURL: String? = nil,
        kemAlg: String? = nil,
        x25519PkB64: String? = nil,
        mlkem1024PkB64: String? = nil
    ) {
        self.sessionId = sessionId
        self.proofHex = proofHex
        self.companionId = companionId
        self.companionName = companionName
        self.presenceURL = presenceURL
        self.kemAlg = kemAlg
        self.x25519PkB64 = x25519PkB64
        self.mlkem1024PkB64 = mlkem1024PkB64
    }
}

private struct TransferClaimResponse: Codable, Sendable {
    let nonceB64: String
    let ciphertextB64: String
    let kemAlg: String?
    let x25519EphemeralPkB64: String?
    let mlkem1024CtB64: String?

    enum CodingKeys: String, CodingKey {
        case nonceB64 = "nonce_b64"
        case ciphertextB64 = "ciphertext_b64"
        case kemAlg = "kem_alg"
        case x25519EphemeralPkB64 = "x25519_ephemeral_pk_b64"
        case mlkem1024CtB64 = "mlkem1024_ct_b64"
    }
}

private actor TransferSessionState {
    let sessionId: String
    let transferKey: Data
    let expiresAt: Date
    private var bundlePayload: Data?
    private var claimed = false

    init(sessionId: String, transferKey: Data, expiresAt: Date, bundlePayload: Data) {
        self.sessionId = sessionId
        self.transferKey = transferKey
        self.expiresAt = expiresAt
        self.bundlePayload = bundlePayload
    }

    func tryClaim(req: TransferClaimRequest) -> (status: Int, body: Data, didClaim: Bool) {
        guard !claimed else {
            return (410, Data("Transfer session already claimed".utf8), false)
        }
        guard Date() <= expiresAt else {
            bundlePayload = nil
            return (410, Data("Transfer session expired".utf8), false)
        }
        guard req.sessionId == sessionId else {
            return (403, Data("Invalid session id".utf8), false)
        }
        let expectedProof = computeTransferProofHex(transferKey: transferKey, sessionId: sessionId)
        guard constantTimeEqual(expectedProof, req.proofHex.lowercased()) else {
            return (403, Data("Invalid transfer proof".utf8), false)
        }

        // Negotiate ephemeral PQ forward secrecy BEFORE consuming the one-time transfer payload.
        let sealKey: Data
        let aad: Data
        let respKemAlg: String?
        let respX25519EphB64: String?
        let respMlkemCtB64: String?

        if let algRaw = req.kemAlg {
            guard let alg = HybridPQAlgorithm(rawValue: algRaw),
                  let xB64 = req.x25519PkB64,
                  let xRaw = Data(base64Encoded: xB64),
                  xRaw.count == 32 else {
                return (400, Data("Invalid PQ public key".utf8), false)
            }
            let mlRaw = req.mlkem1024PkB64.flatMap { Data(base64Encoded: $0) }
            guard let peerPk = try? HybridPQPublicKey(
                algorithm: alg,
                x25519PublicKey: xRaw,
                mlkem1024PublicKey: mlRaw
            ),
                  let enc = try? HybridPQKEM.encapsulate(to: peerPk, psk: transferKey) else {
                return (400, Data("PQ encapsulation failed".utf8), false)
            }
            let negotiatedAlg = enc.ciphertext.algorithm.rawValue
            sealKey = enc.sessionKey
            aad = Data("VAHREN-LIVE-TRANSFER-PQ-v2|\(sessionId)|\(negotiatedAlg)".utf8)
            respKemAlg = negotiatedAlg
            respX25519EphB64 = enc.ciphertext.x25519EphemeralPublicKey.base64EncodedString()
            respMlkemCtB64 = enc.ciphertext.mlkem1024Ciphertext?.base64EncodedString()
        } else {
            sealKey = transferKey
            aad = Data("VAHREN-LIVE-TRANSFER-v1|\(sessionId)".utf8)
            respKemAlg = nil
            respX25519EphB64 = nil
            respMlkemCtB64 = nil
        }

        guard let plain = bundlePayload else {
            return (410, Data("Transfer payload unavailable".utf8), false)
        }

        claimed = true
        bundlePayload = nil

        let nonce = randomBytes(count: 24)
        guard let ct = try? XChaCha20Poly1305Cipher.seal(
            plaintext: plain,
            key: sealKey,
            nonce24: nonce,
            authenticating: aad
        ) else {
            return (500, Data("Encryption error".utf8), false)
        }
        let resp = TransferClaimResponse(
            nonceB64: nonce.base64EncodedString(),
            ciphertextB64: ct.base64EncodedString(),
            kemAlg: respKemAlg,
            x25519EphemeralPkB64: respX25519EphB64,
            mlkem1024CtB64: respMlkemCtB64
        )
        let body = (try? JSONEncoder().encode(resp)) ?? Data()
        ConnectionDiagnosticsLog.shared.record(
            category: "pairing",
            level: .info,
            "transfer_server_claim kem=\(respKemAlg ?? "legacy-v1-psk") ok"
        )
        return (200, body, true)
    }

    func clear() {
        claimed = true
        bundlePayload = nil
    }
}

/// Single-use, 120-second local Wi-Fi transfer server serving `POST /v1/transfer/claim`
/// encrypted end-to-end under the QR-embedded `transferKey` (`XChaCha20-Poly1305`).
public final class LocalTransferServer: @unchecked Sendable {
    private let queue = DispatchQueue(label: "digital.rall.vahren.local-transfer")
    private var listener: NWListener?
    private var state: TransferSessionState?
    private var expiryTask: Task<Void, Never>?

    public init() {}

    public func start(
        bundle: TransferredVaultBundle,
        ttlSeconds: TimeInterval = 120,
        port: UInt16 = 0,
        overrideHost: String? = nil,
        pairMax: Bool = false,
        onClaimed: (@Sendable () -> Void)? = nil
    ) async throws -> LocalTransferOffer {
        stop()
        let encodedBundle = try JSONEncoder().encode(bundle)
        let transferKey = randomBytes(count: 32)
        let sessionId = UniformSyncEnvelope.hexString(randomBytes(count: 16))
        let expiresAt = Date().addingTimeInterval(ttlSeconds)
        let session = TransferSessionState(
            sessionId: sessionId,
            transferKey: transferKey,
            expiresAt: expiresAt,
            bundlePayload: encodedBundle
        )
        self.state = session

        let params = NWParameters.tcp
        params.allowLocalEndpointReuse = true
        params.includePeerToPeer = true
        let nwListener: NWListener
        if port == 0 {
            nwListener = try NWListener(using: params)
        } else if let nwPort = NWEndpoint.Port(rawValue: port) {
            nwListener = try NWListener(using: params, on: nwPort)
        } else {
            throw VaultTransferError.transferRejected("Invalid transfer port")
        }

        let boundPort: UInt16 = try await withCheckedThrowingContinuation { continuation in
            let resumed = LockedFlag()
            nwListener.stateUpdateHandler = { st in
                switch st {
                case .ready:
                    if resumed.trySet() {
                        continuation.resume(returning: nwListener.port?.rawValue ?? port)
                    }
                case let .failed(err):
                    if resumed.trySet() {
                        continuation.resume(throwing: err)
                    }
                default:
                    break
                }
            }
            nwListener.newConnectionHandler = { [weak self] conn in
                self?.handleConnection(conn, session: session, onClaimed: onClaimed)
            }
            nwListener.start(queue: queue)
        }

        self.listener = nwListener
        self.expiryTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(ttlSeconds))
            self?.stop()
        }

        let host = overrideHost ?? LocalPresenceServer.localWiFiIPv4Address()
        let endpointURL = "http://\(host):\(boundPort)"
        let keyB64URL = base64URLEncode(transferKey)
        let encodedURL = endpointURL.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? endpointURL
        let schemeHost = pairMax ? "pair-max" : "transfer"
        let uri = "vahren://\(schemeHost)?url=\(encodedURL)&sid=\(sessionId)&k=\(keyB64URL)"
        return LocalTransferOffer(
            uri: uri,
            endpointURL: endpointURL,
            sessionId: sessionId,
            expiresAt: expiresAt
        )
    }

    public func stop() {
        expiryTask?.cancel()
        expiryTask = nil
        listener?.cancel()
        listener = nil
        if let st = state {
            Task { await st.clear() }
        }
        state = nil
    }

    private func handleConnection(
        _ connection: NWConnection,
        session: TransferSessionState,
        onClaimed: (@Sendable () -> Void)?
    ) {
        connection.start(queue: queue)
        receiveHTTP(connection: connection, buffer: Data(), session: session, onClaimed: onClaimed)
    }

    private func receiveHTTP(
        connection: NWConnection,
        buffer: Data,
        session: TransferSessionState,
        onClaimed: (@Sendable () -> Void)?
    ) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self] chunk, _, isComplete, error in
            guard let self else { connection.cancel(); return }
            if error != nil { connection.cancel(); return }
            var acc = buffer
            if let chunk { acc.append(chunk) }
            if acc.count > 256 * 1024 {
                self.sendResponse(connection, status: 413, contentType: "text/plain", body: Data("Too large".utf8))
                return
            }
            let sep = Data("\r\n\r\n".utf8)
            if let range = acc.range(of: sep) {
                let headerText = String(data: acc[..<range.lowerBound], encoding: .utf8) ?? ""
                let bodyStart = range.upperBound
                var contentLength = 0
                for line in headerText.split(separator: "\r\n").dropFirst() {
                    if line.lowercased().hasPrefix("content-length:"),
                       let n = Int(line.split(separator: ":", maxSplits: 1).last?.trimmingCharacters(in: .whitespaces) ?? "") {
                        contentLength = n
                    }
                }
                if acc.count - bodyStart >= contentLength {
                    let body = acc.subdata(in: bodyStart..<(bodyStart + contentLength))
                    let reqLine = headerText.split(separator: "\r\n").first.map(String.init) ?? ""
                    let parts = reqLine.split(separator: " ")
                    let method = parts.first.map(String.init) ?? ""
                    let path = parts.count > 1 ? String(parts[1]) : ""
                    Task {
                        await self.dispatch(
                            method: method,
                            path: path,
                            body: body,
                            connection: connection,
                            session: session,
                            onClaimed: onClaimed
                        )
                    }
                    return
                }
            }
            if isComplete {
                connection.cancel()
            } else {
                self.receiveHTTP(connection: connection, buffer: acc, session: session, onClaimed: onClaimed)
            }
        }
    }

    private func dispatch(
        method: String,
        path: String,
        body: Data,
        connection: NWConnection,
        session: TransferSessionState,
        onClaimed: (@Sendable () -> Void)?
    ) async {
        guard method == "POST", (path == "/v1/transfer/claim" || path == "/v1/onboard/claim") else {
            sendResponse(connection, status: 404, contentType: "text/plain", body: Data("Not found".utf8))
            return
        }
        guard let req = try? JSONDecoder().decode(TransferClaimRequest.self, from: body) else {
            sendResponse(connection, status: 400, contentType: "text/plain", body: Data("Invalid JSON".utf8))
            return
        }
        let outcome = await session.tryClaim(req: req)
        let ct = outcome.status == 200 ? "application/json" : "text/plain"
        sendResponse(connection, status: outcome.status, contentType: ct, body: outcome.body)
        if outcome.didClaim {
            // Auto-close listener cleanly after delivering the one-time encrypted payload
            Task { [weak self] in
                try? await Task.sleep(for: .milliseconds(350))
                self?.stop()
                onClaimed?()
            }
        }
    }

    private func sendResponse(_ connection: NWConnection, status: Int, contentType: String, body: Data) {
        let header = "HTTP/1.1 \(status) OK\r\nContent-Type: \(contentType)\r\nContent-Length: \(body.count)\r\nConnection: close\r\n\r\n"
        var out = Data(header.utf8)
        out.append(body)
        connection.send(content: out, completion: .contentProcessed { _ in
            connection.cancel()
        })
    }
}

public struct LocalTransferClient: Sendable {
    private let session: URLSession

    public init(session: URLSession = .shared) {
        self.session = session
    }

    public static func isPairMaxURI(_ raw: String) -> Bool {
        raw.trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased()
            .hasPrefix("vahren://pair-max?")
    }

    public func claim(
        uriString raw: String,
        companionId: String? = nil,
        companionName: String? = nil,
        presenceURL: String? = nil
    ) async throws -> TransferredVaultBundle {
        let detailed = try await claimDetailed(
            uriString: raw,
            companionId: companionId,
            companionName: companionName,
            presenceURL: presenceURL
        )
        return detailed.bundle
    }

    public func claimDetailed(
        uriString raw: String,
        companionId: String? = nil,
        companionName: String? = nil,
        presenceURL: String? = nil
    ) async throws -> (bundle: TransferredVaultBundle, negotiatedAlgorithm: HybridPQAlgorithm?) {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let components = URLComponents(string: trimmed),
              components.scheme?.lowercased() == "vahren",
              let host = components.host?.lowercased(),
              host == "transfer" || host == "pair-max",
              let items = components.queryItems,
              let urlStr = items.first(where: { $0.name == "url" })?.value,
              let sid = items.first(where: { $0.name == "sid" })?.value,
              let keyParam = items.first(where: { $0.name == "k" })?.value,
              let transferKey = base64URLDecode(keyParam),
              transferKey.count == 32,
              !sid.isEmpty else {
            throw VaultTransferError.invalidTransferURI
        }

        let base = try RelaySyncClient.normalizedBaseURL(urlStr)
        let endpoint = base.appending(path: host == "pair-max" ? "v1/onboard/claim" : "v1/transfer/claim")
        let proofHex = computeTransferProofHex(transferKey: transferKey, sessionId: sid)

        // Generate fresh ephemeral X-Wing (ML-KEM-1024 + X25519) keypair for forward secrecy.
        let ephemeralKP = try HybridPQKeyPair(preferPostQuantum: true)
        let claimReq = TransferClaimRequest(
            sessionId: sid,
            proofHex: proofHex,
            companionId: companionId,
            companionName: companionName,
            presenceURL: presenceURL,
            kemAlg: ephemeralKP.algorithm.rawValue,
            x25519PkB64: ephemeralKP.publicKey.x25519PublicKey.base64EncodedString(),
            mlkem1024PkB64: ephemeralKP.publicKey.mlkem1024PublicKey?.base64EncodedString()
        )

        var req = URLRequest(url: endpoint)
        req.httpMethod = "POST"
        req.timeoutInterval = 12
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONEncoder().encode(claimReq)

        let (data, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse else {
            throw VaultTransferError.transferRejected("No HTTP response")
        }
        guard (200...299).contains(http.statusCode) else {
            let reason = String(data: data, encoding: .utf8) ?? "HTTP \(http.statusCode)"
            throw VaultTransferError.transferRejected(reason)
        }

        let resp = try JSONDecoder().decode(TransferClaimResponse.self, from: data)
        guard let nonce = Data(base64Encoded: resp.nonceB64), nonce.count == 24,
              let ct = Data(base64Encoded: resp.ciphertextB64) else {
            throw VaultTransferError.corruptBundle
        }

        let openKey: Data
        let aad: Data
        let negotiated: HybridPQAlgorithm?

        if let respAlgRaw = resp.kemAlg {
            guard let alg = HybridPQAlgorithm(rawValue: respAlgRaw),
                  let ephXB64 = resp.x25519EphemeralPkB64,
                  let ephX = Data(base64Encoded: ephXB64),
                  ephX.count == 32 else {
                throw VaultTransferError.corruptBundle
            }
            let mlCt = resp.mlkem1024CtB64.flatMap { Data(base64Encoded: $0) }
            guard let kemCt = try? HybridPQCiphertext(
                algorithm: alg,
                x25519EphemeralPublicKey: ephX,
                mlkem1024Ciphertext: mlCt
            ) else {
                throw VaultTransferError.corruptBundle
            }
            do {
                openKey = try ephemeralKP.decapsulate(ciphertext: kemCt, psk: transferKey)
            } catch {
                throw VaultTransferError.authenticationFailed
            }
            aad = Data("VAHREN-LIVE-TRANSFER-PQ-v2|\(sid)|\(alg.rawValue)".utf8)
            negotiated = alg
            ConnectionDiagnosticsLog.shared.record(
                category: "pairing",
                level: .info,
                "pq_transfer_claim alg=\(alg.rawValue) ok"
            )
        } else {
            openKey = transferKey
            aad = Data("VAHREN-LIVE-TRANSFER-v1|\(sid)".utf8)
            negotiated = nil
            ConnectionDiagnosticsLog.shared.record(
                category: "pairing",
                level: .info,
                "transfer_claim alg=legacy-v1-psk ok"
            )
        }

        let plain: Data
        do {
            plain = try XChaCha20Poly1305Cipher.open(
                ciphertextWithTag: ct,
                key: openKey,
                nonce24: nonce,
                authenticating: aad
            )
        } catch {
            throw VaultTransferError.authenticationFailed
        }
        let bundle = try JSONDecoder().decode(TransferredVaultBundle.self, from: plain)
        _ = try bundle.decodedPrimaryRoot()
        return (bundle, negotiated)
    }
}

// MARK: - 3. 24-Word Home Box Recovery Capsule (Disaster Restore Without Old Device)

private struct RecoveryCapsulePayload: Codable, Sendable {
    let primaryRootB64: String

    enum CodingKeys: String, CodingKey {
        case primaryRootB64 = "primary_root_b64"
    }
}

/// 24-word checksummed Recovery Key (23 bytes CSPRNG entropy + 1 byte BLAKE3 checksum using
/// Vahren's 256-word wordlist) wrapping `primary_root` into an opaque `VHRNRC01` capsule stored
/// on the user's own `vahren-node` Home Box (`/v1/backups/{capsule_id_hex}`).
public enum HomeBoxRecoveryCapsule {
    private static let magic = Data("VHRNRC01".utf8)

    public static func generate24Words() -> (words: [String], entropy23: Data) {
        let entropy = randomBytes(count: 23)
        let checksum = computeChecksumByte(entropy23: entropy)
        var bytes = Array(entropy)
        bytes.append(checksum)
        let words = bytes.map { PassphraseGenerator.wordlist[Int($0)] }
        return (words, entropy)
    }

    public static func parse24Words(_ raw: String) throws -> Data {
        let tokens = raw
            .lowercased()
            .components(separatedBy: CharacterSet.alphanumerics.inverted)
            .filter { !$0.isEmpty }
        guard tokens.count == 24 else {
            throw VaultTransferError.invalidRecoveryPhrase(
                "Enter all 24 words separated by spaces (found \(tokens.count))."
            )
        }
        var lookup: [String: UInt8] = [:]
        for (idx, word) in PassphraseGenerator.wordlist.enumerated() {
            lookup[word] = UInt8(idx)
        }
        var bytes = [UInt8]()
        bytes.reserveCapacity(24)
        for (pos, word) in tokens.enumerated() {
            guard let byte = lookup[word] else {
                throw VaultTransferError.invalidRecoveryPhrase(
                    "Word #\(pos + 1) (\"\(word)\") is not in the Vahren recovery wordlist."
                )
            }
            bytes.append(byte)
        }
        let entropy = Data(bytes.prefix(23))
        let expectedChecksum = computeChecksumByte(entropy23: entropy)
        guard bytes[23] == expectedChecksum else {
            throw VaultTransferError.invalidRecoveryPhrase(
                "Checksum mismatch. Double-check the spelling and order of all 24 words."
            )
        }
        return entropy
    }

    public static func deriveCapsuleKeys(entropy23: Data) -> (kek: Data, capsuleIdHex: String) {
        let kek = Blake3.hash(Data("VAHREN-HOMEBOX-CAPSULE-KEK-v1|".utf8) + entropy23)
        let capsuleId = Blake3.keyedHash(key: kek, data: Data("VAHREN-HOMEBOX-CAPSULE-ID-v1".utf8))
        return (kek, UniformSyncEnvelope.hexString(capsuleId))
    }

    public static func sealCapsule(rootKey: Data, entropy23: Data) throws -> (capsuleIdHex: String, blob: Data) {
        guard rootKey.count == 32, entropy23.count == 23 else {
            throw VaultTransferError.corruptRecoveryCapsule
        }
        let (kek, capsuleIdHex) = deriveCapsuleKeys(entropy23: entropy23)
        let nonce = randomBytes(count: 24)
        let aad = Data("VAHREN-HOMEBOX-CAPSULE-v1|\(capsuleIdHex)".utf8)
        let payload = try JSONEncoder().encode(RecoveryCapsulePayload(primaryRootB64: rootKey.base64EncodedString()))
        let ct = try XChaCha20Poly1305Cipher.seal(
            plaintext: payload,
            key: kek,
            nonce24: nonce,
            authenticating: aad
        )
        var blob = Data()
        blob.append(magic)
        blob.append(nonce)
        blob.append(ct)
        return (capsuleIdHex, blob)
    }

    public static func openCapsule(blob: Data, entropy23: Data) throws -> Data {
        guard entropy23.count == 23,
              blob.count > magic.count + 24 + 16,
              blob.prefix(magic.count) == magic else {
            throw VaultTransferError.corruptRecoveryCapsule
        }
        let (kek, capsuleIdHex) = deriveCapsuleKeys(entropy23: entropy23)
        let nonce = blob.subdata(in: magic.count..<(magic.count + 24))
        let ct = blob.subdata(in: (magic.count + 24)..<blob.count)
        let aad = Data("VAHREN-HOMEBOX-CAPSULE-v1|\(capsuleIdHex)".utf8)
        let plain: Data
        do {
            plain = try XChaCha20Poly1305Cipher.open(
                ciphertextWithTag: ct,
                key: kek,
                nonce24: nonce,
                authenticating: aad
            )
        } catch {
            throw VaultTransferError.corruptRecoveryCapsule
        }
        guard let decoded = try? JSONDecoder().decode(RecoveryCapsulePayload.self, from: plain),
              let root = Data(base64Encoded: decoded.primaryRootB64),
              root.count == 32 else {
            throw VaultTransferError.corruptRecoveryCapsule
        }
        return root
    }

    private static func computeChecksumByte(entropy23: Data) -> UInt8 {
        let digest = Blake3.hash(Data("VAHREN-RECOVERY-CHECKSUM-v1|".utf8) + entropy23)
        return digest[digest.startIndex]
    }
}

// MARK: - Helpers

private func computeTransferProofHex(transferKey: Data, sessionId: String) -> String {
    let mac = Blake3.keyedHash(key: transferKey, data: Data("CLAIM|\(sessionId)".utf8))
    return UniformSyncEnvelope.hexString(mac)
}

private func randomBytes(count: Int) -> Data {
    var bytes = [UInt8](repeating: 0, count: count)
    let status = SecRandomCopyBytes(kSecRandomDefault, count, &bytes)
    precondition(status == errSecSuccess, "CSPRNG unavailable")
    return Data(bytes)
}

private func base64URLEncode(_ data: Data) -> String {
    data.base64EncodedString()
        .replacingOccurrences(of: "+", with: "-")
        .replacingOccurrences(of: "/", with: "_")
        .replacingOccurrences(of: "=", with: "")
}

private func base64URLDecode(_ string: String) -> Data? {
    var s = string
        .replacingOccurrences(of: "-", with: "+")
        .replacingOccurrences(of: "_", with: "/")
    let rem = s.count % 4
    if rem > 0 {
        s.append(String(repeating: "=", count: 4 - rem))
    }
    return Data(base64Encoded: s)
}

private func constantTimeEqual(_ a: String, _ b: String) -> Bool {
    let ab = Array(a.utf8)
    let bb = Array(b.utf8)
    guard ab.count == bb.count else { return false }
    var diff: UInt8 = 0
    for i in 0..<ab.count {
        diff |= ab[i] ^ bb[i]
    }
    return diff == 0
}

private final class LockedFlag: @unchecked Sendable {
    private let lock = NSLock()
    private var flag = false

    func trySet() -> Bool {
        lock.lock()
        defer { lock.unlock() }
        if flag { return false }
        flag = true
        return true
    }
}
