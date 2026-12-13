import SwiftUI

/// Redirects cleanly to the Mac Key & Home Box presence screen.
public struct SyncStatusView: View {
    @Bindable private var store: SanctuaryStore

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        MacPresenceView(store: store)
    }
}
