import SwiftUI

/// Kalender tab: month grid or stacked week list over the shared calendars.
struct CalendarView: View {
    @State private var model: CalendarModel
    private let client: APIClient

    init(client: APIClient) {
        self.client = client
        _model = State(initialValue: CalendarModel(client: client))
    }

    var body: some View {
        @Bindable var model = model
        VStack(spacing: 0) {
            CalendarToolbar(
                title: model.title,
                view: model.view,
                onViewChange: { model.setView($0) },
                onPrev: { model.shift(-1) },
                onNext: { model.shift(1) },
                onToday: { model.goToToday() }
            )
            Divider()
            content
        }
        .screenBackground()
        .toolbar {
            ToolbarItemGroup(placement: .topBarLeading) {
                Button {
                    model.filterPresented = true
                } label: {
                    Image(systemName: model.hidden.isEmpty
                        ? "line.3.horizontal.decrease.circle"
                        : "line.3.horizontal.decrease.circle.fill")
                }
                .accessibilityLabel("Kalender filtern")
                .disabled(model.calendars.isEmpty)
                if model.canCreate {
                    Button {
                        model.openCreate(CalendarDates.defaultSlot(model.defaultCreateDay()))
                    } label: {
                        Image(systemName: "plus")
                    }
                    .accessibilityLabel("Termin erstellen")
                }
            }
        }
        .task { model.loadIfNeeded() }
        .sheet(isPresented: $model.filterPresented) {
            CalendarFilterSheet(calendars: model.calendars, hidden: model.hidden) { model.toggleHidden($0) }
        }
        .sheet(item: $model.editor) { presentation in
            EventEditorView(
                presentation: presentation,
                calendars: model.calendars,
                client: client,
                onReload: { model.reload() }
            )
        }
    }

    @ViewBuilder
    private var content: some View {
        switch model.data {
        case .idle, .loading:
            LoadingView(text: "Termine werden geladen …")
                .frame(maxHeight: .infinity, alignment: .top)
        case let .failed(message):
            ErrorView(message: message) { model.reload() }
        case .loaded:
            if model.calendars.isEmpty {
                ContentUnavailableView(
                    "Keine Kalender",
                    systemImage: "calendar.badge.exclamationmark",
                    description: Text("Dir sind noch keine Kalender freigegeben.")
                )
            } else {
                ScrollView {
                    switch model.view {
                    case .month:
                        MonthGridView(
                            anchor: model.anchor,
                            days: model.days,
                            cells: model.eventsByDay,
                            calendarById: model.calendarById,
                            canCreate: model.canCreate,
                            onEvent: { model.openEdit($0) },
                            onDay: { model.openCreate(CalendarDates.allDaySlot($0)) },
                            onMore: { model.showWeek(of: $0) }
                        )
                    case .week:
                        WeekDayListView(
                            days: model.days,
                            eventsByDay: model.eventsByDay,
                            calendarById: model.calendarById,
                            canCreate: model.canCreate,
                            onEvent: { model.openEdit($0) },
                            onDayHeader: { model.openCreate(CalendarDates.defaultSlot($0)) }
                        )
                    }
                }
                .refreshable { await model.refresh() }
            }
        }
    }
}
