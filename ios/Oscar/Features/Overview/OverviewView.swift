import SwiftUI

/// Dashboard: the open response rounds pinned on top (not a configurable widget), then the
/// widgets in the order and visibility of `overviewDashboardWidgets`.
struct OverviewView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @Environment(AppRouter.self) private var router
    @Environment(AlarmResponseOverlayModel.self) private var overlay
    @Environment(\.apiClient) private var client
    @State private var model: OverviewModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: OverviewModel(client: client))
    }

    var body: some View {
        @Bindable var model = model
        ScrollView {
            LazyVStack(spacing: 20) {
                OpenResponseRoundsCard(
                    state: model.openRounds,
                    pendingId: model.roundPendingId,
                    errorMessage: model.roundError
                ) { alarmId, answer in
                    Task { await model.respondToRound(alarmId: alarmId, answer: answer, user: user) }
                }
                ForEach(model.renderedWidgets(for: user)) { widget in
                    widgetView(widget.id)
                }
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
        }
        .screenBackground()
        .refreshable {
            await session.refreshUser()
            await model.loadAll(user: user)
        }
        .task {
            // One structured task: SwiftUI cancels it when the screen disappears, which also
            // ends the 60 s poll — even if that happens during the first load.
            await model.loadIfNeeded(user: user)
            await model.poll(user: user)
        }
        .onChange(of: user.overviewRostersExpanded, initial: true) { _, expanded in
            model.seedRostersExpanded(expanded, user: user)
        }
        .onChange(of: overlay.revision) {
            // Answered in the overlay: the pinned box and the recent rows' access follow.
            Task { await model.reloadAfterAnswer(user: user) }
        }
        .sheet(item: $model.statsPeriod) { period in
            InterventionStatsByUnitSheet(
                period: period,
                canViewAll: model.canViewAllRosters(user),
                entityNames: user.entityNames,
                client: client
            )
        }
    }

    @ViewBuilder
    private func widgetView(_ id: OverviewDashboardWidgetId) -> some View {
        switch id {
        case .currentShift:
            CurrentShiftCard(
                state: model.currentShift,
                currentUserHandle: user.handle
            )
        case .calendar:
            CalendarWidgetCard(state: model.calendars)
        case .interventionStats:
            InterventionStatsCard(state: model.stats) { period in
                model.statsPeriod = period
            }
        case .recentInterventions:
            RecentInterventionsCard(
                state: model.recent,
                hours: user.recentInterventionsHours,
                permissions: user.permissions
            ) { alarmId in
                router.navigate(to: .interventionDetail(alarmId: alarmId))
            }
        case .rosters:
            RostersCard(
                state: model.units,
                filter: { model.filteredUnits($0, for: user) },
                rosters: model.unitRosters,
                expanded: model.expandedUnits,
                currentUserHandle: user.handle,
                onToggle: { model.toggleUnit($0) }
            )
        case .activitySurveys:
            OpenSurveysCard(
                state: model.openSurveys,
                pendingId: model.surveyPendingId,
                errorMessage: model.surveyError,
                onOpen: { activityId in
                    router.navigate(to: .activitySurvey(activityId: activityId))
                },
                onRespond: { activityId, answer in
                    Task { await model.respondToSurvey(id: activityId, answer: answer) }
                }
            )
        }
    }
}

extension View {
    /// A dashboard widget like the web's: semibold title above the card, not inside it.
    func dashboardSection(_ title: String) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.headline)
                .padding(.horizontal, 4)
                .accessibilityAddTraits(.isHeader)
            card()
        }
    }
}
