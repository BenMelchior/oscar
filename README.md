# Oscar

Oscar is a fire department information service for a single organisation: real-time alarm and
intervention handling, roster and shift management, an internship ("Lehrrettungswache")
evaluation workflow, and token-gated kiosk boards. Sign-in is passwordless (magic link plus a
6-digit code).

Alarms are ingested from a mailbox over IMAP IDLE and fanned out to the web app, the kiosk
boards and the native apps (server-sent events and push). Maps, geocoding and tiles are served
by the backend only, so clients never contact a map or geocoding provider.

> **Alarm records are incident data.** Running Oscar means processing personal data, including
> patient details. You are responsible for the legal basis, retention and security of your
> installation. Oscar nulls alarm details a few hours after the last mail about an alarm
> (`ALARM_DETAIL_RETENTION_HOURS`, default 3), but that does not replace your own data
> protection assessment.

## Components

| Path        | What                                                    |
|-------------|---------------------------------------------------------|
| `backend/`  | Rust (Axum, SQLx, PostgreSQL) API, mail ingest, push    |
| `frontend/` | React 19 web app and kiosk boards                       |
| `ios/`      | Native iOS app (SwiftUI)                                |
| `android/`  | Native Android app (Jetpack Compose)                    |

Each app can be signed in to several Oscar servers at once. The web app, iOS and Android all
talk to the same HTTP API; `backend/src/handlers/` is the contract.

## Quick start (development)

```bash
cp .env.example .env            # set JWT_SECRET: openssl rand -base64 48
docker compose up -d            # Postgres, Mailhog, Radicale
./scripts/apply-migrations.sh
cd backend && cargo run -- create-admin --email you@example.org --handle ADMN01
cargo run                       # API on :8080
```

In a second terminal: `cd frontend && npm ci && npm run dev` (web app on :5173). Mails
(login links and codes) arrive in Mailhog at http://localhost:8025.

More: [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) (layout, conventions, migrations),
[`ios/README.md`](ios/README.md), [`android/README.md`](android/README.md).

## Deployment

`docker-compose.prod.yml` runs Postgres, the API and the static web app behind an external
Traefik. Copy `.env.example` to `.env` on the server and fill in the production section; every
variable the backend reads is documented there. The backend refuses to start in production with a
placeholder `JWT_SECRET`, without an alarm sender allow-list, or with insecure SMTP.

Apply schema changes with `./scripts/apply-migrations.sh` (pending migrations only, no data loss).

## Licence

Oscar is licensed under the **GNU Affero General Public License v3.0 only**
([`LICENSE`](LICENSE)) with the additional permissions in [`NOTICE.md`](NOTICE.md). If you run a
modified version for others over a network, AGPL section 13 requires you to offer them the
corresponding source: point `SOURCE_CODE_URL` in `frontend/src/lib/source-code.ts` (and its
equivalents in the iOS and Android apps) at your own repository.

The name "Oscar" and the logo are not covered by the code licence, see
[`TRADEMARKS.md`](TRADEMARKS.md). Contributions require a one-time
[CLA](CLA.md), see [`CONTRIBUTING.md`](CONTRIBUTING.md).

## Security

Please report vulnerabilities privately, see [`SECURITY.md`](SECURITY.md).
