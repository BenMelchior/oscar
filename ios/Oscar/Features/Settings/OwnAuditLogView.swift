import SwiftUI

/// What the server recorded about the signed-in member's account: when, what, from which IP.
struct OwnAuditLogView: View {
    @State private var model: OwnAuditLogModel

    init(client: APIClient) {
        _model = State(initialValue: OwnAuditLogModel(client: client))
    }

    var body: some View {
        Group {
            switch model.entries {
            case .idle, .loading:
                LoadingView()
            case let .failed(message):
                ErrorView(message: message) { Task { await model.load() } }
            case let .loaded(entries):
                list(entries)
            }
        }
        .screenBackground()
        .navigationTitle("Aktivitätsprotokoll")
        .navigationBarTitleDisplayMode(.inline)
        .task { await model.loadIfNeeded() }
    }

    private func list(_ entries: [OwnAuditLogEntry]) -> some View {
        List {
            Section {
                if entries.isEmpty {
                    Text("Keine Einträge vorhanden.")
                        .foregroundStyle(.secondary)
                }
                ForEach(entries) { entry in
                    VStack(alignment: .leading, spacing: 2) {
                        Text(verbatim: Self.title(of: entry))
                            .font(.callout.monospaced())
                        Text(verbatim: Self.detail(of: entry))
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                }
                if model.canLoadMore {
                    Button(model.isLoadingMore ? "Lädt…" : "Ältere Einträge laden") {
                        Task { await model.loadMore() }
                    }
                    .disabled(model.isLoadingMore)
                }
                if let message = model.loadMoreError {
                    Text(message).font(.footnote).foregroundStyle(.red)
                }
            } footer: {
                Text("Sicherheitsrelevante Vorgänge zu deinem Konto, z. B. Anmeldungen, Änderungen und Datenexport.")
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .refreshable { await model.load() }
    }

    private static func title(of entry: OwnAuditLogEntry) -> String {
        guard let type = entry.resourceType, !type.isEmpty else { return entry.action }
        return "\(entry.action) · \(type)"
    }

    private static func detail(of entry: OwnAuditLogEntry) -> String {
        let time = entry.createdAt.formatted(date: .numeric, time: .standard)
        guard let ip = entry.ipAddress, !ip.isEmpty else { return time }
        return "\(time) · \(ip)"
    }
}
