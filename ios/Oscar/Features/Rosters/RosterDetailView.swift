import SwiftUI

/// Monday-start week with Mo…So chips pinned above a horizontal day pager; the current
/// shift is highlighted and scrolled into view once — `RosterDetailScreen.tsx`.
struct RosterDetailView: View {
    let unitId: String
    let focusOnCurrent: Bool
    let user: User

    @Environment(SessionModel.self) private var session
    @Environment(AppRouter.self) private var router
    @State private var model: RosterDetailModel
    @State private var visiblePage: Int?

    init(unitId: String, focusOnCurrent: Bool, initialDay: Date? = nil, user: User, client: APIClient) {
        self.unitId = unitId
        self.focusOnCurrent = focusOnCurrent
        self.user = user
        _model = State(initialValue: RosterDetailModel(
            unitId: unitId,
            focusOnCurrent: focusOnCurrent,
            initialDay: initialDay,
            client: client
        ))
    }

    var body: some View {
        VStack(spacing: 0) {
            weekCard
                .padding(.horizontal, 16)
                .padding(.top, 12)
                .padding(.bottom, 8)
            content
        }
        .screenBackground()
        .navigationTitle(model.roster.value?.unit.name ?? "Dienstplan")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) { titleSwitcher }
        }
        .task { await model.loadIfNeeded() }
    }

    /// The title opens the other rosters of the same organisation. `.navigationTitle` stays set
    /// above because it is the back-button label of anything pushed on top.
    @ViewBuilder
    private var titleSwitcher: some View {
        let title = model.roster.value?.unit.name ?? "Dienstplan"
        if model.siblings.count > 1 {
            Menu {
                ForEach(model.siblings) { sibling in
                    Button {
                        switchTo(sibling)
                    } label: {
                        if sibling.id == unitId {
                            Label(sibling.name, systemImage: "checkmark")
                        } else {
                            Text(sibling.name)
                        }
                    }
                }
            } label: {
                HStack(spacing: 4) {
                    Text(title).font(.headline)
                    Image(systemName: "chevron.down").font(.caption.weight(.semibold))
                }
                .foregroundStyle(.primary)
            }
            .accessibilityLabel("\(title), Dienstplan wechseln")
        } else {
            Text(title).font(.headline)
        }
    }

    /// Replaces this screen instead of pushing, so Back still returns to the roster list.
    private func switchTo(_ sibling: RosterUnit) {
        guard sibling.id != unitId, !router.rostersPath.isEmpty else { return }
        router.rostersPath[router.rostersPath.count - 1] = .rosterDetail(
            unitId: sibling.id,
            focusOnCurrent: true,
            initialDay: model.selectedDay
        )
    }

    @ViewBuilder
    private var content: some View {
        switch model.roster {
        case .idle, .loading:
            statusScroll { LoadingView() }
        case let .failed(message):
            statusScroll { ErrorView(message: message) { Task { await model.load() } } }
        case .loaded:
            pager
        }
    }

    private func statusScroll(@ViewBuilder _ status: () -> some View) -> some View {
        ScrollView {
            status()
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
        }
        .refreshable { await refresh() }
    }

    private var pager: some View {
        ScrollView(.horizontal) {
            LazyHStack(spacing: 0) {
                ForEach(0 ..< RosterWeek.pagerPageCount(), id: \.self) { page in
                    RosterDayPage(
                        day: model.day(forPage: page),
                        isSelectedPage: page == model.selectedPage,
                        model: model,
                        user: user,
                        onRefresh: refresh
                    )
                    .containerRelativeFrame(.horizontal)
                }
            }
            .scrollTargetLayout()
        }
        .scrollTargetBehavior(.paging)
        .scrollIndicators(.hidden)
        .scrollPosition(id: $visiblePage)
        .onAppear { visiblePage = model.selectedPage }
        .onChange(of: visiblePage) { _, page in
            guard let page, page != model.selectedPage else { return }
            model.select(page: page)
        }
        .onChange(of: model.selectedPage) { _, page in
            guard page != visiblePage else { return }
            // Week chevrons jump further than a week: no point animating through every day.
            if let current = visiblePage, abs(page - current) <= 7 {
                withAnimation { visiblePage = page }
            } else {
                visiblePage = page
            }
        }
    }

    private func refresh() async {
        await session.refreshUser()
        await model.load()
    }

    private var weekCard: some View {
        VStack(spacing: 8) {
            HStack {
                Button { model.goToPreviousWeek() } label: { Image(systemName: "chevron.left") }
                    .disabled(!model.canGoToPreviousWeek)
                    .accessibilityLabel("Vorherige Woche")
                Spacer()
                Text(Self.weekRange(model.weekDates))
                    .font(.footnote.weight(.semibold))
                Spacer()
                Button { model.goToNextWeek() } label: { Image(systemName: "chevron.right") }
                    .disabled(!model.canGoToNextWeek)
                    .accessibilityLabel("Nächste Woche")
            }
            .buttonStyle(.bordered)
            HStack(spacing: 6) {
                ForEach(model.weekDates, id: \.self) { day in
                    dayChip(day)
                }
            }
        }
        .card()
    }

    private func dayChip(_ day: Date) -> some View {
        let selected = model.isSelected(day)
        let inRange = model.isInPagerRange(day)
        return Button {
            model.select(day: day)
        } label: {
            VStack(spacing: 2) {
                Text(RosterWeek.dayNames[RosterWeek.dayNameIndex(day)])
                    .font(.system(size: 10, weight: .bold))
                    .foregroundStyle(selected ? Color.accentColor : .secondary)
                Text(Formatters.shortDate(day))
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(selected ? Color.accentColor : .primary)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 6)
            .background(selected ? Color.accentColor.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 10))
            .overlay(
                RoundedRectangle(cornerRadius: 10)
                    .strokeBorder(selected ? Color.accentColor : Color(.separator))
            )
        }
        .buttonStyle(.plain)
        .disabled(!inRange)
        .opacity(inRange ? 1 : 0.4)
    }

    static func weekRange(_ dates: [Date]) -> String {
        guard let first = dates.first, let last = dates.last else { return "" }
        return "\(Formatters.dayMonthYear(first)) - \(Formatters.dayMonthYear(last))"
    }
}

/// One day of the pager: its own vertical scroll, pull to refresh, and the one-time
/// scroll to the active shift when it is the selected page.
private struct RosterDayPage: View {
    let day: Date
    let isSelectedPage: Bool
    let model: RosterDetailModel
    let user: User
    let onRefresh: () async -> Void

    var body: some View {
        let shifts = model.shifts(on: day)
        ScrollViewReader { proxy in
            ScrollView(.vertical) {
                VStack(alignment: .leading, spacing: 12) {
                    if shifts.isEmpty {
                        Text("Keine Schichten an diesem Tag.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .card()
                    } else {
                        ForEach(shifts) { shift in
                            RosterShiftCard(
                                shift: shift,
                                isActive: RosterWeek.isActive(shift),
                                currentUserHandle: user.handle
                            )
                            .id(shift.id)
                        }
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
            }
            .refreshable { await onRefresh() }
            .onChange(of: isSelectedPage && model.pendingScrollToActive, initial: true) { _, pending in
                guard pending else { return }
                model.pendingScrollToActive = false
                if let active = RosterWeek.findCurrentShift(shifts) {
                    withAnimation { proxy.scrollTo(active.id, anchor: .top) }
                }
            }
        }
    }
}

struct RosterShiftCard: View {
    let shift: RosterShift
    let isActive: Bool
    let currentUserHandle: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("\(Formatters.time(shift.startAt)) - \(Formatters.time(shift.endAt))")
                    .font(.footnote.weight(.bold))
                Spacer()
                StatusBadge(status: shift.status)
            }
            if isActive {
                Text("AKTUELLE SCHICHT")
                    .font(.system(size: 11, weight: .bold))
                    .tracking(0.4)
                    .foregroundStyle(Color.accentColor)
            }
            ShiftAssignmentsList(assignments: shift.assignments, currentUserHandle: currentUserHandle, variant: .detail)
        }
        .card()
        .overlay(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .strokeBorder(Color.accentColor, lineWidth: isActive ? 2 : 0)
        )
    }
}
