# Contributing to Oscar

Thanks for helping improve Oscar. Bug reports, ideas and pull requests are welcome.

## Licence

Oscar is licensed under the **GNU Affero General Public License v3.0 only** (`AGPL-3.0-only`),
see [`LICENSE`](LICENSE), with the additional permissions in [`NOTICE.md`](NOTICE.md). Every
contribution is published under these terms.

## Contributor License Agreement

Before a pull request can be merged, you sign the [Contributor License Agreement](CLA.md) once.
The CLA Assistant bot asks for it in your first pull request; signing is a single click with
your GitHub account.

In short: you keep the copyright to your contribution, and you grant the project maintainer a
licence to use it, including under licence terms other than the AGPL. That lets the maintainer
publish the iOS and Android apps in the app stores and offer hosted installations, which fund the
project. The open source release stays AGPL-3.0-only.

## Name and logo

The name "Oscar" and the Oscar logo are not covered by the code licence, see
[`TRADEMARKS.md`](TRADEMARKS.md).

## Pull requests

- One topic per pull request, with a description of what changes and why.
- Run the checks for every workspace you touch (see [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md)), for example
  `cargo clippy --all-targets -- -D warnings` and `cargo test` in `backend/` or
  `npm run typecheck` in `frontend/`.
- Commit messages are sentence-case imperative descriptions without a type prefix, for example
  "Add a source code link to the user menu".
- Never commit real alarm data, personal data, `.env` files or credentials.
