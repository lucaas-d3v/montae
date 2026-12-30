import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { defineConfig, devices } from '@playwright/test'
import { API_GATEWAY, SITE_ORIGIN, SLEEPY_SITE_ORIGIN } from './e2e/static-host.ts'

/**
 * E2E contra o backend Rust real. Duas instâncias: uma com o catálogo congelado de `test-data/` e outra apontando
 * para um arquivo inexistente, para exercitar o estado "catálogo indisponível" sem mock.
 * Rode com `npm run test:e2e`, que gera o build de produção antes.
 */
const backendCommand = 'cargo run --release --features e2e-clock --manifest-path ../backend/Cargo.toml --bin montador-backend'

/**
 * Instante de referência: a última coleta do catálogo congelado (`updated_at`). O backend de teste (feature
 * `e2e-clock`) e o navegador (`e2e/fixtures.ts`) usam esse instante, então o resultado não depende da data em
 * que o teste roda. A validade dos preços em si é coberta pelos testes do backend.
 */
const referenceCatalog = JSON.parse(readFileSync(new URL('./test-data/catalog.json', import.meta.url), 'utf-8')) as { updated_at: string }
export const REFERENCE_TIME = referenceCatalog.updated_at
process.env.E2E_REFERENCE_TIME = REFERENCE_TIME
// O build do site estático, abaixo, usa os mesmos dados.
process.env.MONTAE_DADOS = 'congelados'
/** Build do site estático de `docs/DEPLOY_ESTATICO.md`, à parte de `dist/`. */
const STATIC_DIST = 'node_modules/.cache/montae-estatico'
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
      env: { MONTADOR_PORT: '18080', MONTADOR_CATALOG_PATH: fileURLToPath(new URL('./test-data/catalog.json', import.meta.url)), MONTADOR_CORS_ORIGINS: `${SITE_ORIGIN},${SLEEPY_SITE_ORIGIN}`, RUST_LOG: 'warn', MONTADOR_REFERENCE_TIME: REFERENCE_TIME },
      reuseExistingServer: true,
      timeout: 300_000,
      gracefulShutdown: { signal: 'SIGTERM', timeout: 2_000 },
    },
    {
      name: 'backend-sem-catalogo',
      command: backendCommand,
      // Sem catálogo, /health responde 503 de propósito; o catálogo continua respondendo 200 com o estado.
      url: 'http://127.0.0.1:18081/api/v1/catalog/components',
      env: { MONTADOR_PORT: '18081', MONTADOR_CATALOG_PATH: '/nonexistent/montae-e2e/catalog.json', RUST_LOG: 'warn', MONTADOR_REFERENCE_TIME: REFERENCE_TIME },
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
    {
      name: 'site-estatico',
      command: `npx vite build --logLevel warn --outDir ${STATIC_DIST} && node e2e/static-server.ts ${STATIC_DIST}`,
      url: SITE_ORIGIN,
      env: { VITE_API_BASE: API_GATEWAY, VITE_SITE_URL: SITE_ORIGIN, VITE_GOATCOUNTER: 'montae-e2e' },
      // Sempre o build desta árvore: reaproveitar um servidor antigo testaria outro site.
      reuseExistingServer: false,
    },
  ],
})
