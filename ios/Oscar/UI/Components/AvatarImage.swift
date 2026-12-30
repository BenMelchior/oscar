import Observation
import SwiftUI

/// Loads the bearer-authenticated avatar bytes once per account and `version` and caches
/// them. `AsyncImage` cannot send the Authorization header, hence the model.
@MainActor
@Observable
final class AvatarLoader {
    private(set) var image: UIImage?
    private(set) var loadedKey: String?

    static func cacheKey(accountId: UUID, version: Int) -> String {
        "\(accountId.uuidString):\(version)"
    }

    func load(client: APIClient, version: Int, hasAvatar: Bool) async {
        let key = Self.cacheKey(accountId: client.accountId, version: version)
        guard hasAvatar else {
            image = nil
            loadedKey = key
            return
        }
        guard key != loadedKey else { return }
        loadedKey = key
        if let data = try? await client.avatar() {
            image = UIImage(data: data)
        } else {
            image = nil
        }
    }
}

struct AvatarImage: View {
    let hasAvatar: Bool
    var version = 0
    var size: CGFloat = 32

    @Environment(\.apiClient) private var client
    @State private var loader = AvatarLoader()

    var body: some View {
        Group {
            if let image = loader.image, hasAvatar {
                Image(uiImage: image)
                    .resizable()
                    .scaledToFill()
            } else {
                Image(systemName: "person.circle.fill")
                    .resizable()
                    .foregroundStyle(.secondary)
                    .padding(size * 0.08)
            }
        }
        .frame(width: size, height: size)
        .background(Color(.tertiarySystemFill))
        .clipShape(Circle())
        .task(id: "\(hasAvatar)-\(AvatarLoader.cacheKey(accountId: client.accountId, version: version))") {
            await loader.load(client: client, version: version, hasAvatar: hasAvatar)
        }
    }
}
