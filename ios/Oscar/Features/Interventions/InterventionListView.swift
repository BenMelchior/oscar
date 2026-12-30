import SwiftUI

/// Intervention list, gated by `alarms:see_own` / `alarms:see_all`. A member
/// without either permission gets an explicit notice rather than an empty
/// list that looks like a loading bug. Rows open the detail with
/// `alarms:view_details` or the row's own `canViewDetails` (answered coming).
struct InterventionListView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @State private var model: InterventionListModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: InterventionListModel(client: client))
    }

    private var canView: Bool {
        AlarmPermissions.canViewAlarms(user.permissions)
    }

    var body: some View {
        Group {
            if !canView {
                ContentUnavailableView(
                    "Keine Berechtigung",
                    systemImage: "lock",
                    description: Text("Dir fehlt die Berechtigung, Einsätze zu sehen.")
                )
            } else if model.isLoading, !model.hasLoaded {
                LoadingView()
            } else if let error = model.errorMessage, !model.hasLoaded {
                ErrorView(message: error) { Task { await model.reload() } }
            } else {
                list
            }
        }
        .screenBackground()
        .task {
            guard canView else { return }
            await model.loadIfNeeded()
        }
        .toolbar {
            if session.activeDemo != nil, canView {
                ToolbarItem(placement: .primaryAction) {
                    Button {
                        Task { await model.triggerDemoAlarm() }
                    } label: {
                        if model.isTriggeringDemoAlarm {
                            ProgressView()
                        } else {
                            Label("Demo-Alarm auslösen", systemImage: "bell.badge")
                        }
                    }
                    .disabled(model.isTriggeringDemoAlarm)
                    .accessibilityLabel("Demo-Alarm auslösen")
                }
            }
        }
        .alert(item: $model.demoAlarmAlert) { alert in
            Alert(title: Text(alert.title), message: Text(alert.message), dismissButton: .default(Text("OK")))
        }
    }

    /// One brand card per day, like Android; system `List` rows would be opaque.
    private var list: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 8) {
                if model.items.isEmpty {
                    Text("Keine Einsätze gefunden.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .card()
                }
                ForEach(model.sections) { section in
                    Text(section.title)
                        .font(.footnote.weight(.semibold))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 4)
                        .padding(.top, 12)
                        .accessibilityAddTraits(.isHeader)
                    VStack(spacing: 0) {
                        ForEach(Array(section.items.enumerated()), id: \.element.id) { index, intervention in
                            if index > 0 {
                                Divider().overlay(Color.brandBorder)
                            }
                            row(intervention)
                                .onAppear {
                                    if intervention.id == model.items.last?.id {
                                        Task { await model.loadMore() }
                                    }
                                }
                        }
                    }
                    .card(padding: 0)
                }
                footer
                    .padding(.top, 12)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .refreshable { await model.reload() }
    }

    @ViewBuilder
    private func row(_ intervention: InterventionListItem) -> some View {
        if AlarmPermissions.canOpenIntervention(user.permissions, item: intervention) {
            NavigationLink(value: Route.interventionDetail(alarmId: intervention.id)) {
                HStack {
                    InterventionRow(intervention: intervention)
                    Spacer(minLength: 8)
                    Image(systemName: "chevron.right")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.tertiary)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        } else {
            InterventionRow(intervention: intervention)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
                .padding(.vertical, 10)
        }
    }

    private var footer: some View {
        VStack(spacing: 8) {
            if model.isLoadingMore {
                ProgressView()
            } else if model.canLoadMore {
                Button("Weitere Einsätze laden") {
                    Task { await model.loadMore() }
                }
                .font(.caption.weight(.semibold))
            }
            if let error = model.errorMessage {
                InlineError(message: error)
            }
            Text("\(model.items.count) von \(model.total) Einsätzen")
                .font(.caption)
                .foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity)
    }
}

/// Uhrzeit · Stichwort · Ortschaft · Einsatzmittel.
struct InterventionRow: View {
    let intervention: InterventionListItem

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Text(Formatters.timeOrDash(intervention.alarmDatetime))
                .font(.caption.weight(.bold))
                .monospacedDigit()
                .frame(width: 44, alignment: .leading)
            VStack(alignment: .leading, spacing: 2) {
                Text(intervention.keyword ?? "-")
                    .font(.subheadline.weight(.semibold))
                Text(intervention.targetLocality ?? "-")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Text(intervention.resourceCalled ?? "-")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
        .padding(.vertical, 2)
    }
}
