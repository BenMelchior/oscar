import SwiftUI

/// Current shifts grouped into contiguous blocks with day headings — `ShiftsScreen.tsx`.
struct ShiftsView: View {
    let user: User

    @Environment(SessionModel.self) private var session
    @State private var model: ShiftsModel

    init(user: User, client: APIClient) {
        self.user = user
        _model = State(initialValue: ShiftsModel(client: client))
    }

    var body: some View {
        ScrollView {
            content
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
        }
        .screenBackground()
        .refreshable {
            await session.refreshUser()
            await model.load()
        }
        .task { await model.loadIfNeeded() }
    }

    @ViewBuilder
    private var content: some View {
        switch model.shifts {
        case .idle, .loading:
            LoadingView()
        case let .failed(message):
            ErrorView(message: message) { Task { await model.load() } }
        case .loaded:
            let blocks = model.blocks
            if blocks.isEmpty {
                Text("Keine aktuellen Schichten.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .card()
            } else {
                LazyVStack(alignment: .leading, spacing: 10) {
                    ForEach(Array(blocks.enumerated()), id: \.element.id) { index, block in
                        if index == 0 || !ShiftBlocks.sameLocalCalendarDay(block.anchor, blocks[index - 1].anchor) {
                            Text(Formatters.shiftDayHeading(block.anchor))
                                .font(.footnote.weight(.bold))
                                .padding(.top, index == 0 ? 0 : 12)
                        }
                        ShiftBlockCard(
                            block: block,
                            expandedRows: model.expandedRows,
                            currentUserHandle: user.handle,
                            onToggle: { model.toggleRow($0) }
                        )
                    }
                }
            }
        }
    }
}

/// One unit block: header with the full span, one row per merged same-team segment.
struct ShiftBlockCard: View {
    let block: ShiftContiguousBlock
    let expandedRows: Set<String>
    let currentUserHandle: String
    let onToggle: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text(block.unit.name).font(.headline)
                Text("\(Formatters.dateTime(block.startAt)) - \(Formatters.dateTime(block.endAt))")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            }
            VStack(spacing: 8) {
                ForEach(ShiftBlocks.mergeSameTeamRows(block.segments)) { row in
                    rowView(row)
                }
            }
            Text("Zeile antippen, um Personal einzublenden")
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.secondary)
        }
        .card()
    }

    private func rowView(_ row: MergedBlockRow) -> some View {
        let key = "\(block.id):\(row.rowKey)"
        let expanded = expandedRows.contains(key)
        return Button {
            withAnimation(.snappy) { onToggle(key) }
        } label: {
            VStack(alignment: .leading, spacing: 8) {
                HStack {
                    Text("\(Formatters.time(row.startAt)) - \(Formatters.time(row.endAt))")
                        .font(.footnote.weight(.bold))
                        .foregroundStyle(.primary)
                    Spacer()
                    StatusBadge(status: row.status)
                }
                if expanded {
                    ShiftAssignmentsList(assignments: row.assignments, currentUserHandle: currentUserHandle)
                }
            }
            .padding(12)
            .frame(maxWidth: .infinity)
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Color(.separator)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
