import Foundation

public struct BRBClient: Sendable {
    public let baseURL: URL
    private let urlSession: URLSession

    public init(baseURL: URL, urlSession: URLSession = .shared) {
        self.baseURL = baseURL
        self.urlSession = urlSession
    }

    public func health() async throws -> BRBHealth {
        let url = baseURL.appendingPathComponent("health")
        let (data, response) = try await urlSession.data(from: url)

        guard let httpResponse = response as? HTTPURLResponse,
              (200..<300).contains(httpResponse.statusCode) else {
            throw BRBClientError.unhealthyResponse
        }

        return try JSONDecoder().decode(BRBHealth.self, from: data)
    }
}

public struct BRBHealth: Decodable, Sendable {
    public let status: String
    public let postgres: String
}

public enum BRBClientError: Error, Sendable {
    case unhealthyResponse
}
