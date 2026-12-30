import SwiftUI

/// Create / edit / read-only event sheet — `EventDialog.tsx`.
struct EventEditorView: View {
    let presentation: EventEditorPresentation
    let calendars: [CalendarListItem]
    let onReload: () -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var model: EventEditorModel

    init(
        presentation: EventEditorPresentation,
        calendars: [CalendarListItem],
        client: APIClient,
        onReload: @escaping () -> Void
    ) {
        self.presentation = presentation
        self.calendars = calendars
        self.onReload = onReload
        _model = State(initialValue: EventEditorModel(presentation: presentation, calendars: calendars, client: client))
    }

    var body: some View {
        @Bindable var model = model
        NavigationStack {
            Form {
                if let banner = model.readOnlyBanner, let eventCalendar = model.eventCalendar {
                    Section {
                        HStack(spacing: 8) {
                            CalendarIconBadge(icon: eventCalendar.icon, color: eventCalendar.color, size: 24)
                            Text(banner).font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                }
                EventEditorFields(form: $model.form, model: model)
                if let error = model.errorMessage {
                    Section { InlineError(message: error) }
                }
                if model.isEdit, !model.readOnly {
                    Section {
                        Button("Löschen", role: .destructive) { model.requestDelete() }
                            .disabled(model.isPending)
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .screenBackground()
            .navigationTitle(model.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(model.readOnly ? "Schließen" : "Abbrechen") { dismiss() }
                }
                if !model.readOnly {
                    ToolbarItem(placement: .confirmationAction) {
                        if model.isPending {
                            ProgressView()
                        } else {
                            Button("Speichern") { model.requestSave() }
                        }
                    }
                }
            }
        }
        .interactiveDismissDisabled(model.isPending)
        .recurringScopeDialog(action: $model.scopePrompt) { model.choose($0, scope: $1) }
        .confirmationDialog(
            model.deleteConfirmTitle,
            isPresented: $model.deleteConfirmPresented,
            titleVisibility: .visible
        ) {
            Button("Löschen", role: .destructive) {
                Task { await model.delete(scope: .all) }
            }
            Button("Abbrechen", role: .cancel) {}
        }
        .onChange(of: model.isFinished) { _, finished in
            guard finished else { return }
            onReload()
            dismiss()
        }
        .onChange(of: model.errorMessage) { _, message in
            // 409: keep the editor open but refresh the window behind it.
            if message != nil, model.isConflict {
                onReload()
            }
        }
    }
}

/// The editable fields; split out to keep the sheet's body small.
struct EventEditorFields: View {
    @Binding var form: EventFormState
    let model: EventEditorModel

    var body: some View {
        if !model.readOnly {
            Section {
                Picker("Kalender", selection: $form.calendarId) {
                    ForEach(model.writableCalendars) { calendar in
                        Text(calendar.name).tag(calendar.id)
                    }
                }
                .disabled(model.isEdit)
            }
        }

        Section {
            TextField("Titel", text: limited($form.summary, EventFormState.summaryLimit))
                .disabled(model.readOnly)
            Toggle("Ganztägig", isOn: Binding(
                get: { form.allDay },
                set: { form.setAllDay($0) }
            ))
            .disabled(model.readOnly)
            DatePicker(
                form.allDay ? "Von" : "Beginn",
                selection: $form.start,
                displayedComponents: form.allDay ? [.date] : [.date, .hourAndMinute]
            )
            .disabled(model.readOnly)
            DatePicker(
                form.allDay ? "Bis (einschließlich)" : "Ende",
                selection: $form.end,
                displayedComponents: form.allDay ? [.date] : [.date, .hourAndMinute]
            )
            .disabled(model.readOnly)
        }

        recurrenceSection

        Section {
            TextField("Ort", text: limited($form.location, EventFormState.locationLimit))
                .disabled(model.readOnly)
            TextField(
                "Beschreibung",
                text: limited($form.description, EventFormState.descriptionLimit),
                axis: .vertical
            )
                .lineLimit(3 ... 8)
                .disabled(model.readOnly)
        }
    }

    @ViewBuilder
    private var recurrenceSection: some View {
        if model.readOnly {
            if let event = model.event, event.isRecurring, let rule = event.rrule {
                Section {
                    Label(Recurrence.describe(rule, start: event.startAt), systemImage: "repeat")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
        } else if form.ruleLocked {
            Section {
                Text("Die Wiederholungsregel dieser Serie kann hier nicht bearbeitet werden.")
                    .font(.footnote)
                    .foregroundStyle(.secondary)
            }
        } else {
            RecurrenceFieldsView(form: $form)
        }
    }

    /// Caps the text length like the web `maxLength` attributes.
    private func limited(_ binding: Binding<String>, _ limit: Int) -> Binding<String> {
        Binding(
            get: { binding.wrappedValue },
            set: { binding.wrappedValue = String($0.prefix(limit)) }
        )
    }
}
