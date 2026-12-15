import Foundation
import Network
import Observation

/// Continuously observes active network interfaces (`NWPathMonitor`) so Cold Phone Mode
/// warns immediately if Wi-Fi, Cellular, or Ethernet is ever enabled on an offline sanctuary device.
@Observable
@MainActor
public final class RadioSafetyMonitor {
    public private(set) var isNetworkActive = false
    public private(set) var activeInterfaces: [String] = []
    public private(set) var hasCheckedPath = false

    private var monitor: NWPathMonitor?
    private let queue = DispatchQueue(label: "digital.rall.vahren.radio-safety")

    public init() {}

    public func start() {
        guard monitor == nil else { return }
        let mon = NWPathMonitor()
        mon.pathUpdateHandler = { [weak self] path in
            var names: [String] = []
            if path.usesInterfaceType(.wifi) { names.append("Wi-Fi") }
            if path.usesInterfaceType(.cellular) { names.append("Cellular") }
            if path.usesInterfaceType(.wiredEthernet) { names.append("Ethernet") }
            if path.usesInterfaceType(.other) { names.append("Network") }
            let satisfied = path.status == .satisfied || !names.isEmpty
            let finalNames = names.isEmpty && satisfied ? ["Active Radio"] : names
            Task { @MainActor [weak self] in
                self?.isNetworkActive = satisfied
                self?.activeInterfaces = finalNames
                self?.hasCheckedPath = true
            }
        }
        monitor = mon
        mon.start(queue: queue)
    }

    public func stop() {
        monitor?.cancel()
        monitor = nil
    }

    public var summaryLabel: String {
        if !hasCheckedPath { return "Checking radios..." }
        if isNetworkActive {
            return activeInterfaces.joined(separator: ", ")
        }
        return "Offline (No Active Network)"
    }

    /// Deterministic test hook so unit tests can simulate radio detection without toggling host Wi-Fi.
    public func setSimulatedStateForTests(isActive: Bool, interfaces: [String] = []) {
        stop()
        isNetworkActive = isActive
        activeInterfaces = interfaces
        hasCheckedPath = true
    }
}
