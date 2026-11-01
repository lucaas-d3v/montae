import { defineConfig, devices } from '@playwright/test'
import base from './playwright.config.ts'

/**
 * Roda os E2E no navegador contra o Nginx do `compose.yaml`, que precisa estar no ar, em vez do `vite preview`.
 * As instâncias locais do backend continuam: os testes as consultam para comparar valores, e o estado
 * "catálogo indisponível" depende da instância sem catálogo.
 */
const baseURL = process.env.E2E_BASE_URL ?? `http://127.0.0.1:${process.env.MONTAE_HTTP_PORT ?? '8088'}`
const webServers = Array.isArray(base.webServer) ? base.webServer : []

export default defineConfig({
  ...base,
  use: { ...base.use, baseURL },
  projects: [
    ...(base.projects ?? []),
    { name: 'docker-stack', testDir: './e2e-docker', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } } },
  ],
  webServer: webServers.filter((server) => server.name !== 'frontend'),
})
