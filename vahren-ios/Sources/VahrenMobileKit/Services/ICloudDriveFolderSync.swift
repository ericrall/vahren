import Foundation
import Security

/// Per-peer monotonic anti-rollback cursor persisted strictly inside the local encrypted iOS vault
/// (matches Rust `vahren_vault::store::FolderPeerCursor`).
public struct ICloudFolderPeerCursor: Codable, Sendable, Equatable {
    public let seq: UInt64
    public let headHex: String

    public init(seq: UInt64, headHex: String) {
        self.seq = seq
        self.headHex = headHex
    }
}

/// Non-interactive probe result describing the shared `iCloud.digital.rall.vahren/Documents`
/// container so the iOS Welcome & Lock screens can offer 1-tap restore when a Mac (or prior iPhone)
/// vault already exists in iCloud Drive.
public struct ICloudDriveContainerProbe: Sendable, Equatable {
    public let icloudAvailable: Bool
    public let containerPath: String?
    public let backupKeyFound: Bool
    public let backupKeyEvicted: Bool
    public let backupKeyMode: CloudBackupKeyMode?
    public let backupKeyId: String?
    public let backupKeyFingerprint: String?
    public let backupKeyCreatedUTC: String?
    public let keychainKeyAvailable: Bool
    public let frameCount: Int

    public static let unavailable = ICloudDriveContainerProbe(
        icloudAvailable: false,
        containerPath: nil,
        backupKeyFound: false,
        backupKeyEvicted: false,
        backupKeyMode: nil,
        backupKeyId: nil,
        backupKeyFingerprint: nil,
        backupKeyCreatedUTC: nil,
        keychainKeyAvailable: false,
        frameCount: 0
    )
}

/// Summary of one bidirectional Zero-Trust E2EE folder sync pass on iOS.
public struct ICloudFolderSyncReport: Sendable, Equatable {
    public let folderPath: String
    public let deviceId: String
    public let pulledInnerFrames: Int
    public let pushedInnerFrames: Int
    public let pulledFamilyFrames: Int
    public let pushedFamilyFrames: Int
    public let conflictsCreated: Int
    public let pendingICloudStubs: Int
    public let syncedAtUTC: String
}

/// Materialized record state produced by the deterministic causal-frontier journal merger
/// (exact algorithmic mirror of Rust `vahren_sync::envelope::ReplicatedJournalState`).
public struct ReplicatedJournalEntry: Sendable, Equatable {
    public var recordId: String
    public let revHash: String
    public let lamportTs: UInt64
    public let deviceId: String
    public var title: String
    public var body: String
    public let tags: [String]
    public var updatedAt: UInt64
    public let deleted: Bool
}

public enum ICloudFolderSyncError: LocalizedError, Sendable {
    case icloudDriveUnavailable
    case decoyForbidden
    case offlineModeForbidden
    case downloadingFromICloud
    case verificationFailed(String)
    case rollbackDetected(String)
    case tamperDetected(String)
    case fileTooLarge(String)

    public var errorDescription: String? {
        switch self {
        case .icloudDriveUnavailable:
            return "iCloud Drive is unavailable on this iPhone. Sign into iCloud and turn on iCloud Drive in Settings."
        case .decoyForbidden:
            return "iCloud Drive sync is structurally disabled in Travel Decoy mode."
        case .offlineModeForbidden:
            return "iCloud Drive sync is blocked in Offline Phone mode. Keep all radios off and use Camera QR only."
        case .downloadingFromICloud:
            return "iCloud Drive is still downloading encrypted sync files from your Mac. Try syncing again in a few seconds."
        case let .verificationFailed(msg):
            return "Encrypted sync frame verification failed: \(msg)"
        case let .rollbackDetected(msg):
            return "Sync folder rollback detected: \(msg)"
        case let .tamperDetected(msg):
            return "Sync folder history tamper detected: \(msg)"
        case let .fileTooLarge(name):
            return "Sync frame \(name) exceeds the maximum allowed size."
        }
    }
}

/// Byte-for-byte wire-compatible Swift implementation of Rust `vahren_sync::folder` and
/// `vahren_sync::envelope::ReplicatedJournalState` sharing Apple's native Ubiquity Container
/// `iCloud.digital.rall.vahren/Documents` with macOS `Vahren.app`.
public enum ICloudDriveFolderSync {
    public static let containerIdentifier = "iCloud.digital.rall.vahren"
    private static let readmeFilename = "README-DO-NOT-EDIT.txt"
    private static let machineSaltFilename = "machine.salt"
    private static let maxFrameBytes = 16 * 1024 * 1024

    /// Resolves Apple's shared `iCloud.digital.rall.vahren/Documents` container off the main actor.
    /// Accepts an optional `overrideFolderURL` for deterministic `swift test` and Rust<->Swift interop tests.
    public static func resolveContainerDocumentsURL(overrideFolderURL: URL? = nil) async -> URL? {
        if let overrideFolderURL {
            return overrideFolderURL
        }
        return await Task.detached(priority: .userInitiated) {
            guard let base = FileManager.default.url(forUbiquityContainerIdentifier: containerIdentifier) else {
                return nil
            }
            let docs = base.appending(path: "Documents", directoryHint: .isDirectory)
            if !FileManager.default.fileExists(atPath: docs.path(percentEncoded: false)) {
                try? FileManager.default.createDirectory(at: docs, withIntermediateDirectories: true)
            }
            return docs
        }.value
    }

    /// Probes the shared iCloud Drive container without triggering any interactive Face ID prompt.
    public static func probeContainer(
        keychainStore: any CloudKeychainKEKStoring = ICloudKeychainKEKStore(),
        overrideFolderURL: URL? = nil
    ) async -> ICloudDriveContainerProbe {
        guard let dir = await resolveContainerDocumentsURL(overrideFolderURL: overrideFolderURL) else {
            return .unavailable
        }

        let fm = FileManager.default
        let keyPath = dir.appending(path: CloudBackupKeyService.backupKeyFilename)
        let keyStub = dir.appending(path: ".\(CloudBackupKeyService.backupKeyFilename).icloud")

        var backupKeyFound = false
        var backupKeyEvicted = false
        var mode: CloudBackupKeyMode?
        var keyId: String?
        var fingerprint: String?
        var createdUTC: String?
        var keychainReady = false

        if fm.fileExists(atPath: keyPath.path(percentEncoded: false)),
           let env = try? CloudBackupKeyService.readEnvelope(in: dir) {
            backupKeyFound = true
            mode = env.mode
            keyId = env.keyId
            fingerprint = env.vaultFingerprint
            createdUTC = env.createdAtUtc
            if env.mode == .icloudKeychainE2ee {
                keychainReady = keychainStore.hasKEK(keyId: env.keyId)
            }
        } else if fm.fileExists(atPath: keyStub.path(percentEncoded: false)) {
            backupKeyFound = true
            backupKeyEvicted = true
            try? fm.startDownloadingUbiquitousItem(at: keyPath)
        }

        let frameCount = countVFrameFiles(in: dir.appending(path: "frames"))
        return ICloudDriveContainerProbe(
            icloudAvailable: true,
            containerPath: dir.path(percentEncoded: false),
            backupKeyFound: backupKeyFound,
            backupKeyEvicted: backupKeyEvicted,
            backupKeyMode: mode,
            backupKeyId: keyId,
            backupKeyFingerprint: fingerprint,
            backupKeyCreatedUTC: createdUTC,
            keychainKeyAvailable: keychainReady,
            frameCount: frameCount
        )
    }

    /// Derives a stable, machine-local anonymous iOS `device_id` (`ios-<8 hex>`) from a 32-byte
    /// `machine.salt` kept strictly inside `Application Support/Vahren` (`isExcludedFromBackup = true`)
    /// so every iPhone writes to its own non-colliding opaque peer directory in iCloud Drive.
    public static func ensureLocalDeviceId(
        primaryRoot: Data,
        localSupportDirectory: URL? = nil
    ) throws -> String {
        guard primaryRoot.count == 32 else { throw CloudBackupKeyError.invalidRootLength }
        var baseDir = localSupportDirectory ?? KeychainKEKStore.defaultDirectory()
        try FileManager.default.createDirectory(at: baseDir, withIntermediateDirectories: true)
        var dirValues = URLResourceValues()
        dirValues.isExcludedFromBackup = true
        try? baseDir.setResourceValues(dirValues)

        var saltURL = baseDir.appending(path: machineSaltFilename)
        let salt: Data
        if let existing = try? Data(contentsOf: saltURL), existing.count == 32 {
            salt = existing
        } else {
            var fresh = Data(count: 32)
            let status = fresh.withUnsafeMutableBytes { ptr in
                SecRandomCopyBytes(kSecRandomDefault, 32, ptr.baseAddress!)
            }
            precondition(status == errSecSuccess, "CSPRNG unavailable")
            try fresh.write(to: saltURL, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
            var fileValues = URLResourceValues()
            fileValues.isExcludedFromBackup = true
            try? saltURL.setResourceValues(fileValues)
            salt = fresh
        }
        let tag = Blake3.keyedHash(key: primaryRoot, data: salt)
        return "ios-\(CloudBackupKeyService.hexEncode(tag.prefix(4)))"
    }

    public static func derivePeerDirHex(syncKey: Data, deviceId: String) -> String {
        var msg = Data("VAHREN-FOLDER-PEER-DIR-v1|".utf8)
        msg.append(Data(deviceId.utf8))
        let digest = Blake3.keyedHash(key: syncKey, data: msg)
        return CloudBackupKeyService.hexEncode(digest.prefix(12))
    }

    public static func derivePeerStreamId(syncKey: Data, baseStreamId: Data, peerHex: String) -> Data {
        var msg = Data("VAHREN-FOLDER-PEER-STREAM-v1|".utf8)
        msg.append(baseStreamId)
        msg.append(Data("|".utf8))
        msg.append(Data(peerHex.utf8))
        return Blake3.keyedHash(key: syncKey, data: msg)
    }

    /// Exact byte-for-byte match of Rust `vahren_sync::envelope::compute_delta_rev_hash`:
    /// `hex(BLAKE3(serde_json::to_vec(&SyncDelta))[0..<12])`.
    public static func computeDeltaRevHash(_ delta: SyncDeltaPayload) -> String {
        let canonical = canonicalRustSyncDeltaJSON(delta)
        let digest = Blake3.hash(canonical)
        return CloudBackupKeyService.hexEncode(digest.prefix(12))
    }

    /// Serializes `SyncDeltaPayload` in the exact field order & formatting that Rust `serde_json::to_vec`
    /// produces (including `"base_rev_hash":null` and unescaped forward slashes) so Mac and iPhone
    /// compute byte-for-byte identical causal `rev_hash` identifiers.
    public static func canonicalRustSyncDeltaJSON(_ delta: SyncDeltaPayload) -> Data {
        let baseRevJSON: String = if let base = delta.baseRevHash {
            encodeJSONString(base)
        } else {
            "null"
        }
        let opJSON: String
        switch delta.op {
        case let .upsertEntry(title, body, tags, updatedAt):
            let tagsJSON = "[" + tags.map { encodeJSONString($0) }.joined(separator: ",") + "]"
            opJSON = "{\"kind\":\"upsert_entry\",\"title\":\(encodeJSONString(title)),\"body\":\(encodeJSONString(body)),\"tags\":\(tagsJSON),\"updated_at\":\(updatedAt)}"
        case let .softDelete(deletedAt):
            opJSON = "{\"kind\":\"soft_delete\",\"deleted_at\":\(deletedAt)}"
        }
        let full = "{\"device_id\":\(encodeJSONString(delta.deviceId)),\"record_id\":\(encodeJSONString(delta.recordId)),\"lamport_ts\":\(delta.lamportTs),\"base_rev_hash\":\(baseRevJSON),\"op\":\(opJSON)}"
        return Data(full.utf8)
    }

    /// Runs a full bidirectional Zero-Trust E2EE folder sync pass across BOTH chambers
    /// (`inner-hearth` keyed by `primaryRoot` and `family-estate` keyed by `secondaryRoot`)
    /// directly against the shared `iCloud.digital.rall.vahren/Documents` folder.
    public static func syncChamberFolder(
        folderURL: URL,
        deviceId: String,
        chamber: VaultChamber,
        syncKey: Data,
        baseStreamId: Data,
        localActive: [JournalEntry],
        localTrashed: [String: UInt64],
        deviceCursors: inout [String: ICloudFolderPeerCursor]
    ) throws -> (
        updatedEntries: [JournalEntry],
        deletedIds: Set<String>,
        pulledFrames: Int,
        pushedFrames: Int,
        conflictsCreated: Int,
        pendingStubs: Int
    ) {
        try ensureFolderLayout(folderURL)

        let streamHex = CloudBackupKeyService.hexEncode(baseStreamId)
        let streamFramesDir = folderURL
            .appending(path: "frames", directoryHint: .isDirectory)
            .appending(path: streamHex, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: streamFramesDir, withIntermediateDirectories: true)

        let ourPeerHex = derivePeerDirHex(syncKey: syncKey, deviceId: deviceId)
        let fm = FileManager.default
        let rawPeerURLs = (try? fm.contentsOfDirectory(
            at: streamFramesDir,
            includingPropertiesForKeys: [.isDirectoryKey],
            options: [.skipsHiddenFiles]
        )) ?? []

        var peerDirs: [(String, URL)] = []
        for url in rawPeerURLs {
            let name = url.lastPathComponent
            let isDir = (try? url.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) ?? false
            if isDir && !name.isEmpty && name.allSatisfy({ $0.isHexDigit }) {
                peerDirs.append((name, url))
            }
        }
        peerDirs.sort { $0.0 < $1.0 }

        var allRemoteDeltas: [SyncDeltaPayload] = []
        var pulledFrames = 0
        var pendingStubs = 0
        var ourNextSeq: UInt64 = 1
        var ourHeadHash = UniformSyncEnvelope.genesisChainHash

        for (peerHex, peerURL) in peerDirs {
            let peerStreamId = derivePeerStreamId(syncKey: syncKey, baseStreamId: baseStreamId, peerHex: peerHex)
            var peerFrames: [OpaqueSyncFramePayload] = []
            var peerStubs = 0

            let files = (try? fm.contentsOfDirectory(at: peerURL, includingPropertiesForKeys: [.fileSizeKey])) ?? []
            for fileURL in files {
                let fname = fileURL.lastPathComponent
                if fname.hasPrefix(".") && fname.hasSuffix(".icloud") {
                    peerStubs += 1
                    pendingStubs += 1
                    // Trigger iOS/macOS iCloud Drive download for the evicted frame placeholder
                    let realName = String(fname.dropFirst(1).dropLast(".icloud".count))
                    if !realName.isEmpty {
                        try? fm.startDownloadingUbiquitousItem(at: peerURL.appending(path: realName))
                    }
                    continue
                }
                if !fname.hasSuffix(".vframe") || fname.hasPrefix(".") || fname.contains(".tmp-") {
                    continue
                }
                let size = (try? fileURL.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
                if size > maxFrameBytes {
                    throw ICloudFolderSyncError.fileTooLarge(fname)
                }
                let raw = try Data(contentsOf: fileURL)
                let frame = try JSONDecoder().decode(OpaqueSyncFramePayload.self, from: raw)
                peerFrames.append(frame)
            }

            peerFrames.sort { $0.seq < $1.seq }

            var expectedSeq: UInt64 = 1
            var expectedPrev = UniformSyncEnvelope.genesisChainHash
            var decodedDeltas: [SyncDeltaPayload] = []
            decodedDeltas.reserveCapacity(peerFrames.count)

            do {
                for frame in peerFrames {
                    let delta = try UniformSyncEnvelope.open(
                        frame: frame,
                        syncKey: syncKey,
                        expectedStreamId: peerStreamId,
                        expectedSeq: expectedSeq,
                        expectedPrevHash: expectedPrev
                    )
                    decodedDeltas.append(delta)
                    expectedSeq += 1
                    expectedPrev = frame.frameHash
                }
            } catch let err as UniformSyncError {
                if case .invalidChainLink = err, peerStubs > 0 {
                    throw ICloudFolderSyncError.downloadingFromICloud
                }
                throw ICloudFolderSyncError.verificationFailed(err.localizedDescription)
            }

            let cursorKey = "\(String(streamHex.prefix(16)))/\(peerHex)"
            let prevCursor = deviceCursors[cursorKey]
            let prevSeq = prevCursor?.seq ?? 0

            // Strict monotonic anti-rollback check against our encrypted local cursor
            if prevSeq > 0 {
                if expectedSeq <= prevSeq {
                    if peerStubs > 0 {
                        throw ICloudFolderSyncError.downloadingFromICloud
                    }
                    throw ICloudFolderSyncError.rollbackDetected(
                        "peer \(peerHex) expected at least seq \(prevSeq), found \(expectedSeq > 0 ? expectedSeq - 1 : 0)"
                    )
                }
                if let prev = prevCursor {
                    let anchorIdx = Int(prevSeq - 1)
                    if anchorIdx < peerFrames.count {
                        let anchorHex = CloudBackupKeyService.hexEncode(Data(peerFrames[anchorIdx].frameHash))
                        if anchorHex != prev.headHex {
                            throw ICloudFolderSyncError.tamperDetected("seq \(prevSeq) on peer \(peerHex)")
                        }
                    }
                }
            }

            let newCount = peerFrames.filter { $0.seq > prevSeq }.count
            if peerHex != ourPeerHex {
                pulledFrames += newCount
            } else {
                ourNextSeq = expectedSeq
                ourHeadHash = expectedPrev
            }

            if expectedSeq > 1 {
                deviceCursors[cursorKey] = ICloudFolderPeerCursor(
                    seq: expectedSeq - 1,
                    headHex: CloudBackupKeyService.hexEncode(Data(expectedPrev))
                )
            }

            allRemoteDeltas.append(contentsOf: decodedDeltas)
        }

        // Build deterministic causal-frontier state from all verified peer frames
        var remoteStateOnly = CausalFrontierState()
        var merged = CausalFrontierState()
        var deltasByRec: [String: [SyncDeltaPayload]] = [:]
        for d in allRemoteDeltas {
            remoteStateOnly.apply(delta: d)
            merged.apply(delta: d)
            deltasByRec[d.recordId, default: []].append(d)
        }

        var localActiveById: [String: JournalEntry] = [:]
        for entry in localActive {
            localActiveById[entry.id] = entry
        }

        var deltasToPush: [SyncDeltaPayload] = []

        // 1. Diff active local entries against remote causal DAG
        for recId in localActiveById.keys.sorted() {
            guard let rec = localActiveById[recId] else { continue }
            let remoteMatch = remoteStateOnly.entries[recId]
            if let re = remoteMatch,
               !re.deleted,
               re.title == rec.title,
               re.body == rec.body,
               re.tags == rec.tags {
                continue
            }

            let recHistory = deltasByRec[recId] ?? []
            let matchedAncestor = matchesAnyAncestorUpsert(deltas: recHistory, entry: rec)
            if let re = remoteMatch,
               matchedAncestor != nil,
               !(re.deleted && re.deviceId == deviceId) {
                continue
            }

            let baseRev: String?
            let lamport: UInt64
            if let re = remoteMatch {
                if re.deleted && re.deviceId == deviceId {
                    baseRev = re.revHash
                    lamport = re.lamportTs + 1
                } else if pulledFrames == 0 {
                    baseRev = re.revHash
                    lamport = re.lamportTs + 1
                } else {
                    baseRev = nil
                    lamport = max(re.lamportTs, 1) + 1
                }
            } else {
                baseRev = nil
                lamport = 1
            }

            let updatedSec = UInt64(max(0, Int64(rec.updatedAt.timeIntervalSince1970)))
            let delta = SyncDeltaPayload(
                deviceId: deviceId,
                recordId: recId,
                lamportTs: lamport,
                baseRevHash: baseRev,
                op: .upsertEntry(
                    title: rec.title,
                    body: rec.body,
                    tags: rec.tags,
                    updatedAt: updatedSec
                )
            )
            merged.apply(delta: delta)
            deltasToPush.append(delta)
        }

        // 2. Propagate local deletions as causal SoftDelete frames
        for recId in localTrashed.keys.sorted() {
            guard localActiveById[recId] == nil,
                  let re = remoteStateOnly.entries[recId],
                  !re.deleted,
                  let deletedAt = localTrashed[recId] else {
                continue
            }
            // Only propagate delete if it is newer than (or concurrent with no new remote edits on) the remote frontier
            if deletedAt >= re.updatedAt || pulledFrames == 0 {
                let delta = SyncDeltaPayload(
                    deviceId: deviceId,
                    recordId: recId,
                    lamportTs: re.lamportTs + 1,
                    baseRevHash: pulledFrames == 0 ? re.revHash : nil,
                    op: .softDelete(deletedAt: deletedAt)
                )
                merged.apply(delta: delta)
                deltasToPush.append(delta)
            }
        }

        // 3. Collect merged entries and deletions to apply back into the local iOS vault
        var updatedEntries: [JournalEntry] = []
        var deletedIds: Set<String> = []
        var conflictsCreated = 0

        for entryId in merged.entries.keys.sorted() {
            guard let entry = merged.entries[entryId] else { continue }
            if entry.deleted {
                if localActiveById[entryId] != nil {
                    deletedIds.insert(entryId)
                }
                continue
            }
            let existing = localActiveById[entryId]
            let needsWrite = existing == nil
                || existing!.title != entry.title
                || existing!.body != entry.body
                || existing!.tags != entry.tags
            if needsWrite {
                if entryId.contains("__conflict_") && existing == nil {
                    conflictsCreated += 1
                }
                let tsDate = Date(timeIntervalSince1970: TimeInterval(entry.updatedAt))
                updatedEntries.append(JournalEntry(
                    id: entryId,
                    chamber: chamber,
                    title: entry.title,
                    body: entry.body,
                    tags: entry.tags,
                    createdAt: existing?.createdAt ?? tsDate,
                    updatedAt: tsDate
                ))
            }
        }

        // 4. Write new local deltas atomically into OUR peer directory ONLY
        var pushedFrames = 0
        if !deltasToPush.isEmpty {
            let ourDir = streamFramesDir.appending(path: ourPeerHex, directoryHint: .isDirectory)
            try fm.createDirectory(at: ourDir, withIntermediateDirectories: true)
            let ourStreamId = derivePeerStreamId(syncKey: syncKey, baseStreamId: baseStreamId, peerHex: ourPeerHex)
            var curSeq = ourNextSeq
            var curHead = ourHeadHash

            for delta in deltasToPush {
                let frame = try UniformSyncEnvelope.seal(
                    delta: delta,
                    syncKey: syncKey,
                    streamId: ourStreamId,
                    seq: curSeq,
                    prevFrameHash: curHead
                )
                let hashShort = String(CloudBackupKeyService.hexEncode(Data(frame.frameHash)).prefix(16))
                let fname = String(format: "%020llu-%@.vframe", curSeq, hashShort)
                let payload = try JSONEncoder().encode(frame)
                try payload.write(to: ourDir.appending(path: fname), options: .atomic)
                curHead = frame.frameHash
                curSeq += 1
                pushedFrames += 1
            }

            let cursorKey = "\(String(streamHex.prefix(16)))/\(ourPeerHex)"
            deviceCursors[cursorKey] = ICloudFolderPeerCursor(
                seq: curSeq - 1,
                headHex: CloudBackupKeyService.hexEncode(Data(curHead))
            )
        }

        return (updatedEntries, deletedIds, pulledFrames, pushedFrames, conflictsCreated, pendingStubs)
    }

    public static func ensureFolderLayout(_ folderURL: URL) throws {
        let fm = FileManager.default
        try fm.createDirectory(at: folderURL.appending(path: "frames", directoryHint: .isDirectory), withIntermediateDirectories: true)
        try fm.createDirectory(at: folderURL.appending(path: "attachments", directoryHint: .isDirectory), withIntermediateDirectories: true)
        let readmeURL = folderURL.appending(path: readmeFilename)
        if !fm.fileExists(atPath: readmeURL.path(percentEncoded: false)) {
            let text = """
            Vahren Zero-Trust Encrypted Backup & Mac / iPhone Sync Folder

            Open \(CloudBackupKeyService.trustCardFilename) (when present) to view your verified Backup Key card and recovery steps offline.
            Do not edit or rename files inside this folder.
            All notes, snapshots, and Backup Key envelopes are encrypted on your Mac or iPhone before syncing.
            Open Vahren on any Mac or iPhone signed into iCloud to restore and unlock.
            """
            try? Data(text.utf8).write(to: readmeURL, options: .atomic)
        }
    }

    // MARK: - Causal Frontier State (Exact Mirror of Rust ReplicatedJournalState)

    public struct CausalFrontierState: Sendable {
        public private(set) var entries: [String: ReplicatedJournalEntry] = [:]
        private var deltasByRecord: [String: [String: SyncDeltaPayload]] = [:]

        public init() {}

        public mutating func apply(delta: SyncDeltaPayload) {
            let revHash = ICloudDriveFolderSync.computeDeltaRevHash(delta)
            deltasByRecord[delta.recordId, default: [:]][revHash] = delta
            recomputeRecord(delta.recordId)
        }

        private mutating func recomputeRecord(_ recordId: String) {
            let conflictPrefix = "\(recordId)__conflict_"
            for k in Array(entries.keys) where k == recordId || k.hasPrefix(conflictPrefix) {
                entries.removeValue(forKey: k)
            }
            guard let revs = deltasByRecord[recordId], !revs.isEmpty else { return }

            let superseded = Set(revs.values.compactMap(\.baseRevHash))
            var frontier: [ReplicatedJournalEntry] = revs
                .filter { !superseded.contains($0.key) }
                .map { Self.deltaToEntry($0.value, revHash: $0.key) }

            if frontier.isEmpty {
                frontier = revs.map { Self.deltaToEntry($0.value, revHash: $0.key) }
            }

            frontier.sort { a, b in
                if a.lamportTs != b.lamportTs { return a.lamportTs > b.lamportTs }
                if a.deviceId != b.deviceId { return a.deviceId > b.deviceId }
                return a.revHash > b.revHash
            }

            var winner = frontier.removeFirst()

            var unmergedLosers: [ReplicatedJournalEntry] = []
            for loser in frontier {
                if loser.deleted { continue }
                if !winner.deleted,
                   let mergedBody = ChatThreadCodec.tryMergeChatBodies(
                       primary: winner.body,
                       secondary: loser.body
                   ) {
                    winner.body = mergedBody
                    winner.updatedAt = max(winner.updatedAt, loser.updatedAt)
                    continue
                }
                unmergedLosers.append(loser)
            }
            entries[winner.recordId] = winner

            for loser in unmergedLosers {
                let differs = winner.deleted
                    || winner.title != loser.title
                    || winner.body != loser.body
                    || winner.tags != loser.tags
                if differs {
                    let conflictId = "\(recordId)__conflict_\(String(loser.revHash.prefix(8)))"
                    var preserved = loser
                    preserved.recordId = conflictId
                    preserved.title = "\(preserved.title) (Conflict copy · \(preserved.deviceId))"
                    entries[conflictId] = preserved
                }
            }
        }

        private static func deltaToEntry(_ delta: SyncDeltaPayload, revHash: String) -> ReplicatedJournalEntry {
            switch delta.op {
            case let .softDelete(deletedAt):
                return ReplicatedJournalEntry(
                    recordId: delta.recordId,
                    revHash: revHash,
                    lamportTs: delta.lamportTs,
                    deviceId: delta.deviceId,
                    title: "",
                    body: "",
                    tags: [],
                    updatedAt: deletedAt,
                    deleted: true
                )
            case let .upsertEntry(title, body, tags, updatedAt):
                return ReplicatedJournalEntry(
                    recordId: delta.recordId,
                    revHash: revHash,
                    lamportTs: delta.lamportTs,
                    deviceId: delta.deviceId,
                    title: title,
                    body: body,
                    tags: tags,
                    updatedAt: updatedAt,
                    deleted: false
                )
            }
        }
    }

    // MARK: - Helpers

    private static func matchesAnyAncestorUpsert(deltas: [SyncDeltaPayload], entry: JournalEntry) -> String? {
        for d in deltas {
            if case let .upsertEntry(title, body, tags, _) = d.op,
               title == entry.title,
               body == entry.body,
               tags == entry.tags {
                return computeDeltaRevHash(d)
            }
        }
        return nil
    }

    private static func encodeJSONString(_ value: String) -> String {
        let enc = JSONEncoder()
        enc.outputFormatting = [.withoutEscapingSlashes]
        if let data = try? enc.encode(value), let str = String(data: data, encoding: .utf8) {
            return str
        }
        return "\"\""
    }

    private static func countVFrameFiles(in framesRoot: URL) -> Int {
        let fm = FileManager.default
        guard let streams = try? fm.contentsOfDirectory(at: framesRoot, includingPropertiesForKeys: nil) else {
            return 0
        }
        var total = 0
        for s in streams {
            guard let peers = try? fm.contentsOfDirectory(at: s, includingPropertiesForKeys: nil) else {
                continue
            }
            for p in peers {
                guard let files = try? fm.contentsOfDirectory(at: p, includingPropertiesForKeys: nil) else {
                    continue
                }
                for f in files {
                    let name = f.lastPathComponent
                    if name.hasSuffix(".vframe") && !name.hasPrefix(".") {
                        total += 1
                    }
                }
            }
        }
        return total
    }
}
