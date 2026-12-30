import SwiftUI

/// "Übersicht" settings: widget switches, drag order, recent-hours and calendar window.
struct DashboardSettingsView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @State private var model: DashboardSettingsModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: DashboardSettingsModel(client: client))
    }

    private var canReadCalendars: Bool {
        user.permissions.contains("calendars:read")
    }

    private var canReadAlarms: Bool {
        AlarmPermissions.canViewAlarms(user.permissions)
    }

    var body: some View {
        @Bindable var model = model
        List {
            Section {
                PageIntro(
                    title: "Übersicht",
                    description: "Passe Module, Reihenfolge und Kalender auf der Startseite an."
                )
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
            }

            Section {
                ForEach(model.widgets) { widget in
                    Toggle(OverviewDashboard.label(widget.id), isOn: Binding(
                        get: { widget.visible },
                        set: { model.setVisible(widget.id, $0, session: session) }
                    ))
                    .disabled(OverviewDashboard.isGated(
                        widget.id,
                        canReadCalendars: canReadCalendars,
                        canReadAlarms: canReadAlarms
                    ))
                    .moveDisabled(true)
                    if widget.id == .rosters {
                        rostersExpandedToggle(enabled: widget.visible)
                    }
                }
            } header: {
                Text("Module anzeigen")
            } footer: {
                Text(
                    "Blende Bereiche auf der Übersicht ein oder aus. Kalender und Einsatzstatistik sind nur "
                        + "verfügbar, wenn du die entsprechenden Berechtigungen hast."
                )
            }

            Section {
                ForEach(model.widgets) { widget in
                    Label(OverviewDashboard.label(widget.id), systemImage: "line.3.horizontal")
                        .labelStyle(OrderRowLabelStyle())
                }
                .onMove { source, destination in
                    model.move(from: source, to: destination, session: session)
                }
            } header: {
                Text("Reihenfolge")
            } footer: {
                Text("Ziehe an den Grifflinien, um die Reihenfolge auf der Übersicht zu ändern.")
            }

            if canReadAlarms {
                recentSection
            }
            if canReadCalendars {
                calendarSection
            }

            if model.isSavingWidgets {
                Section {
                    HStack(spacing: 8) {
                        ProgressView()
                        Text("Speichere…").font(.footnote).foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity)
                }
                .listRowBackground(Color.clear)
            }
        }
        .listStyle(.insetGrouped)
        .scrollContentBackground(.hidden)
        .screenBackground()
        .environment(\.editMode, .constant(.active))
        .navigationTitle("Übersicht")
        .navigationBarTitleDisplayMode(.inline)
        .scrollDismissesKeyboard(.interactively)
        .refreshable { await session.refreshUser() }
        .task(id: user) { model.sync(from: user) }
        .alert(item: $model.alert) { alert in
            Alert(title: Text(alert.title), message: Text(alert.message), dismissButton: .default(Text("OK")))
        }
    }

    /// Sits under the Dienstpläne switch: every row of that card starts with its shifts open.
    private func rostersExpandedToggle(enabled: Bool) -> some View {
        Toggle("Dienstpläne aufgeklappt starten", isOn: Binding(
            get: { model.rostersExpanded },
            set: { expanded in
                Task { await model.saveRostersExpanded(expanded, user: user, session: session) }
            }
        ))
        .padding(.leading, 16)
        .disabled(!enabled || model.isSavingRostersExpanded)
        .moveDisabled(true)
    }

    private var recentSection: some View {
        @Bindable var model = model
        return Section {
            LabeledContent("Zeitraum in Stunden (1–48)") {
                TextField("2", text: $model.recentHours)
                    .keyboardType(.numberPad)
                    .multilineTextAlignment(.trailing)
                    .frame(width: 72)
            }
            Button(model.isSavingHours ? "Speichern…" : "Speichern") {
                Task { await model.saveRecentHours(session: session) }
            }
            .disabled(!model.hoursDirty(user: user) || model.isSavingHours)
        } header: {
            Text("Letzte Einsätze")
        } footer: {
            Text(
                "Zeigt Einsätze der letzten Stunden auf der Übersicht. Das Modul wird ausgeblendet, "
                    + "wenn kein Einsatz im gewählten Zeitraum vorliegt."
            )
        }
    }

    private var calendarSection: some View {
        @Bindable var model = model
        return Section {
            Picker("Modus", selection: $model.calendarMode) {
                Text("Nächste Tage").tag(CalendarWindowMode.days)
                Text("Nächste Ereignisse").tag(CalendarWindowMode.events)
            }
            .pickerStyle(.segmented)
            if model.calendarMode == .days {
                LabeledContent("Anzahl Tage (1–30)") {
                    TextField("7", text: $model.calendarDays)
                        .keyboardType(.numberPad)
                        .multilineTextAlignment(.trailing)
                        .frame(width: 72)
                }
            } else {
                LabeledContent("Anzahl Ereignisse (1–100)") {
                    TextField("20", text: $model.calendarEvents)
                        .keyboardType(.numberPad)
                        .multilineTextAlignment(.trailing)
                        .frame(width: 72)
                }
            }
            Button(model.isSavingCalendar ? "Speichern…" : "Speichern") {
                Task { await model.saveCalendar(session: session) }
            }
            .disabled(!model.calendarDirty(user: user) || model.isSavingCalendar)
        } header: {
            Text("Kalender")
        } footer: {
            Text(
                "Steuert den Kalender auf der Startseite. Es werden die vom Administrator hinterlegten "
                    + "Kalenderquellen angezeigt."
            )
        }
    }
}

/// Title on the left; the system drag handle appears on the right in edit mode.
private struct OrderRowLabelStyle: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.title
    }
}
