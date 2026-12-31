import path from 'path'
import { defineConfig, loadEnv, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'

const DISCOVERY_PATH = '/.well-known/oscar.json'

/**
 * `/.well-known/oscar.json`: how the mobile apps get from the web address a user types to the
 * API. `apiUrl` is `VITE_API_ORIGIN`; empty means "same origin as this page" (dev and preview,
 * where `/api` is proxied, and deployments with one host). The apps then ask the API for its
 * `webUrl` and only accept it when it points back here. In production nginx has to let this
 * one dot path through (`nginx.conf`).
 */
function oscarDiscovery(apiOrigin: string): Plugin {
  const body = `${JSON.stringify({ apiUrl: apiOrigin.trim().replace(/\/$/, '') })}\n`
  const serve = (
    req: { url?: string },
    res: { setHeader(name: string, value: string): void; end(body: string): void },
    next: () => void,
  ) => {
    if (req.url?.split('?')[0] !== DISCOVERY_PATH) {
      next()
      return
    }
    res.setHeader('Content-Type', 'application/json')
    res.setHeader('Cache-Control', 'no-cache')
    res.end(body)
  }
  return {
    name: 'oscar-discovery',
    configureServer(server) {
      server.middlewares.use(serve)
    },
    configurePreviewServer(server) {
      server.middlewares.use(serve)
    },
    generateBundle() {
      this.emitFile({ type: 'asset', fileName: DISCOVERY_PATH.slice(1), source: body })
    },
  }
}

// https://vite.dev/config/
export default defineConfig(({ mode }) => ({
  plugins: [react(), oscarDiscovery(loadEnv(mode, __dirname, 'VITE_').VITE_API_ORIGIN ?? '')],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  server: {
    host: '127.0.0.1',
    port: 5173,
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8080',
        changeOrigin: true,
      },
      '/health': {
        target: 'http://127.0.0.1:8080',
        changeOrigin: true,
      },
    },
  },
  preview: {
    port: 5174,
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8080',
        changeOrigin: true,
      },
      '/health': {
        target: 'http://127.0.0.1:8080',
        changeOrigin: true,
      },
    },
  },
}))
