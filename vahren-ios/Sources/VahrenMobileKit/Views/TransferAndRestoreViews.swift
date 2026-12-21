import SwiftUI
import UniformTypeIdentifiers
#if canImport(UIKit)
import CoreImage
import CoreImage.CIFilterBuiltins
import UIKit
#endif
#if canImport(AVFoundation) && canImport(UIKit)
@preconcurrency import AVFoundation
#endif

// MARK: - Native CoreImage QR Renderer

public struct QRCodeImageView: View {
    public let payload: String

    public init(payload: String) {
        self.payload = payload
    }

    public var body: some View {
        #if canImport(UIKit)
        if let uiImage = Self.makeQRImage(from: payload) {
            Image(uiImage: uiImage)
                .interpolation(.none)
                .resizable()
                .scaledToFit()
                .padding(14)
                .background(Color.white)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        } else {
            ContentUnavailableView("QR Unavailable", systemImage: "qrcode")
        }
        #else
        Image(systemName: "qrcode")
            .resizable()
            .scaledToFit()
            .frame(width: 160, height: 160)
        #endif
    }

    #if canImport(UIKit)
    private static func makeQRImage(from text: String) -> UIImage? {
        let context = CIContext()
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage else { return nil }
        let scaled = output.transformed(by: CGAffineTransform(scaleX: 10, y: 10))
        guard let cgImage = context.createCGImage(scaled, from: scaled.extent) else { return nil }
        return UIImage(cgImage: cgImage)
    }
    #endif
}

// MARK: - Native AVFoundation QR Scanner (iOS)

#if canImport(AVFoundation) && canImport(UIKit)
private struct CameraQRScannerView: UIViewControllerRepresentable {
    let continuous: Bool
    let onScanned: (String) -> Void
    let onError: (String) -> Void

    init(
        continuous: Bool = false,
        onScanned: @escaping (String) -> Void,
        onError: @escaping (String) -> Void
    ) {
        self.continuous = continuous
        self.onScanned = onScanned
        self.onError = onError
    }

    func makeUIViewController(context: Context) -> QRScannerController {
        let vc = QRScannerController()
        vc.continuous = continuous
        vc.onScanned = onScanned
        vc.onError = onError
        return vc
    }

    func updateUIViewController(_ uiViewController: QRScannerController, context: Context) {}

    final class QRScannerController: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
        var continuous = false
        var onScanned: ((String) -> Void)?
        var onError: ((String) -> Void)?
        private var captureSession: AVCaptureSession?
        private var previewLayer: AVCaptureVideoPreviewLayer?
        private var didDeliver = false
        private var lastDeliveredValue = ""

        override func viewDidLoad() {
            super.viewDidLoad()
            view.backgroundColor = .black
            configureSession()
        }

        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            previewLayer?.frame = view.bounds
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            stopSession()
        }

        private func configureSession() {
            let session = AVCaptureSession()
            guard let device = AVCaptureDevice.default(for: .video) else {
                onError?("Camera unavailable on this device. Paste the pairing code below instead.")
                return
            }
            do {
                let input = try AVCaptureDeviceInput(device: device)
                guard session.canAddInput(input) else {
                    onError?("Could not access camera input. Paste the pairing code below instead.")
                    return
                }
                session.addInput(input)
                let output = AVCaptureMetadataOutput()
                guard session.canAddOutput(output) else {
                    onError?("QR scanner unavailable. Paste the pairing code below instead.")
                    return
                }
                session.addOutput(output)
                output.setMetadataObjectsDelegate(self, queue: DispatchQueue.main)
                output.metadataObjectTypes = [.qr]

                let preview = AVCaptureVideoPreviewLayer(session: session)
                preview.videoGravity = .resizeAspectFill
                preview.frame = view.bounds
                view.layer.addSublayer(preview)
                self.previewLayer = preview
                self.captureSession = session

                nonisolated(unsafe) let sessionRef = session
                DispatchQueue.global(qos: .userInitiated).async {
                    sessionRef.startRunning()
                }
            } catch {
                onError?("Camera permission denied or unavailable. Paste the pairing code below instead.")
            }
        }

        private func stopSession() {
            nonisolated(unsafe) let sessionRef = captureSession
            captureSession = nil
            DispatchQueue.global(qos: .userInitiated).async {
                sessionRef?.stopRunning()
            }
        }

        nonisolated func metadataOutput(
            _ output: AVCaptureMetadataOutput,
            didOutput metadataObjects: [AVMetadataObject],
            from connection: AVCaptureConnection
        ) {
            guard let readable = metadataObjects.first as? AVMetadataMachineReadableCodeObject,
                  let value = readable.stringValue else { return }
            MainActor.assumeIsolated {
                if continuous {
                    if value == lastDeliveredValue { return }
                    lastDeliveredValue = value
                    onScanned?(value)
                } else {
                    guard !didDeliver else { return }
                    didDeliver = true
                    stopSession()
                    onScanned?(value)
                }
            }
        }
    }
}
#endif

// MARK: - 1. Receiver Sheet: Transfer or Restore Existing Vault (Screen 1 & Settings)

public struct RestoreAndTransferSheet: View {
    @Bindable private var store: SanctuaryStore
    private let onComplete: () -> Void

    private enum RestoreTab: String, CaseIterable, Identifiable {
        case qrCode = "Scan / Code"
        case backupFile = "Backup File"
        case homeBox = "Home Box"
        var id: String { rawValue }
    }

    @State private var selectedTab: RestoreTab = .qrCode
    @State private var pairingURI = ""
    @State private var showScanner = false
    @State private var scannerNotice: String?

    @State private var showFileImporter = false
    @State private var showAirGapScanner = false
    @State private var urDecoder = AnimatedURDecoder()
    @State private var selectedFileData: Data?
    @State private var selectedFileName: String?
    @State private var backupPassphrase = ""
    @State private var revealBackupPass = false

    @State private var homeBoxURL = ""
    @State private var recoveryWords = ""

    public init(store: SanctuaryStore, onComplete: @escaping () -> Void) {
        self.store = store
        self.onComplete = onComplete
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 18) {
                    Picker("Method", selection: $selectedTab) {
                        ForEach(RestoreTab.allCases) { tab in
                            Text(tab.rawValue).tag(tab)
                        }
                    }
                    .pickerStyle(.segmented)

                    switch selectedTab {
                    case .qrCode:
                        qrTransferSection
                    case .backupFile:
                        backupFileSection
                    case .homeBox:
                        homeBoxRestoreSection
                    }

                    if let err = store.errorMessage {
                        Text(err)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }
                }
                .padding()
            }
            .navigationTitle("Transfer or Restore")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { onComplete() }
                }
            }
            .fileImporter(
                isPresented: $showFileImporter,
                allowedContentTypes: [.data, .item],
                allowsMultipleSelection: false
            ) { result in
                switch result {
                case let .success(urls):
                    guard let url = urls.first else { return }
                    let accessed = url.startAccessingSecurityScopedResource()
                    defer { if accessed { url.stopAccessingSecurityScopedResource() } }
                    do {
                        selectedFileData = try Data(contentsOf: url)
                        selectedFileName = url.lastPathComponent
                        store.errorMessage = nil
                    } catch {
                        store.errorMessage = "Could not read backup file: \(error.localizedDescription)"
                    }
                case let .failure(err):
                    store.errorMessage = err.localizedDescription
                }
            }
            .sheet(isPresented: $showAirGapScanner) {
                NavigationStack {
                    ZStack(alignment: .bottom) {
                        #if canImport(AVFoundation) && canImport(UIKit)
                        CameraQRScannerView(
                            continuous: true,
                            onScanned: { frame in
                                if let progress = try? urDecoder.receiveFrame(frame), progress.isComplete,
                                   let payload = urDecoder.reconstructedPayload {
                                    selectedFileData = payload
                                    selectedFileName = "Optical Air-Gap Vault (\(payload.count) B)"
                                    store.errorMessage = nil
                                    showAirGapScanner = false
                                }
                            },
                            onError: { msg in
                                store.errorMessage = msg
                                showAirGapScanner = false
                            }
                        )
                        .ignoresSafeArea(edges: .bottom)
                        #else
                        Text("Optical QR scanning is available on iPhone.")
                        #endif

                        VStack(spacing: 8) {
                            let prog = urDecoder.progress
                            Text(
                                prog.totalParts > 0
                                    ? "Receiving Air-Gap Vault: \(prog.resolvedParts) / \(prog.totalParts) blocks (\(Int(prog.fraction * 100))%)"
                                    : "Point camera at the animated Vahren QR stream..."
                            )
                            .font(.subheadline.weight(.semibold))
                            ProgressView(value: prog.fraction)
                                .tint(SanctuaryTheme.vaultGold)
                        }
                        .padding(16)
                        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                        .padding()
                    }
                    .navigationTitle("Optical Air-Gap Scan")
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.inline)
                    #endif
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Close") { showAirGapScanner = false }
                        }
                    }
                }
            }
            .sheet(isPresented: $showScanner) {
                NavigationStack {
                    #if canImport(AVFoundation) && canImport(UIKit)
                    CameraQRScannerView(
                        onScanned: { code in
                            pairingURI = code
                            showScanner = false
                            scannerNotice = nil
                            Task {
                                let ok = await store.claimLocalDeviceTransfer(uri: code)
                                if ok { onComplete() }
                            }
                        },
                        onError: { msg in
                            scannerNotice = msg
                            showScanner = false
                        }
                    )
                    .ignoresSafeArea(edges: .bottom)
                    #else
                    Text("Camera scanning is available on iPhone.")
                    #endif
                }
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Close") { showScanner = false }
                    }
                }
            }
        }
    }

    private var qrTransferSection: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Move from an Old iPhone or Link Your Mac")
                .font(.headline)
            Text("On your existing iPhone or Mac Vahren.app, open Settings -> Link / Transfer to New Device on the same Wi-Fi, then scan the QR code or paste the pairing code below.")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            #if os(iOS)
            Button {
                scannerNotice = nil
                showScanner = true
            } label: {
                Label("Scan Transfer QR Code", systemImage: "qrcode.viewfinder")
                    .font(.headline)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .tint(SanctuaryTheme.vaultGold)
            #endif

            if let scannerNotice {
                Text(scannerNotice)
                    .font(.footnote)
                    .foregroundStyle(.orange)
            }

            VStack(alignment: .leading, spacing: 6) {
                Text("Or paste pairing code:")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                TextField("vahren://transfer?url=...", text: $pairingURI, axis: .vertical)
                    .font(.system(.footnote, design: .monospaced))
                    .textFieldStyle(.roundedBorder)
                    .lineLimit(2...4)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.never)
                    .textContentType(nil)
                    #endif
            }

            Button {
                let code = pairingURI
                Task {
                    let ok = await store.claimLocalDeviceTransfer(uri: code)
                    if ok { onComplete() }
                }
            } label: {
                HStack(spacing: 8) {
                    if store.isAuthenticating { ProgressView() }
                    Text(store.isAuthenticating ? "Receiving Encrypted Vault..." : "Claim & Link Vault")
                        .font(.headline)
                }
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)
            .disabled(pairingURI.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || store.isAuthenticating)
        }
    }

    private var backupFileSection: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Import Offline Encrypted Backup (.vahren-backup)")
                .font(.headline)
            Text("Select an encrypted .vahren-backup file received via AirDrop, USB drive, or Apple Files, then enter the backup passphrase used to create it.")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            Button {
                showFileImporter = true
            } label: {
                Label(
                    selectedFileName ?? "Choose .vahren-backup File",
                    systemImage: selectedFileData == nil ? "doc.badge.plus" : "checkmark.circle.fill"
                )
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .controlSize(.large)

            #if os(iOS)
            Button {
                urDecoder.reset()
                showAirGapScanner = true
            } label: {
                Label("Scan Animated Optical QR (Zero Wi-Fi)", systemImage: "qrcode.viewfinder")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
            .tint(SanctuaryTheme.vaultGold)
            .controlSize(.large)
            #endif

            HStack(spacing: 8) {
                Group {
                    if revealBackupPass {
                        TextField("Backup passphrase", text: $backupPassphrase)
                            .font(.system(.body, design: .monospaced))
                    } else {
                        SecureField("Backup passphrase", text: $backupPassphrase)
                    }
                }
                .textFieldStyle(.roundedBorder)
                .autocorrectionDisabled()
                #if os(iOS)
                .textInputAutocapitalization(.never)
                .textContentType(nil)
                #endif

                Button {
                    revealBackupPass.toggle()
                } label: {
                    Image(systemName: revealBackupPass ? "eye.slash" : "eye")
                        .foregroundStyle(.secondary)
                }
            }

            Button {
                guard let data = selectedFileData else { return }
                let pw = backupPassphrase
                Task {
                    let ok = await store.importEncryptedBackupData(data, passphrase: pw)
                    if ok { onComplete() }
                }
            } label: {
                HStack(spacing: 8) {
                    if store.isAuthenticating { ProgressView().tint(.black) }
                    Text(store.isAuthenticating ? "Decrypting Backup..." : "Decrypt & Import Vault")
                        .font(.headline)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 4)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .tint(SanctuaryTheme.vaultGold)
            .disabled(selectedFileData == nil || backupPassphrase.isEmpty || store.isAuthenticating)
        }
    }

    private var homeBoxRestoreSection: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Disaster Restore from Home Box (No Old Phone Needed)")
                .font(.headline)
            Text("Enter your vahren-node Home Box address and your 24-word Home Box Recovery Key to unwrap your root key and replay every encrypted note.")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            TextField("http://192.168.1.50:18770", text: $homeBoxURL)
                .textFieldStyle(.roundedBorder)
                .autocorrectionDisabled()
                #if os(iOS)
                .textInputAutocapitalization(.never)
                .keyboardType(.URL)
                .textContentType(nil)
                #endif

            TextField("Enter all 24 recovery words separated by spaces", text: $recoveryWords, axis: .vertical)
                .font(.system(.footnote, design: .monospaced))
                .textFieldStyle(.roundedBorder)
                .lineLimit(4...8)
                .autocorrectionDisabled()
                #if os(iOS)
                .textInputAutocapitalization(.never)
                .textContentType(nil)
                #endif

            Button {
                let words = recoveryWords
                let url = homeBoxURL
                Task {
                    let ok = await store.restoreFromHomeBox(wordsInput: words, relayURL: url)
                    if ok { onComplete() }
                }
            } label: {
                HStack(spacing: 8) {
                    if store.isAuthenticating { ProgressView().tint(.black) }
                    Text(store.isAuthenticating ? "Restoring Encrypted Notes..." : "Restore from Home Box")
                        .font(.headline)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 4)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .tint(SanctuaryTheme.vaultGold)
            .disabled(
                homeBoxURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    || recoveryWords.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                    || store.isAuthenticating
            )
        }
    }
}

// MARK: - 2. Sender Sheet: Link / Transfer to New Device (QR + 120s Timer)

public struct SendVaultTransferSheet: View {
    @Bindable private var store: SanctuaryStore
    private let onDismiss: () -> Void
    @State private var copiedURI = false
    @State private var remainingSeconds = 120

    public init(store: SanctuaryStore, onDismiss: @escaping () -> Void) {
        self.store = store
        self.onDismiss = onDismiss
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    if let banner = store.transferCompletedBanner {
                        VStack(spacing: 12) {
                            Image(systemName: "checkmark.shield.fill")
                                .font(.system(size: 48))
                                .foregroundStyle(SanctuaryTheme.familySage)
                            Text("Vault Linked")
                                .font(.title2.weight(.semibold))
                            Text(banner)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .multilineTextAlignment(.center)
                            Button("Done") { onDismiss() }
                                .buttonStyle(.borderedProminent)
                                .tint(SanctuaryTheme.vaultGold)
                        }
                        .padding(.top, 24)
                    } else if let offer = store.activeTransferOffer {
                        Text("Scan this QR code from Vahren on your new iPhone on the same Wi-Fi.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)

                        QRCodeImageView(payload: offer.uri)
                            .frame(maxWidth: 260, maxHeight: 260)

                        Text("Single-use encrypted session · Expires in \(remainingSeconds)s")
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(SanctuaryTheme.vaultGold)

                        Button {
                            #if canImport(UIKit)
                            UIPasteboard.general.string = offer.uri
                            #endif
                            copiedURI = true
                            Task {
                                try? await Task.sleep(for: .seconds(2))
                                copiedURI = false
                            }
                        } label: {
                            Label(copiedURI ? "Copied Pairing Code" : "Copy Pairing Code", systemImage: copiedURI ? "checkmark" : "doc.on.doc")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.bordered)

                        Text("Encrypted end-to-end with XChaCha20-Poly1305. Travel Decoy is never included.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                    } else if let err = store.errorMessage {
                        Text(err)
                            .font(.subheadline)
                            .foregroundStyle(.red)
                    } else {
                        ProgressView("Starting encrypted transfer session...")
                            .padding(.top, 40)
                    }
                }
                .padding()
            }
            .navigationTitle("Transfer to New Device")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") {
                        store.stopLocalDeviceTransfer()
                        onDismiss()
                    }
                }
            }
            .onAppear {
                #if os(iOS)
                UIApplication.shared.isIdleTimerDisabled = true
                #endif
            }
            .onDisappear {
                #if os(iOS)
                UIApplication.shared.isIdleTimerDisabled = false
                #endif
            }
            .task {
                await store.startLocalDeviceTransfer()
                while !Task.isCancelled {
                    if let exp = store.activeTransferOffer?.expiresAt {
                        remainingSeconds = max(0, Int(exp.timeIntervalSinceNow.rounded(.up)))
                    }
                    try? await Task.sleep(for: .seconds(1))
                }
            }
            .onDisappear {
                store.stopLocalDeviceTransfer()
            }
        }
    }
}

// MARK: - 3. Export Offline Encrypted Backup (.vahren-backup via AirDrop / Files)

public struct ExportEncryptedBackupSheet: View {
    @Bindable private var store: SanctuaryStore
    private let onDismiss: () -> Void

    @State private var passphrase = ""
    @State private var isRevealed = true
    @State private var exportedURL: URL?
    @State private var exportedArchiveData: Data?
    @State private var showOpticalPlayer = false
    @State private var localError: String?
    @State private var isExporting = false

    public init(store: SanctuaryStore, onDismiss: @escaping () -> Void) {
        self.store = store
        self.onDismiss = onDismiss
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Text("Create an encrypted .vahren-backup file you can AirDrop to a new iPhone or save on a USB drive. Travel Decoy is excluded.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)

                    HStack {
                        Button {
                            passphrase = PassphraseGenerator.generate(wordCount: 6)
                            isRevealed = true
                            exportedURL = nil
                        } label: {
                            Label("Suggest 6 Words", systemImage: "dice.fill")
                        }
                        .buttonStyle(.bordered)
                        .tint(SanctuaryTheme.vaultGold)

                        Spacer()

                        Button {
                            isRevealed.toggle()
                        } label: {
                            Image(systemName: isRevealed ? "eye.slash" : "eye")
                                .foregroundStyle(.secondary)
                        }
                    }

                    Group {
                        if isRevealed {
                            TextField("Backup passphrase (8+ characters)", text: $passphrase, axis: .vertical)
                                .font(.system(.body, design: .monospaced))
                        } else {
                            SecureField("Backup passphrase (8+ characters)", text: $passphrase)
                        }
                    }
                    .textFieldStyle(.roundedBorder)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.never)
                    .textContentType(nil)
                    #endif
                    .onChange(of: passphrase) { _, _ in
                        exportedURL = nil
                        localError = nil
                    }

                    if let localError {
                        Text(localError)
                            .font(.footnote)
                            .foregroundStyle(.red)
                    }

                    if let exportedURL {
                        ShareLink(
                            item: exportedURL,
                            subject: Text("Vahren Encrypted Vault Backup")
                        ) {
                            Label("AirDrop or Save .vahren-backup", systemImage: "square.and.arrow.up")
                                .font(.headline)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 4)
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                        .tint(SanctuaryTheme.familySage)

                        if exportedArchiveData != nil {
                            Button {
                                showOpticalPlayer = true
                            } label: {
                                Label("Play Animated Optical QR (Zero Wi-Fi / Air-Gap)", systemImage: "qrcode")
                                    .font(.headline)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 4)
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.large)
                            .tint(SanctuaryTheme.vaultGold)
                        }

                        Text("Encrypted file ready. Transfer via AirDrop or stream silently over camera QR with Wi-Fi and Bluetooth completely off.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    } else {
                        Button {
                            let pw = passphrase
                            isExporting = true
                            localError = nil
                            Task {
                                defer { isExporting = false }
                                do {
                                    let data = try await store.exportEncryptedBackupData(passphrase: pw)
                                    let stamp = ISO8601DateFormatter().string(from: Date()).replacingOccurrences(of: ":", with: "-")
                                    let url = FileManager.default.temporaryDirectory
                                        .appending(path: "Vahren-Backup-\(stamp).vahren-backup")
                                    try data.write(to: url, options: .atomic)
                                    exportedArchiveData = data
                                    exportedURL = url
                                } catch {
                                    localError = error.localizedDescription
                                }
                            }
                        } label: {
                            HStack(spacing: 8) {
                                if isExporting { ProgressView().tint(.black) }
                                Text(isExporting ? "Encrypting Backup..." : "Prepare Encrypted Backup File")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 4)
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                        .tint(SanctuaryTheme.vaultGold)
                        .disabled(passphrase.trimmingCharacters(in: .whitespacesAndNewlines).count < 8 || isExporting)
                    }
                }
                .padding()
            }
            .navigationTitle("Encrypted Backup")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { onDismiss() }
                }
            }
            .sheet(isPresented: $showOpticalPlayer) {
                if let archiveData = exportedArchiveData {
                    AnimatedOpticalQRPlayerSheet(payload: archiveData) {
                        showOpticalPlayer = false
                    }
                }
            }
        }
    }
}

public struct AnimatedOpticalQRPlayerSheet: View {
    private let payload: Data
    private let title: String
    private let subtitle: String
    private let onDismiss: () -> Void

    @State private var currentFrame = ""
    @State private var currentSeq = 1
    @State private var partCount = 1
    @State private var slowMode = false
    @State private var isPaused = false

    public init(
        payload: Data,
        title: String = "Show QR to Other Device",
        subtitle: String = "Point your other iPhone or Mac camera here. No Wi-Fi or cable needed.",
        onDismiss: @escaping () -> Void
    ) {
        self.payload = payload
        self.title = title
        self.subtitle = subtitle
        self.onDismiss = onDismiss
    }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 18) {
                Text(title)
                    .font(.headline)
                Text(subtitle)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)

                if !currentFrame.isEmpty {
                    QRCodeImageView(payload: currentFrame)
                        .frame(maxWidth: 300, maxHeight: 300)
                }

                Text(partCount <= 1 ? "Ready to scan" : "Part \(((currentSeq - 1) % max(1, partCount)) + 1) of \(partCount) · Keep pointing until finished")
                    .font(.caption.monospacedDigit())
                    .foregroundStyle(SanctuaryTheme.vaultGold)

                if partCount > 1 {
                    HStack(spacing: 12) {
                        Button(isPaused ? "Resume" : "Pause", systemImage: isPaused ? "play.fill" : "pause.fill") {
                            isPaused.toggle()
                        }
                        .buttonStyle(.bordered)

                        Button(slowMode ? "Faster" : "Slower", systemImage: "gauge.with.needle") {
                            slowMode.toggle()
                        }
                        .buttonStyle(.bordered)
                    }
                }

                Spacer()
            }
            .padding()
            .navigationTitle("Camera QR")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { onDismiss() }
                }
            }
            .onAppear {
                #if os(iOS)
                UIApplication.shared.isIdleTimerDisabled = true
                #endif
            }
            .onDisappear {
                #if os(iOS)
                UIApplication.shared.isIdleTimerDisabled = false
                #endif
            }
            .task {
                guard var encoder = try? AnimatedUREncoder(payload: payload, maxChunkBytes: 150) else { return }
                partCount = encoder.partCount
                currentFrame = encoder.nextFrame()
                currentSeq = 1
                while !Task.isCancelled {
                    let delayMs = slowMode ? 500 : 250
                    try? await Task.sleep(for: .milliseconds(delayMs))
                    if !isPaused {
                        currentFrame = encoder.nextFrame()
                        currentSeq += 1
                    }
                }
            }
        }
    }
}

// MARK: - 4. 24-Word Home Box Recovery Key Sheet

public struct HomeBoxRecoveryKeySheet: View {
    @Bindable private var store: SanctuaryStore
    private let onDismiss: () -> Void

    @State private var generatedWords: [String] = []
    @State private var isCreating = false
    @State private var localError: String?
    @State private var copiedWords = false

    public init(store: SanctuaryStore, onDismiss: @escaping () -> Void) {
        self.store = store
        self.onDismiss = onDismiss
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    if generatedWords.isEmpty {
                        Text("Save a 24-Word Home Box Recovery Key")
                            .font(.headline)
                        Text("This uploads a small encrypted root capsule to your own vahren-node Home Box and syncs all encrypted notes. If your iPhone is ever lost or destroyed, these 24 words restore your entire vault onto a new phone.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)

                        TextField("http://192.168.1.50:18770", text: $store.relayURL)
                            .textFieldStyle(.roundedBorder)
                            .autocorrectionDisabled()
                            #if os(iOS)
                            .textInputAutocapitalization(.never)
                            .keyboardType(.URL)
                            .textContentType(nil)
                            #endif

                        if let localError {
                            Text(localError)
                                .font(.footnote)
                                .foregroundStyle(.red)
                        }

                        Button {
                            isCreating = true
                            localError = nil
                            Task {
                                defer { isCreating = false }
                                do {
                                    generatedWords = try await store.createHomeBoxRecoveryKey()
                                } catch {
                                    localError = error.localizedDescription
                                }
                            }
                        } label: {
                            HStack(spacing: 8) {
                                if isCreating { ProgressView().tint(.black) }
                                Text(isCreating ? "Uploading Encrypted Capsule..." : "Generate 24-Word Key & Sync Home Box")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 4)
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                        .tint(SanctuaryTheme.vaultGold)
                        .disabled(store.relayURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isCreating)
                    } else {
                        Label("Encrypted capsule saved on Home Box", systemImage: "checkmark.shield.fill")
                            .font(.headline)
                            .foregroundStyle(SanctuaryTheme.familySage)

                        Text("Write down or print these 24 words in order and store them somewhere safe. Vahren never sees them.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)

                        LazyVGrid(columns: [GridItem(.flexible()), GridItem(.flexible())], spacing: 8) {
                            ForEach(Array(generatedWords.enumerated()), id: \.offset) { idx, word in
                                HStack {
                                    Text("\(idx + 1).")
                                        .font(.caption.monospacedDigit())
                                        .foregroundStyle(.secondary)
                                        .frame(width: 24, alignment: .trailing)
                                    Text(word)
                                        .font(.system(.subheadline, design: .monospaced).weight(.medium))
                                    Spacer()
                                }
                                .padding(.vertical, 6)
                                .padding(.horizontal, 10)
                                .background(
                                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                                        .fill(SanctuaryTheme.cardBackground)
                                )
                            }
                        }

                        Button {
                            #if canImport(UIKit)
                            UIPasteboard.general.string = generatedWords.joined(separator: " ")
                            #endif
                            copiedWords = true
                            Task {
                                try? await Task.sleep(for: .seconds(2))
                                copiedWords = false
                            }
                        } label: {
                            Label(copiedWords ? "Copied All 24 Words" : "Copy All 24 Words", systemImage: copiedWords ? "checkmark" : "doc.on.doc")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.bordered)
                    }
                }
                .padding()
            }
            .navigationTitle("Home Box Recovery Key")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") { onDismiss() }
                }
            }
        }
    }
}

// MARK: - 5. Zero-Radio Single-Note Optical QR Scanner (Mac <-> Cold Phone)

public struct ScanOpticalNoteSheet: View {
    @Bindable private var store: SanctuaryStore
    private let onDismiss: () -> Void

    @State private var decoder = AnimatedURDecoder()
    @State private var progressText = "Point camera at a Vahren Optical Note QR stream..."
    @State private var resolvedParts = 0
    @State private var totalParts = 0
    @State private var localError: String?
    @State private var importedTitle: String?
    @State private var isImporting = false

    public init(store: SanctuaryStore, onDismiss: @escaping () -> Void) {
        self.store = store
        self.onDismiss = onDismiss
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                if let importedTitle {
                    VStack(spacing: 16) {
                        Image(systemName: "checkmark.shield.fill")
                            .font(.system(size: 52))
                            .foregroundStyle(SanctuaryTheme.familySage)
                        Text("Encrypted Note Imported")
                            .font(.title2.weight(.semibold))
                        Text("\"\(importedTitle)\" decrypted strictly on this offline kernel with zero Wi-Fi, Bluetooth, or USB.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                            .multilineTextAlignment(.center)
                            .padding(.horizontal, 24)
                        Button("Open Vault") { onDismiss() }
                            .buttonStyle(.borderedProminent)
                            .tint(SanctuaryTheme.vaultGold)
                    }
                    .padding()
                } else {
                    #if os(iOS)
                    CameraQRScannerView(
                        continuous: true,
                        onScanned: { frame in
                            handleFrame(frame)
                        },
                        onError: { errMsg in
                            localError = errMsg
                        }
                    )
                    .ignoresSafeArea()
                    #else
                    VStack(spacing: 12) {
                        Image(systemName: "qrcode.viewfinder")
                            .font(.largeTitle)
                        Text("Camera scanning is available on iPhone.")
                            .foregroundStyle(.secondary)
                    }
                    #endif

                    VStack {
                        Spacer()
                        VStack(spacing: 8) {
                            Text(progressText)
                                .font(.subheadline.weight(.semibold))
                                .foregroundStyle(.white)
                                .multilineTextAlignment(.center)
                            if totalParts > 0 {
                                ProgressView(value: Double(resolvedParts), total: Double(totalParts))
                                    .tint(SanctuaryTheme.vaultGold)
                            }
                            if let localError {
                                Text(localError)
                                    .font(.caption)
                                    .foregroundStyle(.red)
                                    .multilineTextAlignment(.center)
                            }
                        }
                        .padding(14)
                        .background(.black.opacity(0.75), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                        .padding(.horizontal, 20)
                        .padding(.bottom, 28)
                    }
                }
            }
            .navigationTitle("Scan Optical Note QR")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { onDismiss() }
                }
            }
        }
    }

    private func handleFrame(_ raw: String) {
        guard !isImporting, importedTitle == nil else { return }
        guard raw.trimmingCharacters(in: .whitespacesAndNewlines).uppercased().hasPrefix("VUR1/") else {
            return
        }
        do {
            let prog = try decoder.receiveFrame(raw)
            resolvedParts = prog.resolvedParts
            totalParts = prog.totalParts
            progressText = "Captured \(prog.resolvedParts) / \(prog.totalParts) blocks (\(prog.receivedFrames) frames)"
            localError = nil
            if prog.isComplete, let payload = decoder.reconstructedPayload {
                isImporting = true
                Task {
                    defer { isImporting = false }
                    do {
                        let kind = OpticalPayloadKind.detect(payload)
                        guard kind == .singleNote else {
                            localError = "That QR is a full vault backup (VHRNBK01). Use Settings -> Advanced & High-Security -> Restore from File or 24 Words -> Scan Animated Optical QR."
                            decoder.reset()
                            return
                        }
                        let imported = try await store.importSingleNoteOpticalData(payload)
                        importedTitle = imported.title
                    } catch {
                        localError = error.localizedDescription
                        decoder.reset()
                    }
                }
            }
        } catch {
            localError = error.localizedDescription
        }
    }
}

// MARK: - 6. Universal QR Scanner (Auto-Detects Wi-Fi Link, Single Note, or Full Vault)

public struct UniversalQRScannerSheet: View {
    @Bindable private var store: SanctuaryStore
    private let onComplete: () -> Void

    @State private var decoder = AnimatedURDecoder()
    @State private var statusText = "Point camera at any Vahren QR code..."
    @State private var resolvedParts = 0
    @State private var totalParts = 0
    @State private var localError: String?
    @State private var successHeadline: String?
    @State private var successDetail: String?
    @State private var pendingBackupPayload: Data?
    @State private var backupPassphrase = ""
    @State private var revealPassphrase = false
    @State private var isWorking = false
    @State private var showManualCodeEntry = false
    @State private var manualPairingCode = ""

    public init(store: SanctuaryStore, onComplete: @escaping () -> Void) {
        self.store = store
        self.onComplete = onComplete
    }

    public var body: some View {
        NavigationStack {
            Group {
                if let headline = successHeadline {
                    VStack(spacing: 16) {
                        Image(systemName: "checkmark.circle.fill")
                            .font(.system(size: 54))
                            .foregroundStyle(SanctuaryTheme.familySage)
                        Text(headline)
                            .font(.title2.weight(.semibold))
                        if let detail = successDetail {
                            Text(detail)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .multilineTextAlignment(.center)
                                .padding(.horizontal, 24)
                        }
                        Button("Done") { onComplete() }
                            .buttonStyle(.borderedProminent)
                            .tint(SanctuaryTheme.vaultGold)
                            .controlSize(.large)
                    }
                    .padding()
                } else if let backupData = pendingBackupPayload {
                    Form {
                        Section {
                            VStack(alignment: .leading, spacing: 8) {
                                Label("Whole Vault Scanned", systemImage: "checkmark.shield.fill")
                                    .font(.headline)
                                    .foregroundStyle(SanctuaryTheme.familySage)
                                Text("Enter the one-time passphrase you picked on the other device to unlock and import your vault.")
                                    .font(.subheadline)
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.vertical, 4)

                            HStack(spacing: 8) {
                                Group {
                                    if revealPassphrase {
                                        TextField("Passphrase", text: $backupPassphrase)
                                            .font(.system(.body, design: .monospaced))
                                    } else {
                                        SecureField("Passphrase", text: $backupPassphrase)
                                    }
                                }
                                .autocorrectionDisabled()
                                #if os(iOS)
                                .textInputAutocapitalization(.never)
                                .textContentType(nil)
                                #endif
                                Button {
                                    revealPassphrase.toggle()
                                } label: {
                                    Image(systemName: revealPassphrase ? "eye.slash" : "eye")
                                        .foregroundStyle(.secondary)
                                }
                            }

                            if let localError {
                                Text(localError)
                                    .font(.footnote)
                                    .foregroundStyle(.red)
                            }

                            Button {
                                let pw = backupPassphrase
                                isWorking = true
                                localError = nil
                                Task {
                                    defer { isWorking = false }
                                    let ok = await store.importEncryptedBackupData(backupData, passphrase: pw)
                                    if ok {
                                        successHeadline = "Vault Ready"
                                        successDetail = "Your notes and shared key are now on this iPhone."
                                    } else {
                                        localError = store.errorMessage ?? "Wrong passphrase. Please try again."
                                    }
                                }
                            } label: {
                                HStack(spacing: 8) {
                                    if isWorking { ProgressView().tint(.black) }
                                    Text(isWorking ? "Unlocking Vault..." : "Unlock & Import Vault")
                                        .font(.headline)
                                }
                                .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.large)
                            .tint(SanctuaryTheme.vaultGold)
                            .disabled(backupPassphrase.isEmpty || isWorking)
                        }
                    }
                } else {
                    ZStack {
                        #if os(iOS)
                        CameraQRScannerView(
                            continuous: true,
                            onScanned: { code in
                                handleScannedCode(code)
                            },
                            onError: { err in
                                localError = err
                            }
                        )
                        .ignoresSafeArea()
                        #else
                        VStack(spacing: 12) {
                            Image(systemName: "qrcode.viewfinder")
                                .font(.largeTitle)
                            Text("Camera scanning is available on iPhone.")
                                .foregroundStyle(.secondary)
                        }
                        #endif

                        VStack {
                            Spacer()
                            VStack(spacing: 8) {
                                HStack(spacing: 8) {
                                    if isWorking {
                                        ProgressView()
                                            .tint(SanctuaryTheme.vaultGold)
                                            .scaleEffect(0.85)
                                    }
                                    Text(statusText)
                                        .font(.subheadline.weight(.semibold))
                                        .foregroundStyle(.white)
                                        .multilineTextAlignment(.center)
                                }
                                if totalParts > 0 {
                                    ProgressView(value: Double(resolvedParts), total: Double(totalParts))
                                        .tint(SanctuaryTheme.vaultGold)
                                }
                                if let localError {
                                    Text(localError)
                                        .font(.caption)
                                        .foregroundStyle(.red)
                                        .multilineTextAlignment(.center)
                                }
                            }
                            .padding(14)
                            .background(.black.opacity(0.78), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                            .padding(.horizontal, 20)
                            .padding(.bottom, 28)
                        }
                    }
                }
            }
            .navigationTitle("Scan")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Close") { onComplete() }
                }
                if successHeadline == nil && pendingBackupPayload == nil {
                    ToolbarItem(placement: .primaryAction) {
                        Button(showManualCodeEntry ? "Camera" : "Paste Code") {
                            localError = nil
                            showManualCodeEntry.toggle()
                        }
                    }
                }
            }
            .sheet(isPresented: $showManualCodeEntry) {
                NavigationStack {
                    Form {
                        Section("Paste Mac Pairing Code") {
                            TextField("vahren://pair-max?url=...", text: $manualPairingCode, axis: .vertical)
                                .font(.system(.footnote, design: .monospaced))
                                .lineLimit(3...6)
                                .autocorrectionDisabled()
                                #if os(iOS)
                                .textInputAutocapitalization(.never)
                                .textContentType(nil)
                                #endif
                            Button {
                                let code = manualPairingCode
                                showManualCodeEntry = false
                                handleScannedCode(code, fromManualPaste: true)
                            } label: {
                                Text("Link Now")
                                    .font(.headline)
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(SanctuaryTheme.vaultGold)
                            .disabled(manualPairingCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || isWorking)
                        }
                    }
                    .navigationTitle("Paste Pairing Code")
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.inline)
                    #endif
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { showManualCodeEntry = false }
                        }
                    }
                }
            }
        }
    }

    private func handleScannedCode(_ raw: String, fromManualPaste: Bool = false) {
        guard !isWorking, successHeadline == nil, pendingBackupPayload == nil else { return }
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)

        // 1. Unified Max Security Mac Link QR (vahren://pair-max?...)
        if LocalTransferClient.isPairMaxURI(trimmed) {
            if store.coldSanctuaryMode {
                localError = "You are in Offline Phone mode. Choose Camera Only on your Mac so zero Wi-Fi is used."
                return
            }
            isWorking = true
            statusText = "Activating Max Security with your Mac..."
            localError = nil
            Task {
                defer { isWorking = false }
                let ok = await store.claimMaxSecurityMacLink(uri: trimmed)
                if ok {
                    successHeadline = "Max Security Active"
                    successDetail = "Your Mac and iPhone now hold the keys together. Your iPhone stores its key half strictly on this phone (never in iCloud)."
                } else {
                    localError = store.errorMessage ?? "Could not link with your Mac. Make sure both devices are on the same Wi-Fi."
                    statusText = "Point camera at any Vahren QR code..."
                }
            }
            return
        }

        // 2. Local Wi-Fi device link QR (vahren://transfer?...)
        if trimmed.lowercased().hasPrefix("vahren://transfer?") {
            if store.coldSanctuaryMode {
                localError = "You are in Offline Phone mode. Choose Camera Only on the other device so no Wi-Fi is used."
                return
            }
            isWorking = true
            statusText = "Linking over local Wi-Fi..."
            localError = nil
            Task {
                defer { isWorking = false }
                let ok = await store.claimLocalDeviceTransfer(uri: trimmed)
                if ok {
                    successHeadline = "Devices Linked"
                    successDetail = "Your vault is now ready on this iPhone."
                } else {
                    localError = store.errorMessage ?? "Could not link over Wi-Fi. Make sure both devices are on the same network."
                    statusText = "Point camera at any Vahren QR code..."
                }
            }
            return
        }

        // 3. Camera-Only animated QR (single note or full vault)
        guard trimmed.uppercased().hasPrefix("VUR1/") else {
            if fromManualPaste {
                localError = "That does not look like a Vahren pairing code. Click Copy Code on your Mac's QR screen and paste the vahren://... link here."
            }
            return
        }
        do {
            let prog = try decoder.receiveFrame(trimmed)
            resolvedParts = prog.resolvedParts
            totalParts = prog.totalParts
            statusText = prog.totalParts > 1
                ? "Scanning... \(prog.resolvedParts) of \(prog.totalParts)"
                : "Reading..."
            localError = nil

            if prog.isComplete, let payload = decoder.reconstructedPayload {
                let kind = OpticalPayloadKind.detect(payload)
                switch kind {
                case .singleNote:
                    guard store.isUnlocked, store.activeMode == .real else {
                        localError = "Unlock your vault first to receive an individual note."
                        decoder.reset()
                        return
                    }
                    isWorking = true
                    Task {
                        defer { isWorking = false }
                        do {
                            let imported = try await store.importSingleNoteOpticalData(payload)
                            successHeadline = "Note Received"
                            successDetail = "\"\(imported.title)\" was saved to My Vault."
                        } catch {
                            localError = error.localizedDescription
                            decoder.reset()
                        }
                    }
                case .fullBackup:
                    pendingBackupPayload = payload
                    decoder.reset()
                case .unknown:
                    localError = "Unrecognized Vahren QR code."
                    decoder.reset()
                }
            }
        } catch {
            localError = error.localizedDescription
        }
    }
}

// MARK: - 7. Unified Move Whole Vault Sheet (Same Wi-Fi vs Camera Only)

public struct MoveWholeVaultSheet: View {
    enum TransferMethod: String, CaseIterable, Identifiable {
        case sameWiFi = "Same Wi-Fi"
        case cameraOnly = "Camera Only"
        var id: String { rawValue }
    }

    @Bindable private var store: SanctuaryStore
    private let onDismiss: () -> Void

    @State private var method: TransferMethod = .sameWiFi
    @State private var cameraPassphrase = ""
    @State private var revealPass = false
    @State private var cameraPayload: Data?
    @State private var isPreparingCamera = false
    @State private var localError: String?
    @State private var copiedURI = false
    @State private var remainingSeconds = 120

    public init(store: SanctuaryStore, onDismiss: @escaping () -> Void) {
        self.store = store
        self.onDismiss = onDismiss
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 18) {
                    Picker("Method", selection: $method) {
                        ForEach(TransferMethod.allCases) { m in
                            Text(m.rawValue).tag(m)
                        }
                    }
                    .pickerStyle(.segmented)
                    .onChange(of: method) { _, newValue in
                        localError = nil
                        if newValue == .sameWiFi && !store.coldSanctuaryMode && store.activeTransferOffer == nil {
                            Task { await store.startLocalDeviceTransfer() }
                        } else if newValue == .cameraOnly {
                            store.stopLocalDeviceTransfer()
                        }
                    }

                    if method == .sameWiFi {
                        sameWiFiBody
                    } else {
                        cameraOnlyBody
                    }
                }
                .padding()
            }
            .navigationTitle("Move Whole Vault")
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Done") {
                        store.stopLocalDeviceTransfer()
                        onDismiss()
                    }
                }
            }
            .onAppear {
                #if os(iOS)
                UIApplication.shared.isIdleTimerDisabled = true
                #endif
            }
            .onDisappear {
                #if os(iOS)
                UIApplication.shared.isIdleTimerDisabled = false
                #endif
            }
            .task {
                if store.coldSanctuaryMode {
                    method = .cameraOnly
                } else {
                    await store.startLocalDeviceTransfer()
                }
            }
            .task(id: store.activeTransferOffer?.sessionId) {
                guard store.activeTransferOffer != nil else { return }
                remainingSeconds = 120
                while remainingSeconds > 0 && store.activeTransferOffer != nil && !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(1))
                    remainingSeconds = max(0, remainingSeconds - 1)
                }
            }
            .onDisappear {
                store.stopLocalDeviceTransfer()
            }
            .sheet(isPresented: Binding(
                get: { cameraPayload != nil },
                set: { if !$0 { cameraPayload = nil } }
            )) {
                if let data = cameraPayload {
                    AnimatedOpticalQRPlayerSheet(
                        payload: data,
                        title: "Move Whole Vault (Camera Only)",
                        subtitle: "Tap Scan on your other device and point its camera here. Works in Airplane Mode."
                    ) {
                        cameraPayload = nil
                    }
                }
            }
        }
    }

    @ViewBuilder
    private var sameWiFiBody: some View {
        if store.coldSanctuaryMode {
            VStack(spacing: 12) {
                Image(systemName: "airplane.circle.fill")
                    .font(.system(size: 40))
                    .foregroundStyle(SanctuaryTheme.familySage)
                Text("Offline Phone Mode Is On")
                    .font(.headline)
                Text("Switch to Camera Only above to move your vault without turning on Wi-Fi.")
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            .padding(.top, 20)
        } else if let banner = store.transferCompletedBanner {
            VStack(spacing: 12) {
                Image(systemName: "checkmark.circle.fill")
                    .font(.system(size: 48))
                    .foregroundStyle(SanctuaryTheme.familySage)
                Text("Vault Linked")
                    .font(.title2.weight(.semibold))
                Text(banner)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                Button("Done") { onDismiss() }
                    .buttonStyle(.borderedProminent)
                    .tint(SanctuaryTheme.vaultGold)
            }
            .padding(.top, 20)
        } else if let offer = store.activeTransferOffer {
            Text("Tap Scan on your other iPhone or Mac on the same Wi-Fi and point it here.")
                .font(.subheadline)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)

            QRCodeImageView(payload: offer.uri)
                .frame(maxWidth: 260, maxHeight: 260)

            Text("Single-use code · Expires in \(remainingSeconds)s")
                .font(.caption.monospacedDigit())
                .foregroundStyle(SanctuaryTheme.vaultGold)

            Button {
                #if canImport(UIKit)
                UIPasteboard.general.string = offer.uri
                #endif
                copiedURI = true
                Task {
                    try? await Task.sleep(for: .seconds(2))
                    copiedURI = false
                }
            } label: {
                Label(copiedURI ? "Copied Code" : "Copy Pairing Code", systemImage: copiedURI ? "checkmark" : "doc.on.doc")
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.bordered)
        } else if let err = store.errorMessage {
            Text(err)
                .font(.subheadline)
                .foregroundStyle(.red)
        } else {
            ProgressView("Preparing QR code...")
                .padding(.top, 28)
        }
    }

    @ViewBuilder
    private var cameraOnlyBody: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Move Without Wi-Fi or Cables")
                .font(.headline)
            Text("Pick a one-time passphrase (8+ characters). Your other device will scan this screen and ask for that passphrase to unlock your vault.")
                .font(.subheadline)
                .foregroundStyle(.secondary)

            HStack(spacing: 8) {
                Group {
                    if revealPass {
                        TextField("One-time passphrase (8+ chars)", text: $cameraPassphrase)
                            .font(.system(.body, design: .monospaced))
                    } else {
                        SecureField("One-time passphrase (8+ chars)", text: $cameraPassphrase)
                    }
                }
                .textFieldStyle(.roundedBorder)
                .autocorrectionDisabled()
                #if os(iOS)
                .textInputAutocapitalization(.never)
                .textContentType(nil)
                #endif

                Button {
                    revealPass.toggle()
                } label: {
                    Image(systemName: revealPass ? "eye.slash" : "eye")
                        .foregroundStyle(.secondary)
                }
            }

            if let localError {
                Text(localError)
                    .font(.footnote)
                    .foregroundStyle(.red)
            }

            Button {
                let pw = cameraPassphrase
                isPreparingCamera = true
                localError = nil
                Task {
                    defer { isPreparingCamera = false }
                    do {
                        cameraPayload = try await store.exportEncryptedBackupData(passphrase: pw)
                    } catch {
                        localError = error.localizedDescription
                    }
                }
            } label: {
                HStack(spacing: 8) {
                    if isPreparingCamera { ProgressView().tint(.black) }
                    Text(isPreparingCamera ? "Preparing QR..." : "Show Camera-Only QR")
                        .font(.headline)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 4)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .tint(SanctuaryTheme.vaultGold)
            .disabled(cameraPassphrase.trimmingCharacters(in: .whitespacesAndNewlines).count < 8 || isPreparingCamera)
        }
    }
}
