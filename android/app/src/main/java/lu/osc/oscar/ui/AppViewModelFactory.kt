package lu.osc.oscar.ui

import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelProvider.AndroidViewModelFactory.Companion.APPLICATION_KEY
import androidx.lifecycle.viewmodel.CreationExtras
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import lu.osc.oscar.AppContainer
import lu.osc.oscar.OscarApplication
import lu.osc.oscar.data.ApiClient
import lu.osc.oscar.ui.activities.ActivitySurveyViewModel
import lu.osc.oscar.ui.alarmresponse.AlarmResponseOverlayViewModel
import lu.osc.oscar.ui.calendar.CalendarViewModel
import lu.osc.oscar.ui.interventions.AlarmResponseViewModel
import lu.osc.oscar.ui.interventions.InterventionDetailViewModel
import lu.osc.oscar.ui.interventions.InterventionListViewModel
import lu.osc.oscar.ui.login.SessionViewModel
import lu.osc.oscar.ui.overview.OverviewViewModel
import lu.osc.oscar.ui.rosters.RosterDetailViewModel
import lu.osc.oscar.ui.rosters.RostersViewModel
import lu.osc.oscar.ui.settings.CalDavSettingsViewModel
import lu.osc.oscar.ui.settings.DashboardSettingsViewModel
import lu.osc.oscar.ui.settings.NotificationSettingsViewModel
import lu.osc.oscar.ui.settings.OwnAuditLogViewModel
import lu.osc.oscar.ui.settings.SettingsViewModel
import lu.osc.oscar.ui.settings.TabBarSettingsViewModel
import lu.osc.oscar.ui.shifts.ShiftsViewModel

/**
 * Builds every ViewModel from the [AppContainer] hanging off the Application — no Context in
 * ViewModels. Server-data ViewModels get the active account's client; they live in the
 * per-account scope that `OscarApp` rebuilds on every switch, so none outlives its server.
 */
val AppViewModelFactory: ViewModelProvider.Factory =
    viewModelFactory {
        initializer {
            val container = container()
            SessionViewModel(
                container.accountStore,
                container.clientRegistry,
                container.pushRegistrar,
                container.router,
                container.alarmResponseRounds,
            )
        }
        initializer {
            val container = container()
            OverviewViewModel(container.activeClient(), container.alarmResponseRounds)
        }
        initializer { ShiftsViewModel(container().activeClient()) }
        initializer { RostersViewModel(container().activeClient()) }
        initializer { RosterDetailViewModel(container().activeClient()) }
        initializer { InterventionListViewModel(container().activeClient()) }
        initializer { InterventionDetailViewModel(container().activeClient()) }
        initializer { SettingsViewModel(container().activeClient(), container().themeStore) }
        initializer { DashboardSettingsViewModel(container().activeClient()) }
        initializer {
            val container = container()
            TabBarSettingsViewModel(container.activeClient(), container.router)
        }
        initializer { NotificationSettingsViewModel(container().activeClient()) }
        initializer { CalDavSettingsViewModel(container().activeClient()) }
        initializer { OwnAuditLogViewModel(container().activeClient()) }
        initializer { CalendarViewModel(container().activeClient()) }
        initializer { ActivitySurveyViewModel(container().activeClient()) }
        initializer { AlarmResponseViewModel(container().activeClient()) }
        initializer {
            val container = container()
            AlarmResponseOverlayViewModel(container.alarmResponseRounds, container.router)
        }
    }

private fun CreationExtras.container(): AppContainer {
    val app = requireNotNull(this[APPLICATION_KEY]) { "APPLICATION_KEY is set by the ViewModelProvider" }
    return (app as OscarApplication).container
}

private fun AppContainer.activeClient(): ApiClient =
    requireNotNull(sessionManager.activeClient.value) {
        "Server-data ViewModels are only created inside the signed-in subtree, where an account is active"
    }
