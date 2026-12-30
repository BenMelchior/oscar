import SwiftUI

/// Wiederholung, interval, weekday chips, end mode and the live description —
/// `RecurrenceFields` in EventDialog.tsx.
struct RecurrenceFieldsView: View {
    @Binding var form: EventFormState

    var body: some View {
        Section {
            Picker("Wiederholung", selection: Binding(
                get: { form.repeatFreq },
                set: { form.setRepeat($0) }
            )) {
                Text("Nie").tag(RecurrenceFreq?.none)
                ForEach(RecurrenceFreq.allCases) { freq in
                    Text(Recurrence.label(freq)).tag(RecurrenceFreq?.some(freq))
                }
            }
            if let freq = form.repeatFreq {
                LabeledContent(Recurrence.intervalLabel(freq)) {
                    TextField("1", text: $form.interval)
                        .keyboardType(.numberPad)
                        .multilineTextAlignment(.trailing)
                        .frame(width: 64)
                }
                if freq == .weekly {
                    weekdayChips
                }
                Picker("Endet", selection: $form.endMode) {
                    ForEach(RecurrenceEndMode.allCases) { mode in
                        Text(mode.label).tag(mode)
                    }
                }
                switch form.endMode {
                case .until:
                    DatePicker("Enddatum", selection: $form.until, displayedComponents: [.date])
                case .count:
                    LabeledContent("Anzahl Termine") {
                        TextField("10", text: $form.count)
                            .keyboardType(.numberPad)
                            .multilineTextAlignment(.trailing)
                            .frame(width: 64)
                    }
                case .never:
                    EmptyView()
                }
                if let preview = form.recurrencePreview() {
                    Label(preview, systemImage: "repeat")
                        .font(.footnote)
                        .foregroundStyle(.secondary)
                }
            }
        }
    }

    private var weekdayChips: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Wochentage").font(.subheadline)
            HStack(spacing: 6) {
                ForEach(Recurrence.weekdays) { weekday in
                    let active = form.weekdays.contains(weekday)
                    Button(Recurrence.label(weekday)) {
                        form.toggleWeekday(weekday)
                    }
                    .font(.caption.weight(.medium))
                    .foregroundStyle(active ? Color.white : .secondary)
                    .frame(maxWidth: .infinity, minHeight: 32)
                    .background(
                        active ? Color.accentColor : Color(.tertiarySystemFill),
                        in: RoundedRectangle(cornerRadius: 6)
                    )
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(active ? .isSelected : [])
                }
            }
        }
        .padding(.vertical, 4)
    }
}
