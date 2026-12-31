# ios/ — Swift + SwiftUI

The native iOS app for Oscar. It is in TestFlight testing and not yet on the App Store
(see **Release builds**).

## Status

`xcodegen generate` followed by `xcodebuild … build test` succeeds against the
iOS simulator under Swift 6 with `-strict-concurrency=complete`, and
`swiftlint --strict` is clean. The `ios` job in
`.github/workflows/ci.yml` repeats the build-and-test steps on every change
under `ios/`.

## Generating the project

The Xcode project is generated from `project.yml`, not committed — a committed
`pbxproj` conflicts on every file addition.

```sh
brew install xcodegen swiftlint
xcodegen generate
open Oscar.xcodeproj
```

Verify (from `ios/`):

```sh
swiftlint lint --quiet --strict
xcodegen generate
xcodebuild -project Oscar.xcodeproj -scheme Oscar \
  -destination 'platform=iOS Simulator,name=iPhone 17' \
  -derivedDataPath DerivedData CODE_SIGNING_ALLOWED=NO build test
```

Pick any installed iPhone simulator (`xcrun simctl list devices available`); CI
uses `iPhone 16` on `macos-15`.

## Push entitlement and device builds

`project.yml` generates `Oscar/Oscar.entitlements` with `aps-environment:
development` and sets `UIBackgroundModes: remote-notification`. Simulator builds
run with `CODE_SIGNING_ALLOWED=NO`, so no team is needed. A **device** build
needs a signing team that owns the `lu.osc.oscar` identifier with the
Push Notifications capability. Put it in an uncommitted `Local.xcconfig`
(gitignored):

```
DEVELOPMENT_TEAM = ABCDE12345
CODE_SIGN_STYLE = Automatic
```

and select it under the project's Info → Configurations in Xcode, or pass
`DEVELOPMENT_TEAM=… CODE_SIGN_STYLE=Automatic` to `xcodebuild`. XcodeGen
refuses a missing `configFiles` entry, which is why `project.yml` does not
reference the file.

Push registration is skipped on the simulator (`#if targetEnvironment(simulator)`).
On a device the app asks for permission 1.5 s after sign-in, registers with APNs
and posts the device token (lowercase hex) to `POST /api/auth/me/push-token`
with `platform: "ios"`, the app version and the device name. The backend needs
`APNS_KEY_PATH`, `APNS_KEY_ID`, `APNS_TEAM_ID` (and `APNS_USE_SANDBOX=true` for
development builds) before anything is delivered.

## Several servers

One phone, several fire departments: the app keeps one signed-in session per Oscar server and
switches between them in-app.

- **Adding a server** — the login starts with the address of the instance as people know it
  from the browser (`oscar.example.org`; `https://` is added when missing). The field is empty
  in a release build and holds the local backend in a debug build
  (`AppConfig.defaultServerInput`; `OSCAR_API_BASE_URL` overrides it). "Adresse prüfen" runs
  `ServerResolver`: the web app's `/.well-known/oscar.json` names the API, and the API's
  `GET /api/public/instance` (stable `id`, `name` = `INSTANCE_NAME`, `webUrl` = `FRONTEND_URL`)
  has to name that web address back, or the login refuses ("Die Instanz bestätigt diese Adresse
  nicht"). An address without that file is taken as the API itself — local development and
  older instances. A 404 or a non-JSON answer from the API means "Kein Oscar-Server (oder
  zu alt)" and nothing is stored. Then email → code as before. More servers are added under
  Einstellungen → Konten → "+"; the current session stays signed in until the new login succeeds.
- **From the web app** — the login page and the user settings of the web app show a QR code and
  link `oscar://add-server?url=<web address>`. It opens the login with the address filled in
  and checked (or switches to the account when the instance is already signed in); the user
  still enters email and code.
- **A moved API** — an account keeps both addresses. When a request does not reach the API,
  the web app is asked again (at most every ten minutes) and the account follows to the new
  API address only if it is the same instance `id` and names the web address back
  (`APIRelocator`). Accounts stored before this get their web address from the server on the
  next start.
  Re-adding a URL that is already in the list re-logs that entry (same account id, no duplicate).
- **URL rule** (`ServerURL.normalize`) — `https` only, origin only (`scheme://host[:port]`,
  lowercased host, no path / query / fragment / credentials / trailing slash). Debug builds also
  accept `http` to `localhost` / `127.0.0.1` for a local backend.
- **Switching** — Konten (tap a row) or the avatar menu → "Konto wechseln". The tab subtree is
  rebuilt with the new account's client (`RootView` sets `\.apiClient`; `MainTabView` gets a
  new `.id` per switch), so nothing of the previous server stays on screen. "Abmelden" removes
  the active account from this device (`DELETE /me/push-token` + logout, best effort within
  5 s); the next account becomes active, or the login shows when it was the last.
- **Storage** — `AccountStore` keeps the account list and the active id in `UserDefaults`
  (`oscar_accounts`, `oscar_active_account_id`; no secrets). Each account's refresh token sits
  in the Keychain under `refresh_token:<accountId>`. The single-server builds' `refresh_token`
  item is deleted on first launch (`TokenStore.deleteLegacy()`); sessions are not migrated, the
  user signs in again.
- **Push** — the APNs token is registered on every account that is not waiting for a new login
  (`PushRegistrar.registerEverywhere()`, after restore, after every sign-in and whenever APNs
  rotates the token). Every push carries `instanceId` / `instanceName`; a tap looks the account
  up by `instanceId`, switches to it if needed and then routes the target. A push whose
  `instanceId` matches no account (or has none, from an old backend) shows as a banner but its
  tap is ignored. Titles are prefixed with the instance name (`"Feuerwehr B: Neuer Einsatz"`).
- **Refused session** — when a background server rejects the refresh token the account stays
  in the list with an "Anmeldung erneuern" badge and its push registration is forgotten
  locally; when it was the active one the login shows in reauth mode (server step skipped,
  "Anderes Konto verwenden" goes back to the server step, "Gespeicherte Konten" switches).
- **Firebase (Android only)** — every Oscar instance a phone is signed in to must use the same
  Firebase project; FCM rejects a token from another sender and the backend drops the device
  row. APNs has no such constraint, but each backend needs its own APNs key configuration for
  the same bundle id.

## Store identity

`PRODUCT_BUNDLE_IDENTIFIER` is `lu.osc.oscar`, the same identifier as the Android
`applicationId`. It was set before the first store release, so the first Oscar
release is a **new** App Store listing. If you publish your own build, use an
identifier you own. The app icon is a single 1024 px universal asset.

Versions are build settings in `project.yml`: `MARKETING_VERSION` (1.0.0) and
`CURRENT_PROJECT_VERSION`. Every upload needs a build number higher than the last.

## Release builds

Generate the project, then archive the `Oscar` scheme in the Release configuration
with your team (`DEVELOPMENT_TEAM`, automatic signing) and export it with
`method: app-store-connect`. Uploading needs an Apple ID signed in under Xcode →
Settings → Accounts, or an App Store Connect API key (`*.p8` is gitignored; keep
it outside the repository anyway). A release build names no server: the login's
address field starts empty.

One-time setup in the Apple Developer account / App Store Connect:

1. **Identifier** — Certificates, Identifiers & Profiles → Identifiers → App ID
   `lu.osc.oscar`, capability **Push Notifications** on. (Automatic
   signing creates it too, but without push you get a profile mismatch.)
2. **APNs key** — Keys → new key with Apple Push Notifications service. The
   backend needs `APNS_KEY_PATH`, `APNS_KEY_ID`, `APNS_TEAM_ID`. TestFlight
   builds get **production** device tokens: the backend serving them must run
   with `APNS_USE_SANDBOX=false`. It has one gateway flag, so a backend in
   production mode does not deliver to Xcode-installed debug builds and vice
   versa.
3. **App record** — App Store Connect → Apps → + New App: platform iOS, bundle
   ID `lu.osc.oscar`, SKU e.g. `oscar-ios`, primary language German.
   The name must be unique on the store; "Oscar" alone is likely taken.
4. **API key** (for scripted uploads, optional locally) — Users and Access →
   Integrations → App Store Connect API → team key, role **Admin** (App Manager
   cannot create the cloud-managed distribution certificate on first run).
5. **Upload** — archive and upload as above. Export compliance is answered by
   `ITSAppUsesNonExemptEncryption = false` (HTTPS only).
6. **Testers** — TestFlight → Internal Testing → add a group with team members;
   they get the build right after processing, no review. External testers need a
   Beta App Review first: fill in Test Information (feedback email, privacy
   policy URL) and **sign-in info** — the app signs in with the 6-digit code from the mail (the
   magic link opens the web app, not the iOS app), so give review a demo account
   whose mail you can read and answer within the review window — or point it at a
   demo server, where the Demo-Zugang card signs in without any mail.

`Resources/PrivacyInfo.xcprivacy` declares the UserDefaults required-reason API
(CA92.1) and the collected data (name, email, user ID, avatar photo, push
token; linked, app functionality, no tracking). Mirror that in the App Privacy
section of App Store Connect before going beyond internal testing.

## Screens

| Tab / sheet | Screens |
|---|---|
| Übersicht | Dashboard widgets in the user's order (Aktuelle Schicht, Kalender, Einsatzstatistik with by-unit pie sheet, Letzte Einsätze, Dienstpläne). Stats, recent interventions and calendars poll every 60 s while visible. |
| Schichten | Current shifts grouped into contiguous blocks with day headings; same-team segments merge; tap a row for the crew. |
| Dienstpläne | All units (filtered to own entities unless "Alle Fahrzeuge anzeigen"), detail with Monday-start week, Mo…So chips, current shift highlighted. |
| Einsätze | Paged list (25 per page, sections by UTC day), detail with alert card, description, map (Straße / Luftbild, tiles loaded through the backend's `/api/tiles`, never from a provider; "In Karte öffnen"; a note instead of the map once `detailsExpired`) and the called shift. Gated by `alarms:see_own` / `see_all` and `alarms:view_details`. |
| Kalender | Month grid (42 cells, three chips, "+n weitere") and stacked week list over the shared calendars, per-calendar filter, event editor with recurrence and the this / following / all scope dialog. |
| Einstellungen (sheet) | Theme (Hell / Dunkel / System), test push, email change (signs out on `sessionRevoked`), avatar, Übersicht widget order and windows, Benachrichtigungen per unit, "Meine Daten" (JSON export through the share sheet) with the own audit log (`GET /api/auth/me/audit-log`), and links to Datenschutz and Impressum from the server's instance info. |

Deep links: `oscar://interventions/{alarmId}`,
`oscar://rosters/{unitId}`, `oscar://activities/{activityId}`,
`oscar://alarm-response/{alarmId}` (Rückmeldung). `oscar://…?token=` magic links are parsed but
deliberately ignored: the mail link points to the web app and a link must not swap a session. Notification taps route on `targetScreen`
(`InterventionDetail` + `alarmId`, `Interventions`, `ActivitySurvey` + `activityId`,
`AlarmResponse` + `alarmId`); a cold-start tap is buffered until the session is restored.
An `AlarmResponse` tap or link, sign-in and every return to the foreground refresh the
full-screen response overlay, which asks about the newest open round the user has not answered
(one at a time, hidden at `respondUntil`). Answers can be changed on the Übersicht while the
round is open; the intervention detail shows them read-only.

## Layout

| Path | What |
|---|---|
| `API/APIClient.swift`, `API/APIClient+Endpoints.swift` | The only thing that talks HTTP. Actor; in-memory access token, coalesced refresh on 401, forced sign-out hook, multipart upload. |
| `API/TokenStore.swift` | Refresh token in the Keychain, `ThisDeviceOnly`, never `UserDefaults`. |
| `API/Models/` | Wire types, one file per backend area. **Casing is mixed** — explicit `CodingKeys` everywhere (`is_active`, the roster snake_case island). |
| `Domain/` | Pure value types with XCTest coverage: dashboard widgets, shift blocks, roster week, intervention grouping and stats, calendar dates/layout/recurrence/form, push routing. `AlarmPermissions` is the four-way duplicate shared with the other clients. |
| `App/` | `AppDelegate` (APNs callbacks, notification taps), `AppRouter` (tab + per-tab paths, pending deep link), `Route`. |
| `Features/` | SwiftUI screens; one `@MainActor @Observable` model per screen holding `Loadable` state. |
| `Push/PushRegistrar.swift` | Permission prompt, APNs token → backend. |
| `Theme/ThemePreference.swift` | Hell / Dunkel / System in `UserDefaults` (`oscar_mobile_theme`). |
| `UI/Components/` | Card style, status badge, loading/error states, crew lists, avatar, calendar icon. |

Conventions that apply here are in [`../docs/DEVELOPMENT.md`](../docs/DEVELOPMENT.md).

Not implemented yet: internship screens, calendar admin, the tablet week time grid,
offline caching.
