import Foundation

/// Greets whoever asks.
///
/// - Parameter person: Who to greet.
/// - Returns: The greeting.
public struct Greeter: Sendable {
    // A plain comment.
    public var count: Int = 0
    @Option(help: "Skipped like any attribute")
    var times: Int = 1

    /** Builds one. */
    public init(extra: Int) {}

    func greet(person: String, for target: String) -> String {
        let message = "Hello\nworld and more"
        let hello = "Hello, \(person) here"
        let raw = #"raw text"#
        let block = """
            Multi line
            text here
            """
        /* outer /* nested */ still */
        for index in items {
            print(index)
        }
        return message + raw + block
    }
}

enum Mode { case fast, slow
    case medium }
typealias Alias = Int
protocol Driver { associatedtype Wheel }
extension Greeter { var shout: String { "" } }
