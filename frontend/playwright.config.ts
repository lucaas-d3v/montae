import { defineConfig, devices } from '@playwright/test'

/**
 * E2E contra o backend Rust real. Duas instâncias: uma com o catálogo do repositório e outra apontando
 * para um arquivo inexistente, para exercitar o estado "catálogo indisponível" sem mock.
 * Rode com `npm run test:e2e`, que gera o build de produção antes.
 */
const backendCommand = 'cargo run --release --manifest-path ../backend/Cargo.toml --bin montador-backend'
const previewCommand = (port: number) => `npx vite preview --host 127.0.0.1 --port ${port} --strictPort`

export default defineConfig({
  testDir: './e2e',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  workers: 3,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: 'http://127.0.0.1:14173',
    locale: 'pt-BR',
    timezoneId: 'America/Sao_Paulo',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    {
      name: 'desktop',
      testIgnore: /mobile\.spec\.ts/,
      use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 } },
    },
    {
      name: 'mobile',
      testMatch: /mobile\.spec\.ts/,
      use: { ...devices['Pixel 5'], viewport: { width: 360, height: 740 } },
    },
  ],
  webServer: [
    {
      name: 'backend',
      command: backendCommand,
      url: 'http://127.0.0.1:18080/health',
      env: { MONTADOR_PORT: '18080', RUST_LOG: 'warn' },
      reuseExistingServer: true,
      timeout: 300_000,
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2_000 },
    },
    {
      name: 'backend-sem-catalogo',
      command: backendCommand,
      // Sem catálogo, /health responde 503 de propósito; o catálogo continua respondendo 200 com o estado.
      url: 'http://127.0.0.1:18081/api/v1/catalog/components',
      env: { MONTADOR_PORT: '18081', MONTADOR_CATALOG_PATH: '/nonexistent/montae-e2e/catalog.json', RUST_LOG: 'warn' },
      reuseExistingServer: true,
      timeout: 300_000,
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2_000 },
    },
    {
      name: 'frontend',
      command: previewCommand(14173),
      url: 'http://127.0.0.1:14173',
      env: { VITE_PROXY_TARGET: 'http://127.0.0.1:18080' },
      reuseExistingServer: true,
    },
    {
      name: 'frontend-sem-catalogo',
      command: previewCommand(14174),
      url: 'http://127.0.0.1:14174',
      env: { VITE_PROXY_TARGET: 'http://127.0.0.1:18081' },
      reuseExistingServer: true,
    },
  ],
})
