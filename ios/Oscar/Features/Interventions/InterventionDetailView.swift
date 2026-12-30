import SwiftUI

/// Red alert card, description, map, the called shift and who is coming — `InterventionDetailScreen.tsx`.
struct InterventionDetailView: View {
    let alarmId: String
    let user: User

    @Environment(AppRouter.self) private var router
    @State private var model: InterventionDetailModel

    init(alarmId: String, user: User, client: APIClient) {
        self.alarmId = alarmId
        self.user = user
        _model = State(initialValue: InterventionDetailModel(alarmId: alarmId, client: client))
    }

    var body: some View {
        ScrollView {
            content
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
        }
        .screenBackground()
        .navigationTitle("Einsatz")
        .navigationBarTitleDisplayMode(.inline)
        .refreshable { await model.load() }
        .task { await model.loadIfNeeded() }
        .onChange(of: router.interventionDetailReloadRequests) {
            Task { await model.load() }
        }
    }

    @ViewBuilder
    private var content: some View {
        switch model.detail {
        case .idle, .loading:
            LoadingView()
        case let .failed(message):
            ErrorView(message: message) { Task { await model.load() } }
        case let .loaded(detail):
            VStack(spacing: 12) {
                alertCard(detail)
                if let description = detail.description?.trimmingCharacters(in: .whitespacesAndNewlines),
                   !description.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        SectionHeader(title: "Beschreibung")
                        Text(description).font(.body)
                    }
                    .card()
                }
                InterventionMapView(state: model.coordinate, detailsExpired: detail.detailsExpired)
                    .card()
                ForEach(detail.calledShifts, id: \.shift.id) { called in
                    calledShiftCard(called)
                }
                // The summary has the detail's access rule, so loading the detail is enough.
                if let summary = model.responses.value, summary.hasRound {
                    respondersCard(summary)
                }
            }
        }
    }

    private func alertCard(_ detail: InterventionDetail) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Self.keyword(detail))
                .font(.system(size: 24, weight: .bold))
            if let address = Self.address(detail) {
                Text(address).font(.callout).opacity(0.92)
            }
            Text(Self.timeLine(detail)).font(.caption).opacity(0.8)
            Text("Einsatznummer \(detail.incidentNumber)").font(.caption).opacity(0.8)
        }
        .foregroundStyle(.white)
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.red, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
    }

    /// Titled with the unit when the backend names it; an old backend gives no name.
    private func calledShiftCard(_ called: CalledShift) -> some View {
        let shift = called.shift
        return VStack(alignment: .leading, spacing: 8) {
            SectionHeader(title: "Alarmierte Schicht")
            if !called.unitName.isEmpty {
                Text(verbatim: called.unitName)
                    .font(.headline)
            }
            HStack(spacing: 8) {
                StatusBadge(status: shift.status)
                Text("\(Formatters.time(shift.startAt)) – \(Formatters.time(shift.endAt))")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            ShiftAssignmentsList(assignments: shift.assignments, currentUserHandle: user.handle)
        }
        .card()
    }

    /// Boxes, rate and names of the round, then the own answer — read-only here; it can only
    /// be changed on the overview while the round is open.
    private func respondersCard(_ summary: AlarmResponsesSummary) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            SectionHeader(title: "Rückmeldungen")
            Text(Self.windowLine(summary))
                .font(.caption)
                .foregroundStyle(summary.isOpen ? Color.secondary : Color.red)
            if let backupLine = Self.backupLine(summary) {
                Text(backupLine)
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            ResponseCountBoxes(counts: summary.counts, showRate: true)
                .padding(.vertical, 4)
            responderList(title: "Kommen", responders: summary.coming)
            responderList(title: "Kommen später", responders: summary.comingLater)
            responderList(title: "Kommen nicht", responders: summary.notComing)
            if let own = model.ownResponse.value {
                ownAnswer(own, isOpen: summary.isOpen)
            }
        }
        .card()
    }

    private func ownAnswer(_ own: AlarmResponseContext, isOpen: Bool) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Divider()
                .padding(.vertical, 4)
            HStack(spacing: 8) {
                Text("Meine Rückmeldung")
                    .font(.footnote.weight(.semibold))
                Spacer()
                Text(own.myAnswer?.label ?? "Keine Antwort")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(own.myAnswer?.color ?? .secondary)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background((own.myAnswer?.color ?? .secondary).opacity(0.12), in: Capsule())
            }
            if isOpen {
                Text("Ändern über das Dashboard, solange die Rückmeldung offen ist")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
        }
    }

    @ViewBuilder
    private func responderList(title: String, responders: [AlarmResponder]) -> some View {
        if !responders.isEmpty {
            Text(title)
                .font(.footnote.weight(.semibold))
                .padding(.top, 4)
            ForEach(responders) { responder in
                HStack(spacing: 8) {
                    Text(responder.displayName)
                        .font(.subheadline)
                    Spacer()
                    Text(Self.responderDetail(responder))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
            }
        }
    }

    static func windowLine(_ summary: AlarmResponsesSummary) -> String {
        summary.isOpen ? "Offen bis \(Formatters.time(summary.respondUntil))" : "Frist abgelaufen"
    }

    static func backupLine(_ summary: AlarmResponsesSummary) -> String? {
        guard let requestedAt = summary.backupRequestedAt else { return nil }
        let group = summary.backupGroupName?.trimmingCharacters(in: .whitespaces) ?? ""
        let name = group.isEmpty ? "Alarmgruppe" : group
        return "Verstärkung angefordert: \(name) um \(Formatters.time(requestedAt))"
    }

    /// "Schicht" for the crew, "Alarmgruppe · 11:21" for a backup answer.
    static func responderDetail(_ responder: AlarmResponder) -> String {
        guard let respondedAt = responder.respondedAt else { return responder.role.label }
        return "\(responder.role.label) · \(Formatters.time(respondedAt))"
    }

    static func keyword(_ detail: InterventionDetail) -> String {
        let trimmed = detail.keyword?.trimmingCharacters(in: .whitespaces) ?? ""
        return trimmed.isEmpty ? "Einsatz" : trimmed
    }

    static func timeLine(_ detail: InterventionDetail) -> String {
        var line = detail.alarmDatetime.map { Formatters.dateTime($0) } ?? "Zeitpunkt unbekannt"
        if let resource = detail.resourceCalled, !resource.isEmpty {
            line += " · \(resource)"
        }
        return line
    }

    /// `formatAddress`: street + locality on one line, municipality + region on the next.
    static func address(_ detail: InterventionDetail) -> String? {
        func join(_ parts: [String?]) -> String {
            parts.compactMap { $0?.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }.joined(separator: ", ")
        }
        let lines = [
            join([detail.targetStreet, detail.targetLocality]),
            join([detail.targetMunicipality, detail.targetRegion])
        ].filter { !$0.isEmpty }
        return lines.isEmpty ? nil : lines.joined(separator: "\n")
    }
}
