# Oscar web app

React 19, Vite, TanStack Router and Query, Tailwind and shadcn/ui. It talks to the Oscar backend
(`../backend`) and also serves the read-only kiosk boards.

```bash
npm ci
npm run dev         # http://localhost:5173, proxies /api to the backend on :8080
npm run typecheck
npm run build       # production build in dist/
```

Configuration is read at build time from `VITE_*` variables, for example `VITE_API_ORIGIN` for a
split-host deployment (see `../.env.example`). Conventions: [`../docs/DEVELOPMENT.md`](../docs/DEVELOPMENT.md).
