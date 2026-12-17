import Foundation
#if canImport(FoundationModels)
import FoundationModels
#endif

struct StatusPayload: Encodable {
    let available: Bool
    let detail: String
}

struct TurnInput: Decodable {
    let role: String
    let content: String
}

struct ChatRequest: Decodable {
    let system_prompt: String
    let messages: [TurnInput]
}

struct StreamChunk: Encodable {
    let token: String?
    let done: Bool?
    let model: String?
    let engine: String?
    let error: String?
}

func emitJSON<T: Encodable>(_ value: T) {
    let enc = JSONEncoder()
    enc.outputFormatting = [.withoutEscapingSlashes]
    if let data = try? enc.encode(value), let str = String(data: data, encoding: .utf8) {
        print(str)
        fflush(stdout)
    }
}

func checkAvailability() -> StatusPayload {
    #if canImport(FoundationModels)
    if #available(macOS 26.0, *) {
        switch SystemLanguageModel.default.availability {
        case .available:
            return StatusPayload(
                available: true,
                detail: "Apple On-Device Model is ready on this Mac (0 bytes downloaded, 100% offline)."
            )
        case .unavailable(let reason):
            return StatusPayload(
                available: false,
                detail: "Apple On-Device Model is currently unavailable (\(String(describing: reason))). Download a local Qwen 3 GGUF model or load a custom .gguf file instead."
            )
        }
    }
    #endif
    return StatusPayload(
        available: false,
        detail: "Apple On-Device Foundation Models require macOS 26+ on Apple Silicon. Download a local Qwen 3 GGUF model or load a custom .gguf file instead."
    )
}

func composeMultiTurnPrompt(_ turns: [TurnInput]) -> String {
    guard turns.count > 1 else {
        return turns.last?.content ?? ""
    }
    let history = turns.dropLast().suffix(10)
    var lines: [String] = ["Conversation so far:"]
    for t in history {
        let speaker = t.role == "assistant" ? "Assistant" : "User"
        lines.append("\(speaker): \(t.content)")
    }
    if let latest = turns.last {
        lines.append("\nLatest message from User:\n\(latest.content)")
    }
    return lines.joined(separator: "\n")
}

@main
struct VahrenAppleAI {
    static func main() async {
        let args = CommandLine.arguments
        let cmd = args.count > 1 ? args[1] : "status"

        if cmd == "status" {
            emitJSON(checkAvailability())
            return
        }

        if cmd == "chat" {
            let inputData = FileHandle.standardInput.readDataToEndOfFile()
            guard let req = try? JSONDecoder().decode(ChatRequest.self, from: inputData) else {
                emitJSON(StreamChunk(token: nil, done: true, model: nil, engine: nil, error: "Invalid JSON request on stdin."))
                return
            }

            #if canImport(FoundationModels)
            if #available(macOS 26.0, *) {
                let st = checkAvailability()
                guard st.available else {
                    emitJSON(StreamChunk(token: nil, done: true, model: nil, engine: nil, error: st.detail))
                    return
                }
                do {
                    // Explicitly bound to SystemLanguageModel.default (strictly on-device, never Private Cloud Compute).
                    let session = LanguageModelSession(
                        model: SystemLanguageModel.default,
                        instructions: req.system_prompt
                    )
                    let prompt = composeMultiTurnPrompt(req.messages)
                    let stream = session.streamResponse(to: prompt)
                    var emittedCount = 0
                    for try await snapshot in stream {
                        let full = snapshot.content
                        if full.count > emittedCount {
                            let startIdx = full.index(full.startIndex, offsetBy: emittedCount)
                            let delta = String(full[startIdx...])
                            emittedCount = full.count
                            if !delta.isEmpty {
                                emitJSON(StreamChunk(token: delta, done: nil, model: nil, engine: nil, error: nil))
                            }
                        }
                    }
                    emitJSON(StreamChunk(
                        token: nil,
                        done: true,
                        model: "Apple On-Device Model",
                        engine: "apple-foundation-models (macOS offline)",
                        error: nil
                    ))
                    return
                } catch {
                    emitJSON(StreamChunk(
                        token: nil,
                        done: true,
                        model: nil,
                        engine: nil,
                        error: error.localizedDescription
                    ))
                    return
                }
            }
            #endif
            emitJSON(StreamChunk(token: nil, done: true, model: nil, engine: nil, error: checkAvailability().detail))
            return
        }

        emitJSON(StreamChunk(token: nil, done: true, model: nil, engine: nil, error: "Unknown command: \(cmd)"))
    }
}
