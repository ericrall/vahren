import Foundation
import os

public enum DiagnosticLevel: String, Sendable, Codable {
    case info
    case warn
    case error
}

public struct ConnectionDiagnosticEvent: Identifiable, Sendable, Codable, Equatable {
    public let id: UUID
    public let timestampUTC: String
    public let category: String
    public let level: DiagnosticLevel
    public let message: String

    public init(
        id: UUID = UUID(),
        timestampUTC: String = ConnectionDiagnosticsLog.isoNow(),
        category: String,
        level: DiagnosticLevel = .info,
        message: String
    ) {
        self.id = id
        self.timestampUTC = timestampUTC
        self.category = category
        self.level = level
        self.message = message
    }

    public var singleLine: String {
        "[\(timestampUTC)] [\(level.rawValue.uppercased())] [\(category)] \(message)"
    }
}

/// Strictly zero-plaintext, in-RAM ring buffer of operational Mac <-> iPhone connection,
/// Keychain status, and vault lifecycle events. Never records note text, chat text, titles,
/// passphrases, or cryptographic keys, and never writes to disk.
public final class ConnectionDiagnosticsLog: @unchecked Sendable {
    public static let shared = ConnectionDiagnosticsLog()

    private let lock = NSLock()
    private let maxEntries = 120
    private var entries: [ConnectionDiagnosticEvent] = []
    private let logger = Logger(subsystem: "digital.rall.vahren", category: "connection")

    public init() {}

    public func record(category: String, level: DiagnosticLevel = .info, _ message: String) {
        let event = ConnectionDiagnosticEvent(
            category: category,
            level: level,
            message: message
        )
        lock.lock()
        entries.append(event)
        if entries.count > maxEntries {
            entries.removeFirst(entries.count - maxEntries)
        }
        lock.unlock()

        switch level {
        case .info:
            logger.info("[\(category, privacy: .public)] \(message, privacy: .public)")
        case .warn:
            logger.warning("[\(category, privacy: .public)] \(message, privacy: .public)")
        case .error:
            logger.error("[\(category, privacy: .public)] \(message, privacy: .public)")
        }
    }

    public func snapshot() -> [ConnectionDiagnosticEvent] {
        lock.lock()
        defer { lock.unlock() }
        return entries
    }

    public func clear() {
        lock.lock()
        entries.removeAll(keepingCapacity: true)
        lock.unlock()
    }

    public func formattedReport(headerMetadata: [String: String] = [:]) -> String {
        let items = snapshot()
        var lines: [String] = [
            "Vahren iOS Safe Connection Diagnostics (Zero Plaintext / Zero Keys)",
            "Generated: \(Self.isoNow())",
        ]
        for key in headerMetadata.keys.sorted() {
            if let val = headerMetadata[key] {
                lines.append("\(key): \(val)")
            }
        }
        lines.append("---")
        if items.isEmpty {
            lines.append("(No events recorded in this session yet)")
        } else {
            lines.append(contentsOf: items.map(\.singleLine))
        }
        return lines.joined(separator: "\n")
    }

    public static func isoNow() -> String {
        let fmt = ISO8601DateFormatter()
        fmt.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return fmt.string(from: Date())
    }
}
