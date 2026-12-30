import Foundation
import Observation

enum ScopeAction: Equatable {
    case save
    case delete
}

/// Save and delete of one event with the this / following / all scope choice —
/// the mutation half of `EventDialog.tsx`.
@MainActor
@Observable
final class EventEditorModel {
    let event: CalendarEvent?
    let calendars: [CalendarListItem]
    var form: EventFormState
    var scopePrompt: ScopeAction?
    var deleteConfirmPresented = false
    private(set) var isPending = false
    private(set) var errorMessage: String?
    private(set) var isFinished = false

    private let client: APIClient

    init(presentation: EventEditorPresentation, calendars: [CalendarListItem], client: APIClient) {
        self.client = client
        event = presentation.event
        self.calendars = calendars
        form = EventFormState(
            event: presentation.event,
            writableCalendars: calendars.filter(\.canWrite),
            defaults: presentation.defaults
        )
    }

    var isEdit: Bool {
        event != nil
    }

    var writableCalendars: [CalendarListItem] {
        calendars.filter(\.canWrite)
    }

    var eventCalendar: CalendarListItem? {
        guard let event else { return nil }
        return calendars.first { $0.id == event.calendarId }
    }

    var readOnly: Bool {
        isEdit && !(eventCalendar?.canWrite ?? false)
    }

    var title: String {
        if readOnly {
            return "Termin"
        }
        return isEdit ? "Termin bearbeiten" : "Termin erstellen"
    }

    /// `<Kalender> · externer Kalender, nur lesbar` / `· nur lesbar`.
    var readOnlyBanner: String? {
        guard readOnly, let eventCalendar else { return nil }
        let suffix = eventCalendar.kind == .ical ? " · externer Kalender, nur lesbar" : " · nur lesbar"
        return eventCalendar.name + suffix
    }

    var deleteConfirmTitle: String {
        "Termin „\(event?.summary ?? "")\" löschen?"
    }

    /// A recurring occurrence asks for a scope; everything else saves with `all`.
    func requestSave() {
        if isEdit, event?.isRecurring == true {
            scopePrompt = .save
        } else {
            Task { await save(scope: .all) }
        }
    }

    func requestDelete() {
        guard let event else { return }
        if event.isRecurring {
            scopePrompt = .delete
        } else {
            deleteConfirmPresented = true
        }
    }

    func choose(_ action: ScopeAction, scope: EditScope) {
        scopePrompt = nil
        Task {
            switch action {
            case .save: await save(scope: scope)
            case .delete: await delete(scope: scope)
            }
        }
    }

    func save(scope: EditScope) async {
        errorMessage = nil
        isPending = true
        defer { isPending = false }
        do {
            let payload = try form.buildPayload()
            if let event {
                _ = try await client.updateEvent(
                    calendarId: event.calendarId,
                    uid: event.uid,
                    payload,
                    scope: scope,
                    occurrenceStart: event.recurrenceId
                )
            } else {
                _ = try await client.createEvent(calendarId: form.calendarId, payload)
            }
            errorMessage = nil
            isFinished = true
        } catch {
            errorMessage = APIError.describe(error)
        }
    }

    func delete(scope: EditScope) async {
        guard let event else { return }
        errorMessage = nil
        isPending = true
        defer { isPending = false }
        do {
            try await client.deleteEvent(
                calendarId: event.calendarId,
                uid: event.uid,
                scope: scope,
                occurrenceStart: event.recurrenceId
            )
            errorMessage = nil
            isFinished = true
        } catch {
            errorMessage = APIError.describe(error)
        }
    }

    /// 409: the editor stays open and the caller reloads the window.
    var isConflict: Bool {
        errorMessage == APIClient.calendarMessage(for: 409)
    }
}
