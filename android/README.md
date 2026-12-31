# android/ — Kotlin + Jetpack Compose

The native Android app for Oscar.

## Status

`./gradlew assembleDebug testDebugUnitTest lintDebug` and `ktlint "app/src/**/*.kt"` are green
in CI. Push has not been exercised on a device with real Firebase credentials yet, see "Push"
below.

## Toolchain

| Tool | Version |
|---|---|
| JDK | 17 (for example Temurin). Newer JDKs are not supported by this Gradle version. |
| Android SDK | platform **android-36**, build-tools 35.0.0 / 36.0.0, platform-tools; the emulator for local runs |
| Gradle | wrapper 8.14.3 (`./gradlew`, committed) |
| ktlint | 1.8.0; reads `.editorconfig` |

Point `JAVA_HOME` at the JDK and `ANDROID_HOME` at the SDK, or put `sdk.dir=…` into
`local.properties` (gitignored).

```bash
./gradlew assembleDebug testDebugUnitTest lintDebug
ktlint "app/src/**/*.kt"          # ktlint -F … auto-formats
```

`compileSdk` and `targetSdk` are 36. Dependencies that need compileSdk 37 (AGP 9, Kotlin 2.4,
Compose BOM 2026.x) are held back until the project moves to it. The dependency versions are
pinned in `gradle/libs.versions.toml`.

## Store identity

`applicationId` and the Kotlin namespace are `lu.osc.oscar`, the same identifier as the iOS
bundle id. It was set before the first store release, so the first Oscar release is a **new**
Play listing. Do not change the identifier again without deciding you want yet another listing.
If you publish your own build, use an identifier you own.

## Push (FCM)

Firebase needs `app/google-services.json`, which is per-project and **gitignored**. Obtain it
from the Firebase console: project → Android app with package `lu.osc.oscar` →
"Download google-services.json" and place it at `android/app/google-services.json`. The
`com.google.gms.google-services` plugin is applied only when that file exists, so the build
succeeds without it; at runtime `FirebaseApp.getApps()` is then empty and `PushRegistrar`
skips registration silently. In CI the file is written from the `GOOGLE_SERVICES_JSON` secret.

Flow: 1.5 s after sign-in `SessionViewModel` emits `RegisterPush` → `MainActivity` asks for
`POST_NOTIFICATIONS` (API 33+) → `PushRegistrar.registerEverywhere()` fetches the FCM token and
posts `{token, platform: "android", appVersion, deviceName}` to `POST /api/auth/me/push-token`
on every account that has a session (a rotated token is re-registered everywhere too).
Notifications use channel `default` (IMPORTANCE_HIGH); taps carry `targetScreen` / `alarmId` /
`instanceId` extras which `MainActivity` routes through `AppRouter` after switching to the
push's account (buffered until the session is restored).

## Several servers

A phone can be signed in to several Oscar backends at once (one account per server URL, each
with its own login). The login starts with the address of the instance as people know it from
the browser (`oscar.example.org`; `https://` is added when missing) — empty in a release build,
`http://10.0.2.2:8080` (`API_BASE_URL`) in debug. "Adresse prüfen" runs `ServerResolver`: the
web app's `/.well-known/oscar.json` names the API, and the API's `GET /api/public/instance`
(`webUrl` = `FRONTEND_URL`) has to name that web address back, or the login refuses. An address
without that file is taken as the API itself (local development, older instances; backends
without the endpoint answer 404 and are refused as "Kein Oscar-Server (oder zu alt)"). The web
app's QR code / link `oscar://add-server?url=<web address>` opens the login with the address
filled in and checked. An account keeps both addresses: when a request does not reach the API,
the web app is asked again (at most every ten minutes) and the account follows to the new API
only if it is the same instance. Further servers are added under
Profil → Konten → "Server hinzufügen" while the current session stays signed in; the avatar
menu and the Konten page switch between them. `ServerUrl.normalize` accepts https origins only
(debug: also http to `localhost`, `127.0.0.1`, `10.0.2.2`, which the debug
`network_security_config.xml` allows cleartext for); paths, queries and credentials are rejected.

- `data/AccountStore.kt` keeps the list (`oscar_accounts` prefs, JSON `ServerAccount`s + the
  active id); `data/TokenStore.kt` stores one refresh token per account (`refresh_token:<id>`);
  `data/ClientRegistry.kt` holds one `ApiClient` per account for the process lifetime, so a push
  from a background server can switch back to it. `SessionViewModel` restores only the active
  account; background accounts are not polled.
- A server that rejects an account's refresh token marks the entry "Anmeldung erneuern"; the
  entry stays until the user re-logs it (tap in Konten) or removes it. Removing an account runs
  `DELETE /api/auth/me/push-token` and `logout` on that server (best effort, 5 s), deletes the
  local token and — only when it was the last account — the FCM token.
- Every push carries `instanceId` / `instanceName` and a title prefixed with the server's
  `INSTANCE_NAME`. `OscarMessagingService` drops a push whose `instanceId` matches no account
  (including pushes from a backend too old to send one); a tap switches to the matching account
  and then routes as before. A notification the system posted while the app was in the
  background can't be filtered — its tap carries `instanceId` and is simply ignored when no
  account matches.
- Upgrading from a single-session build does **not** migrate the old token: it is deleted at
  launch and the user signs in again (server step prefilled).

**One Firebase project for all servers.** The FCM token is registered on every signed-in backend
and is only valid for the Firebase project `google-services.json` belongs to. Every Oscar instance
a phone is signed in to must therefore use the same Firebase project (the same service account
on the backend); a backend on another project gets a sender-mismatch error from FCM and drops the
device row.

## Map

`InterventionMap` is an osmdroid `MapView` whose tiles come from the backend's
`/api/tiles/street/{z}/{x}/{y}` (it proxies OpenStreetMap), never from a tile provider. The app
asks the backend for the tile access (base URL and token) before it shows the map. There is no
aerial ("Luftbild") layer on Android yet; the toggle is iOS-only. Coordinates always come from
the backend (`AlarmDetail` or `GET /api/alarms/{id}/location`); the app never geocodes.

## Running on the emulator

The debug build points at `http://10.0.2.2:8080`, the emulator's alias for the host's loopback,
so a local backend (`docker compose up -d`, `cargo run` in `backend/`) is reachable without
further setup. Release builds name no server: the login's address field starts empty.

```bash
$ANDROID_HOME/emulator/emulator -avd <name> &
./gradlew installDebug
```

Deep links for testing: `adb shell am start -a android.intent.action.VIEW -d "oscar://interventions/<alarmId>"`
(also `oscar://rosters/<unitId>`, `oscar://activities/<activityId>`,
`oscar://alarm-response/<alarmId>` for the Rückmeldung screen, `oscar://verify?token=…`,
`"oscar://add-server?url=https%3A%2F%2Foscar.example.org"` for the web app's add-server link).

## Release builds

`./gradlew bundleRelease -PoscarVersionCode=<n>`
builds `app-release.aab` for Play Console (Testing → Internal testing is the counterpart of
TestFlight). Play rejects an upload whose `versionCode` is not higher than every earlier one.
The release build is signed with the Play **upload key** from `keystore.properties` (gitignored,
template in `keystore.properties.example`) or the `OSCAR_UPLOAD_*` env vars; without either it
stays unsigned. Enroll in Play App Signing so Google holds the app signing key and a lost upload
key can be reset.

## Layout

| Path | What |
|---|---|
| `data/ApiClient.kt` | The only thing that talks HTTP; one per account, owned by `ClientRegistry`. In-memory access token, mutex-coalesced refresh on 401, `forcedSignOut` signal. |
| `data/AccountStore.kt`, `data/SessionManager.kt` | The signed-in servers and which one is active; the active account's client for the ViewModels. |
| `data/TokenStore.kt` | Refresh tokens (one per account) sealed with AES-256-GCM under a non-exportable Android Keystore key; excluded from backup. |
| `data/ThemePreferenceStore.kt` | Hell / Dunkel / System in plain `SharedPreferences` (not sensitive). |
| `data/model/*.kt` | Wire types, one file per backend area. **Casing is mixed** — every field carries `@SerialName`. |
| `domain/*.kt` | Pure helpers on `java.time` that mirror the web app's; unit-tested in `app/src/test`. |
| `push/` | Notification channel, FCM service, token registrar. |
| `ui/navigation/` | Type-safe routes, deep links, `AppRouter`. |
| `ui/{overview,shifts,rosters,interventions,settings,calendar}` | One `ViewModel` + `UiState` per screen. |

Conventions that apply here are in [`../docs/DEVELOPMENT.md`](../docs/DEVELOPMENT.md).
