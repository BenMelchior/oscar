package lu.osc.oscar.ui.calendar

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import lu.osc.oscar.domain.CalendarDates
import lu.osc.oscar.domain.CalendarView
import lu.osc.oscar.domain.Loadable
import lu.osc.oscar.ui.AppViewModelFactory
import lu.osc.oscar.ui.components.ErrorState
import lu.osc.oscar.ui.components.LoadingState
import lu.osc.oscar.ui.components.OscarCard

/** The Kalender tab — the web `/calendars` page for phones (stacked week list, month grid). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CalendarScreen(viewModel: CalendarViewModel = viewModel(factory = AppViewModelFactory)) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(Unit) { viewModel.start() }

    val calendarById = remember(state.calendars) { state.calendars.associateBy { it.id } }
    val title =
        CalendarDates.formatRangeTitle(
            if (state.view == CalendarView.WEEK) state.weekStart else state.anchor,
            state.windowEnd,
            state.view,
        )

    PullToRefreshBox(
        isRefreshing = state.isRefreshing,
        onRefresh = viewModel::refresh,
        modifier = Modifier.fillMaxSize(),
    ) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 8.dp),
        ) {
            OscarCard(contentPadding = PaddingValues(0.dp)) {
                CalendarToolbar(
                    title = title,
                    view = state.view,
                    canCreate = state.canCreate,
                    onViewChange = viewModel::setView,
                    onPrevious = { viewModel.shift(-1) },
                    onNext = { viewModel.shift(1) },
                    onToday = viewModel::today,
                    onFilter = { viewModel.setFilterOpen(true) },
                    onCreate = viewModel::openCreateDefault,
                )
                HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
                when (val events = state.events) {
                    Loadable.Loading -> {
                        LoadingState(
                            message = "Termine werden geladen …",
                            modifier = Modifier.padding(vertical = 48.dp),
                        )
                    }

                    is Loadable.Error -> {
                        ErrorState(
                            events.message,
                            onRetry = viewModel::retry,
                            modifier = Modifier.padding(vertical = 32.dp),
                        )
                    }

                    is Loadable.Success -> {
                        if (events.data.calendars.isEmpty()) {
                            Text(
                                "Dir sind noch keine Kalender freigegeben.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.fillMaxWidth().padding(24.dp),
                            )
                        } else if (state.view == CalendarView.WEEK) {
                            WeekDayList(
                                days = CalendarDates.weekDays(state.weekStart),
                                events = state.visibleEvents,
                                calendarById = calendarById,
                                canCreate = state.canCreate,
                                onEventClick = viewModel::openEdit,
                                onDayHeaderClick = viewModel::openCreateTimed,
                            )
                        } else {
                            MonthGrid(
                                anchor = state.anchor,
                                days = state.monthDays,
                                events = state.visibleEvents,
                                calendarById = calendarById,
                                canCreate = state.canCreate,
                                onEventClick = viewModel::openEdit,
                                onDayClick = viewModel::openCreateAllDay,
                                onMoreClick = viewModel::showWeekOf,
                            )
                        }
                    }
                }
            }
        }
    }

    if (state.filterOpen) {
        CalendarFilterSheet(
            calendars = state.calendars,
            hidden = state.hidden,
            onToggle = viewModel::toggleCalendar,
            onDismiss = { viewModel.setFilterOpen(false) },
        )
    }

    state.editor?.let { editor ->
        EventEditorSheet(
            editor = editor,
            writableCalendars = state.writableCalendars,
            onDismiss = viewModel::closeEditor,
            onFormChange = viewModel::updateForm,
            onToggleAllDay = viewModel::toggleAllDay,
            onSelectCalendar = viewModel::selectCalendar,
            onSave = viewModel::requestSave,
            onDelete = viewModel::requestDelete,
            onChooseScope = viewModel::chooseScope,
            onConfirmDelete = viewModel::confirmDelete,
            onCancelPrompt = viewModel::cancelPrompt,
        )
    }
}
