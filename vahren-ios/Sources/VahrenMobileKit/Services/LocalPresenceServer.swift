import CryptoKit
import Darwin
import Foundation
import Network

public enum PresenceApprovalDecision: Sendable, Equatable {
    case approved
    case denied
    case busy
}

/// Zero-dongle local Wi-Fi / Bonjour (`_vahren-pbee._tcp`) HTTP/1.1 presence server running inside
/// the iOS app so your MacBook `Vahren.app` can pair directly with your iPhone as its second half
/// (`S_token`) over `/v1/health` and `/v1/pbee/{slot_hex}` with zero cloud servers and zero USB dongles.
public final class LocalPresenceServer: @unchecked Sendable {
    private let queue = DispatchQueue(label: "digital.rall.vahren.presence-server")
    private let engine: any VaultEngineProtocol
    private let maxBodyBytes = 16 * 1024 * 1024
    private let authLock = NSLock()
    private var storedPairingAuthKey: Data?
    private let pqStore = PQPresenceChannelStore()
    private var listener: NWListener?
    private var onSlotChange: (@Sendable () -> Void)?
    private var onMacActivity: (@Sendable (String) -> Void)?
    private var onPQNegotiated: (@Sendable (HybridPQAlgorithm) -> Void)?
    private var approvalHandler: (@Sendable (String) async -> PresenceApprovalDecision)?

    public private(set) var listeningPort: UInt16?
    public private(set) var advertisedServiceName: String?
    public private(set) var lastNegotiatedPQAlgorithm: HybridPQAlgorithm?

    public init(engine: any VaultEngineProtocol) {
        self.engine = engine
    }

    /// Updates the 32-byte keyed-BLAKE3 pairing secret enforced on LAN presence requests.
    public func updatePairingAuthKey(_ key: Data?) {
        authLock.lock()
        defer { authLock.unlock() }
        if let key, key.count == 32 {
            storedPairingAuthKey = key
        } else {
            storedPairingAuthKey = nil
        }
    }

    public func currentPairingAuthKey() -> Data? {
        authLock.lock()
        defer { authLock.unlock() }
        return storedPairingAuthKey
    }

    /// Computes keyed-BLAKE3 request MAC matching Rust `vahren_vault::pbee_remote::compute_pair_auth_mac`.
    public static func computePairAuthMAC(
        authKey: Data,
        method: String,
        path: String,
        timestampSeconds: Int64,
        body: Data
    ) -> String {
        let bodyDigest = SHA256.hash(data: body)
        let bodyHashHex = bodyDigest.map { String(format: "%02x", $0) }.joined()
        let canonical = "\(method.uppercased())\n\(path)\n\(timestampSeconds)\n\(bodyHashHex)"
        var payload = Data("VAHREN-PAIR-AUTH-v1|".utf8)
        payload.append(Data(canonical.utf8))
        let mac = Blake3.keyedHash(key: authKey, data: payload)
        return mac.map { String(format: "%02x", $0) }.joined()
    }

    /// Computes keyed-BLAKE3 server response MAC (`X-Vahren-Pair-Resp`) proving the iPhone holds
    /// the shared 32-byte pairing secret and preventing Mac from ever connecting to an unauthenticated peer.
    public static func computePairRespMAC(
        authKey: Data,
        method: String,
        path: String,
        timestampSeconds: Int64,
        requestMAC: String
    ) -> String {
        let canonical = "\(method.uppercased())\n\(path)\n\(timestampSeconds)\n\(requestMAC.lowercased())"
        var payload = Data("VAHREN-PAIR-RESP-v1|".utf8)
        payload.append(Data(canonical.utf8))
        let mac = Blake3.keyedHash(key: authKey, data: payload)
        return mac.map { String(format: "%02x", $0) }.joined()
    }

    /// Verifies `X-Vahren-Pair-Ts` (+/- 60s skew) and `X-Vahren-Pair-Auth` in constant time.
    public static func verifyPairAuthMAC(
        authKey: Data,
        method: String,
        path: String,
        timestampHeader: String?,
        macHeader: String?,
        body: Data,
        nowSeconds: Int64 = Int64(Date().timeIntervalSince1970)
    ) -> Bool {
        guard authKey.count == 32,
              let tsText = timestampHeader?.trimmingCharacters(in: .whitespacesAndNewlines),
              let ts = Int64(tsText),
              let macText = macHeader?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(),
              macText.count == 64 else {
            return false
        }
        if abs(nowSeconds - ts) > 60 {
            return false
        }
        let expected = computePairAuthMAC(
            authKey: authKey,
            method: method,
            path: path,
            timestampSeconds: ts,
            body: body
        )
        let a = Array(expected.utf8)
        let b = Array(macText.utf8)
        guard a.count == b.count else { return false }
        var diff: UInt8 = 0
        for i in 0..<a.count {
            diff |= a[i] ^ b[i]
        }
        return diff == 0
    }

    /// Starts the local-network presence listener on `port` (0 = OS ephemeral port) and advertises
    /// Bonjour `_vahren-pbee._tcp` over local Wi-Fi / peer-to-peer AWDL.
    public func start(
        port: UInt16 = 18771,
        advertiseBonjour: Bool = true,
        serviceName: String = "Vahren iPhone Key",
        pairingAuthKey: Data? = nil,
        onSlotChange: (@Sendable () -> Void)? = nil,
        onMacActivity: (@Sendable (String) -> Void)? = nil,
        onPQNegotiated: (@Sendable (HybridPQAlgorithm) -> Void)? = nil,
        approvalHandler: (@Sendable (String) async -> PresenceApprovalDecision)? = nil
    ) async throws -> UInt16 {
        stop()
        updatePairingAuthKey(pairingAuthKey)
        self.onSlotChange = onSlotChange
        self.onMacActivity = onMacActivity
        self.onPQNegotiated = onPQNegotiated
        self.approvalHandler = approvalHandler
        await pqStore.clearAll()

        let params = NWParameters.tcp
        params.allowLocalEndpointReuse = true
        params.includePeerToPeer = true

        // Retry fixed port briefly in case a just-stopped listener is releasing its socket,
        // and fall back to an ephemeral port (Bonjour advertises the exact bound port).
        let candidatePorts: [UInt16] = port == 0 ? [0] : [port, port, port, 0]
        var lastError: Error?
        var boundListener: NWListener?
        var boundPortValue: UInt16 = 0

        for (attemptIdx, candidatePort) in candidatePorts.enumerated() {
            if attemptIdx > 0 {
                try? await Task.sleep(for: .milliseconds(120))
            }
            let nwPort: NWEndpoint.Port = candidatePort == 0 ? .any : (NWEndpoint.Port(rawValue: candidatePort) ?? .any)
            do {
                let candidate = try NWListener(using: params, on: nwPort)
                if advertiseBonjour {
                    candidate.service = NWListener.Service(name: serviceName, type: "_vahren-pbee._tcp")
                }
                let actualPort: UInt16 = try await withCheckedThrowingContinuation { continuation in
                    let resumed = LockedFlag()
                    candidate.stateUpdateHandler = { state in
                        switch state {
                        case .ready:
                            if resumed.markOnce() {
                                continuation.resume(returning: candidate.port?.rawValue ?? candidatePort)
                            }
                        case let .failed(error):
                            if resumed.markOnce() {
                                candidate.cancel()
                                continuation.resume(throwing: error)
                            }
                        case .cancelled:
                            if resumed.markOnce() {
                                continuation.resume(throwing: CancellationError())
                            }
                        default:
                            break
                        }
                    }
                    candidate.newConnectionHandler = { [weak self] connection in
                        self?.handleConnection(connection)
                    }
                    candidate.start(queue: self.queue)
                }
                boundListener = candidate
                boundPortValue = actualPort
                break
            } catch {
                lastError = error
                ConnectionDiagnosticsLog.shared.record(
                    category: "bridge",
                    level: .warn,
                    "start attempt \(attemptIdx + 1) port=\(candidatePort) failed: \(error.localizedDescription)"
                )
            }
        }

        guard let activeListener = boundListener else {
            throw lastError ?? CancellationError()
        }

        self.advertisedServiceName = advertiseBonjour ? serviceName : nil
        self.listener = activeListener
        self.listeningPort = boundPortValue
        ConnectionDiagnosticsLog.shared.record(
            category: "bridge",
            level: .info,
            "bridge ready port=\(boundPortValue) service=\(advertiseBonjour ? serviceName : "none") auth=\(pairingAuthKey != nil ? "blake3" : "open")"
        )
        return boundPortValue
    }

    public func stop() {
        if let port = listeningPort {
            ConnectionDiagnosticsLog.shared.record(category: "bridge", level: .info, "bridge stopped port=\(port)")
        }
        listener?.cancel()
        listener = nil
        listeningPort = nil
        advertisedServiceName = nil
        lastNegotiatedPQAlgorithm = nil
        let store = pqStore
        Task { await store.clearAll() }
    }

    /// Returns the device's local Wi-Fi IPv4 address (`en0`) when connected to Wi-Fi, or `127.0.0.1` fallback.
    public static func localWiFiIPv4Address() -> String {
        var ifaddr: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&ifaddr) == 0, let first = ifaddr else {
            return "127.0.0.1"
        }
        defer { freeifaddrs(ifaddr) }

        var fallback: String?
        var cursor: UnsafeMutablePointer<ifaddrs>? = first
        while let current = cursor {
            let iface = current.pointee
            if let addr = iface.ifa_addr, addr.pointee.sa_family == UInt8(AF_INET) {
                let name = String(cString: iface.ifa_name)
                var hostname = [CChar](repeating: 0, count: Int(NI_MAXHOST))
                let res = getnameinfo(
                    addr,
                    socklen_t(addr.pointee.sa_len),
                    &hostname,
                    socklen_t(hostname.count),
                    nil,
                    0,
                    NI_NUMERICHOST
                )
                if res == 0 {
                    let ip = hostname.withUnsafeBufferPointer { buf in
                        String(decoding: buf.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
                    }
                    if name == "en0" && !ip.hasPrefix("127.") {
                        return ip
                    }
                    if !ip.hasPrefix("127.") && !ip.hasPrefix("169.254.") {
                        fallback = fallback ?? ip
                    }
                }
            }
            cursor = iface.ifa_next
        }
        return fallback ?? "127.0.0.1"
    }

    private func handleConnection(_ connection: NWConnection) {
        connection.start(queue: queue)
        receiveLoop(connection: connection, buffer: Data())
    }

    private func receiveLoop(connection: NWConnection, buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self] data, _, isComplete, error in
            guard let self else {
                connection.cancel()
                return
            }
            var accumulated = buffer
            if let data {
                accumulated.append(data)
            }
            if accumulated.count > self.maxBodyBytes + 65_536 {
                self.sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Request too large".utf8))
                return
            }

            let separator = Data("\r\n\r\n".utf8)
            if let headerRange = accumulated.range(of: separator) {
                let headerData = accumulated.subdata(in: 0..<headerRange.lowerBound)
                guard let headerText = String(data: headerData, encoding: .utf8) else {
                    self.sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Malformed headers".utf8))
                    return
                }
                let lines = headerText.components(separatedBy: "\r\n")
                let reqParts = (lines.first ?? "").split(separator: " ")
                guard reqParts.count >= 2 else {
                    self.sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Malformed request line".utf8))
                    return
                }
                let method = String(reqParts[0])
                let rawPath = String(reqParts[1])
                var contentLength = 0
                var headers: [String: String] = [:]
                for line in lines.dropFirst() {
                    if let colon = line.firstIndex(of: ":") {
                        let k = line[..<colon].trimmingCharacters(in: .whitespaces).lowercased()
                        let v = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
                        headers[k] = v
                        if k == "transfer-encoding" {
                            self.sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Chunked encoding unsupported".utf8))
                            return
                        }
                        if k == "content-length", let n = Int(v), n >= 0 {
                            contentLength = n
                        }
                    }
                }
                if contentLength > self.maxBodyBytes {
                    self.sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Body exceeds 16 MiB".utf8))
                    return
                }
                let bodyStart = headerRange.upperBound
                if accumulated.count - bodyStart >= contentLength {
                    let body = accumulated.subdata(in: bodyStart..<(bodyStart + contentLength))
                    Task {
                        await self.dispatch(method: method, rawPath: rawPath, headers: headers, body: body, connection: connection)
                    }
                    return
                }
            }

            if isComplete || error != nil {
                connection.cancel()
                return
            }
            self.receiveLoop(connection: connection, buffer: accumulated)
        }
    }

    private func dispatch(method: String, rawPath: String, headers: [String: String], body: Data, connection: NWConnection) async {
        let path = rawPath.split(separator: "?", maxSplits: 1).first.map(String.init) ?? rawPath

        var pairRespMAC: String?
        if let authKey = currentPairingAuthKey() {
            let valid = Self.verifyPairAuthMAC(
                authKey: authKey,
                method: method,
                path: path,
                timestampHeader: headers["x-vahren-pair-ts"],
                macHeader: headers["x-vahren-pair-auth"],
                body: body
            )
            if !valid {
                ConnectionDiagnosticsLog.shared.record(
                    category: "http",
                    level: .warn,
                    "\(method) \(Self.redactedPath(path)) -> 401 bad_pair_auth"
                )
                sendResponse(connection: connection, status: 401, contentType: "text/plain", body: Data("Unauthorized: invalid Vahren pairing MAC".utf8))
                return
            }
            if let tsText = headers["x-vahren-pair-ts"]?.trimmingCharacters(in: .whitespacesAndNewlines),
               let ts = Int64(tsText),
               let reqMac = headers["x-vahren-pair-auth"]?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
                pairRespMAC = Self.computePairRespMAC(
                    authKey: authKey,
                    method: method,
                    path: path,
                    timestampSeconds: ts,
                    requestMAC: reqMac
                )
            }
        }

        if method == "GET" && path == "/v1/pq/key" {
            let unlocked = await engine.activeMode() == .real
            if !unlocked {
                await pqStore.clearAll()
                sendResponse(connection: connection, status: 403, contentType: "text/plain", body: Data("iPhone companion is locked".utf8), pairRespMAC: pairRespMAC)
                return
            }
            let pskBound = currentPairingAuthKey() != nil
            do {
                let payload = try await pqStore.currentKeyPayload(pskBound: pskBound)
                let json = try JSONEncoder().encode(payload)
                sendResponse(connection: connection, status: 200, contentType: "application/json", body: json, pairRespMAC: pairRespMAC)
            } catch {
                sendResponse(connection: connection, status: 500, contentType: "text/plain", body: Data("PQ key generation failed".utf8), pairRespMAC: pairRespMAC)
            }
            return
        }

        if method == "POST" && path == "/v1/pq/handshake" {
            let unlocked = await engine.activeMode() == .real
            if !unlocked {
                await pqStore.clearAll()
                sendResponse(connection: connection, status: 403, contentType: "text/plain", body: Data("iPhone companion is locked".utf8), pairRespMAC: pairRespMAC)
                return
            }
            guard let req = try? JSONDecoder().decode(PQPresenceHandshakeRequest.self, from: body) else {
                sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Invalid PQ handshake JSON".utf8), pairRespMAC: pairRespMAC)
                return
            }
            let psk = currentPairingAuthKey() ?? Data(repeating: 0, count: 32)
            let outcome = await pqStore.establishSession(req: req, psk: psk)
            switch outcome {
            case let .success(resp):
                if let alg = HybridPQAlgorithm(rawValue: resp.kemAlg) {
                    lastNegotiatedPQAlgorithm = alg
                    onPQNegotiated?(alg)
                }
                ConnectionDiagnosticsLog.shared.record(
                    category: "http",
                    level: .info,
                    "POST /v1/pq/handshake alg=\(resp.kemAlg) psk=\(currentPairingAuthKey() != nil) -> 200"
                )
                let json = (try? JSONEncoder().encode(resp)) ?? Data("{}".utf8)
                sendResponse(connection: connection, status: 200, contentType: "application/json", body: json, pairRespMAC: pairRespMAC)
            case let .failure(err):
                ConnectionDiagnosticsLog.shared.record(
                    category: "http",
                    level: .warn,
                    "POST /v1/pq/handshake -> \(err.status) \(err.message)"
                )
                sendResponse(connection: connection, status: err.status, contentType: "text/plain", body: Data(err.message.utf8), pairRespMAC: pairRespMAC)
            }
            return
        }

        if method == "GET" && path == "/v1/health" {
            let unlocked = await engine.activeMode() == .real
            let slotCount = await engine.presenceSlotCount()
            if !unlocked {
                await pqStore.clearAll()
                ConnectionDiagnosticsLog.shared.record(
                    category: "http",
                    level: .warn,
                    "GET /v1/health -> 403 vault_locked"
                )
                sendResponse(connection: connection, status: 403, contentType: "text/plain", body: Data("iPhone companion is locked".utf8), pairRespMAC: pairRespMAC)
                return
            }
            let health = RelayHealthPayload(
                service: "vahren-ios-companion",
                version: "1.0.0",
                streamsCount: 0,
                framesCount: 0,
                backupsCount: 0,
                hsmGatesCount: 0,
                pbeeSlotsCount: slotCount,
                localAiReachable: false
            )
            let json = (try? JSONEncoder().encode(health)) ?? Data("{}".utf8)
            onMacActivity?("health")
            sendResponse(connection: connection, status: 200, contentType: "application/json", body: json, pairRespMAC: pairRespMAC)
            return
        }

        if path.hasPrefix("/v1/pbee/") {
            let slotHex = String(path.dropFirst("/v1/pbee/".count))
            let slotShort = String(slotHex.prefix(8))
            do {
                if method == "PUT" {
                    let tokenBlobToStore: Data
                    let pqTag: String
                    if let sid = headers["x-vahren-pq-session"] {
                        guard let seqStr = headers["x-vahren-pq-seq"], let seq = UInt64(seqStr),
                              let nonceB64 = headers["x-vahren-pq-nonce"],
                              let nonce = Data(base64Encoded: nonceB64), nonce.count == 24 else {
                            sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Invalid PQ headers".utf8), pairRespMAC: pairRespMAC)
                            return
                        }
                        guard let keys = await pqStore.checkout(sessionId: sid, seq: seq) else {
                            sendResponse(connection: connection, status: 401, contentType: "text/plain", body: Data("PQ session expired or replay rejected".utf8), pairRespMAC: pairRespMAC)
                            return
                        }
                        do {
                            tokenBlobToStore = try keys.openC2S(seq: seq, context: "PUT \(path)", nonce: nonce, ciphertext: body)
                        } catch {
                            sendResponse(connection: connection, status: 401, contentType: "text/plain", body: Data("PQ body decryption failed".utf8), pairRespMAC: pairRespMAC)
                            return
                        }
                        pqTag = " pq=\(keys.algorithm.rawValue)"
                    } else {
                        tokenBlobToStore = body
                        pqTag = ""
                    }
                    try await engine.putPresenceSlot(slotHex: slotHex, tokenBlob: tokenBlobToStore)
                    onSlotChange?()
                    onMacActivity?("put")
                    ConnectionDiagnosticsLog.shared.record(
                        category: "http",
                        level: .info,
                        "PUT /v1/pbee/\(slotShort) bytes=\(tokenBlobToStore.count)\(pqTag) -> 201"
                    )
                    sendResponse(connection: connection, status: 201, contentType: "application/json", body: Data("{\"ok\":true}".utf8), pairRespMAC: pairRespMAC)
                    return
                }
                if method == "GET" {
                    var pqContext: (keys: PQChannelKeys, seq: UInt64)?
                    if let sid = headers["x-vahren-pq-session"] {
                        guard let seqStr = headers["x-vahren-pq-seq"], let seq = UInt64(seqStr) else {
                            sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data("Missing X-Vahren-PQ-Seq".utf8), pairRespMAC: pairRespMAC)
                            return
                        }
                        guard let keys = await pqStore.checkout(sessionId: sid, seq: seq) else {
                            sendResponse(connection: connection, status: 401, contentType: "text/plain", body: Data("PQ session expired or replay rejected".utf8), pairRespMAC: pairRespMAC)
                            return
                        }
                        pqContext = (keys, seq)
                    }
                    onMacActivity?("get")
                    if let blob = try await engine.getPresenceSlot(slotHex: slotHex) {
                        let sendApprovedBlob: (Bool) -> Void = { wasApproved in
                            let approvedTag = wasApproved ? "approved " : ""
                            if let pqContext,
                               let sealed = try? pqContext.keys.sealS2C(seq: pqContext.seq, context: "GET \(path)", plaintext: blob) {
                                ConnectionDiagnosticsLog.shared.record(
                                    category: "http",
                                    level: .info,
                                    "GET /v1/pbee/\(slotShort) -> \(approvedTag)200 bytes=\(blob.count) pq=\(pqContext.keys.algorithm.rawValue)"
                                )
                                self.sendResponse(
                                    connection: connection,
                                    status: 200,
                                    contentType: "application/octet-stream",
                                    body: sealed.ciphertext,
                                    pairRespMAC: pairRespMAC,
                                    extraHeaders: [
                                        ("X-Vahren-PQ-Nonce", sealed.nonce.base64EncodedString()),
                                        ("X-Vahren-PQ-Seq", "\(pqContext.seq)"),
                                    ]
                                )
                            } else {
                                ConnectionDiagnosticsLog.shared.record(
                                    category: "http",
                                    level: .info,
                                    "GET /v1/pbee/\(slotShort) -> \(approvedTag)200 bytes=\(blob.count)"
                                )
                                self.sendResponse(connection: connection, status: 200, contentType: "application/octet-stream", body: blob, pairRespMAC: pairRespMAC)
                            }
                        }
                        if let gate = approvalHandler {
                            let decision = await gate(slotHex)
                            switch decision {
                            case .approved:
                                sendApprovedBlob(true)
                            case .busy:
                                ConnectionDiagnosticsLog.shared.record(
                                    category: "http",
                                    level: .warn,
                                    "GET /v1/pbee/\(slotShort) -> 429 approval_busy"
                                )
                                sendResponse(connection: connection, status: 429, contentType: "text/plain", body: Data("Another Mac note approval is already pending on iPhone".utf8), pairRespMAC: pairRespMAC)
                            case .denied:
                                ConnectionDiagnosticsLog.shared.record(
                                    category: "http",
                                    level: .warn,
                                    "GET /v1/pbee/\(slotShort) -> 403 approval_denied_or_timeout"
                                )
                                sendResponse(connection: connection, status: 403, contentType: "text/plain", body: Data("Note release denied or timed out on iPhone".utf8), pairRespMAC: pairRespMAC)
                            }
                        } else {
                            sendApprovedBlob(false)
                        }
                    } else {
                        let held = await engine.presenceSlotCount()
                        ConnectionDiagnosticsLog.shared.record(
                            category: "http",
                            level: .error,
                            "GET /v1/pbee/\(slotShort) -> 404 slot_not_found held_slots=\(held)"
                        )
                        sendResponse(connection: connection, status: 404, contentType: "text/plain", body: Data("Slot not found".utf8), pairRespMAC: pairRespMAC)
                    }
                    return
                }
                if method == "DELETE" {
                    let deleted = try await engine.deletePresenceSlot(slotHex: slotHex)
                    onSlotChange?()
                    ConnectionDiagnosticsLog.shared.record(
                        category: "http",
                        level: .info,
                        "DELETE /v1/pbee/\(slotShort) -> 200 deleted=\(deleted)"
                    )
                    sendResponse(connection: connection, status: 200, contentType: "application/json", body: Data("{\"deleted\":\(deleted)}".utf8), pairRespMAC: pairRespMAC)
                    return
                }
            } catch VaultEngineError.vaultLocked {
                ConnectionDiagnosticsLog.shared.record(
                    category: "http",
                    level: .warn,
                    "\(method) /v1/pbee/\(slotShort) -> 403 vault_locked"
                )
                sendResponse(connection: connection, status: 403, contentType: "text/plain", body: Data("iPhone companion is locked".utf8), pairRespMAC: pairRespMAC)
                return
            } catch {
                ConnectionDiagnosticsLog.shared.record(
                    category: "http",
                    level: .error,
                    "\(method) /v1/pbee/\(slotShort) -> 400 error=\(error.localizedDescription)"
                )
                sendResponse(connection: connection, status: 400, contentType: "text/plain", body: Data(error.localizedDescription.utf8), pairRespMAC: pairRespMAC)
                return
            }
        }

        sendResponse(connection: connection, status: 404, contentType: "text/plain", body: Data("Not found".utf8))
    }

    private static func redactedPath(_ path: String) -> String {
        if path.hasPrefix("/v1/pbee/") {
            let slot = path.dropFirst("/v1/pbee/".count)
            return "/v1/pbee/\(slot.prefix(8))"
        }
        return path
    }

    private func sendResponse(
        connection: NWConnection,
        status: Int,
        contentType: String,
        body: Data,
        pairRespMAC: String? = nil,
        extraHeaders: [(String, String)] = []
    ) {
        let reason: String = switch status {
        case 200: "OK"
        case 201: "Created"
        case 400: "Bad Request"
        case 401: "Unauthorized"
        case 403: "Forbidden"
        case 404: "Not Found"
        case 409: "Conflict"
        case 429: "Too Many Requests"
        default: "Internal Server Error"
        }
        var header = "HTTP/1.1 \(status) \(reason)\r\nContent-Type: \(contentType)\r\nContent-Length: \(body.count)\r\nConnection: close\r\n"
        if let pairRespMAC {
            header += "X-Vahren-Pair-Resp: \(pairRespMAC)\r\n"
        }
        for (k, v) in extraHeaders {
            header += "\(k): \(v)\r\n"
        }
        header += "\r\n"
        var packet = Data(header.utf8)
        packet.append(body)
        connection.send(content: packet, completion: .contentProcessed { _ in
            connection.cancel()
        })
    }
}

private struct PQPresenceKeyResponse: Codable, Sendable {
    let keyId: String
    let kemAlg: String
    let x25519PkB64: String
    let mlkem1024PkB64: String?
    let pskBound: Bool

    enum CodingKeys: String, CodingKey {
        case keyId = "key_id"
        case kemAlg = "kem_alg"
        case x25519PkB64 = "x25519_pk_b64"
        case mlkem1024PkB64 = "mlkem1024_pk_b64"
        case pskBound = "psk_bound"
    }
}

private struct PQPresenceHandshakeRequest: Codable, Sendable {
    let keyId: String
    let kemAlg: String
    let x25519EphemeralPkB64: String
    let mlkem1024CtB64: String?

    enum CodingKeys: String, CodingKey {
        case keyId = "key_id"
        case kemAlg = "kem_alg"
        case x25519EphemeralPkB64 = "x25519_ephemeral_pk_b64"
        case mlkem1024CtB64 = "mlkem1024_ct_b64"
    }
}

private struct PQPresenceHandshakeResponse: Codable, Sendable {
    let pqSessionId: String
    let kemAlg: String
    let confirmMacHex: String
    let ttlSecs: UInt64

    enum CodingKeys: String, CodingKey {
        case pqSessionId = "pq_session_id"
        case kemAlg = "kem_alg"
        case confirmMacHex = "confirm_mac_hex"
        case ttlSecs = "ttl_secs"
    }
}

private struct PQHandshakeFailure: Error, Sendable {
    let status: Int
    let message: String
}

private actor PQPresenceChannelStore {
    private struct RotatingKey {
        let keyId: String
        let keyPair: HybridPQKeyPair
        let createdAt: Date
    }
    private struct SessionEntry {
        let keys: PQChannelKeys
        var lastClientSeq: UInt64?
        var lastActive: Date
    }

    private let rotationSeconds: TimeInterval = 3600
    private let sessionTTLSeconds: TimeInterval = 900
    private let maxSessions = 64

    private var currentKey: RotatingKey?
    private var previousKey: RotatingKey?
    private var sessions: [String: SessionEntry] = [:]

    func clearAll() {
        currentKey = nil
        previousKey = nil
        sessions.removeAll()
    }

    func currentKeyPayload(pskBound: Bool) throws -> PQPresenceKeyResponse {
        if let cur = currentKey, Date().timeIntervalSince(cur.createdAt) < rotationSeconds {
            return makeKeyResp(cur, pskBound: pskBound)
        }
        let kp = try HybridPQKeyPair(preferPostQuantum: true)
        let id = Self.randomHex(bytes: 8)
        let fresh = RotatingKey(keyId: id, keyPair: kp, createdAt: Date())
        previousKey = currentKey
        currentKey = fresh
        return makeKeyResp(fresh, pskBound: pskBound)
    }

    func establishSession(
        req: PQPresenceHandshakeRequest,
        psk: Data
    ) -> Result<PQPresenceHandshakeResponse, PQHandshakeFailure> {
        pruneSessions()
        let key: RotatingKey
        if let cur = currentKey, cur.keyId == req.keyId {
            key = cur
        } else if let prev = previousKey, prev.keyId == req.keyId {
            key = prev
        } else {
            return .failure(PQHandshakeFailure(status: 409, message: "PQ key rotated; fetch GET /v1/pq/key again"))
        }

        guard let alg = HybridPQAlgorithm(rawValue: req.kemAlg),
              let ephX = Data(base64Encoded: req.x25519EphemeralPkB64),
              ephX.count == 32 else {
            return .failure(PQHandshakeFailure(status: 400, message: "Invalid PQ handshake parameters"))
        }
        let mlCt = req.mlkem1024CtB64.flatMap { Data(base64Encoded: $0) }
        guard let ct = try? HybridPQCiphertext(
            algorithm: alg,
            x25519EphemeralPublicKey: ephX,
            mlkem1024Ciphertext: mlCt
        ),
              let sessionKey = try? key.keyPair.decapsulate(ciphertext: ct, psk: psk) else {
            return .failure(PQHandshakeFailure(status: 400, message: "PQ decapsulation failed"))
        }

        if sessions.count >= maxSessions,
           let oldest = sessions.min(by: { $0.value.lastActive < $1.value.lastActive })?.key {
            sessions.removeValue(forKey: oldest)
        }
        let sid = Self.randomHex(bytes: 16)
        let channelKeys = PQChannelKeys(sessionKey: sessionKey, sessionId: sid, algorithm: alg)
        sessions[sid] = SessionEntry(keys: channelKeys, lastClientSeq: nil, lastActive: Date())
        return .success(PQPresenceHandshakeResponse(
            pqSessionId: sid,
            kemAlg: alg.rawValue,
            confirmMacHex: channelKeys.confirmMacHex,
            ttlSecs: UInt64(sessionTTLSeconds)
        ))
    }

    func checkout(sessionId: String, seq: UInt64) -> PQChannelKeys? {
        pruneSessions()
        guard var entry = sessions[sessionId] else { return nil }
        if let prev = entry.lastClientSeq, seq <= prev {
            return nil
        }
        entry.lastClientSeq = seq
        entry.lastActive = Date()
        sessions[sessionId] = entry
        return entry.keys
    }

    private func pruneSessions() {
        let now = Date()
        sessions = sessions.filter { now.timeIntervalSince($0.value.lastActive) < sessionTTLSeconds }
    }

    private func makeKeyResp(_ k: RotatingKey, pskBound: Bool) -> PQPresenceKeyResponse {
        PQPresenceKeyResponse(
            keyId: k.keyId,
            kemAlg: k.keyPair.algorithm.rawValue,
            x25519PkB64: k.keyPair.publicKey.x25519PublicKey.base64EncodedString(),
            mlkem1024PkB64: k.keyPair.publicKey.mlkem1024PublicKey?.base64EncodedString(),
            pskBound: pskBound
        )
    }

    private static func randomHex(bytes: Int) -> String {
        var raw = [UInt8](repeating: 0, count: bytes)
        let status = SecRandomCopyBytes(kSecRandomDefault, bytes, &raw)
        precondition(status == errSecSuccess, "SecRandomCopyBytes failed")
        return raw.map { String(format: "%02x", $0) }.joined()
    }
}

private final class LockedFlag: @unchecked Sendable {
    private let lock = NSLock()
    private var flag = false

    func markOnce() -> Bool {
        lock.lock()
        defer { lock.unlock() }
        if flag { return false }
        flag = true
        return true
    }
}
