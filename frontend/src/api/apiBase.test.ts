import { afterEach, describe, expect, it, vi } from 'vitest'

async function loadClient(base: string | undefined) {
  vi.resetModules()
  vi.stubEnv('VITE_API_BASE', base as string)
  return import('./client')
}

afterEach(() => {
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
})

describe('URL base da API', () => {
  it('sem variável, usa a mesma origem, atendida pelo proxy em desenvolvimento', async () => {
    const { buildUrl } = await loadClient('')
    expect(buildUrl('/health')).toBe('/health')
    expect(buildUrl('/api/v1/catalog/components')).toBe('/api/v1/catalog/components')
  })

  it('com variável, todas as chamadas usam a base informada', async () => {
    const { buildUrl } = await loadClient('https://api.exemplo.test')
    expect(buildUrl('/health')).toBe('https://api.exemplo.test/health')
    expect(buildUrl('/api/v1/mount/recommend', { config_page: 2 })).toBe('https://api.exemplo.test/api/v1/mount/recommend?config_page=2')
  })

  it('tolera barra no final', async () => {
    const { buildUrl } = await loadClient('https://api.exemplo.test//')
    expect(buildUrl('/health')).toBe('https://api.exemplo.test/health')
  })

  it('os três endpoints passam pela base', async () => {
    vi.resetModules()
    vi.stubEnv('VITE_API_BASE', 'https://api.exemplo.test')
    const urls: string[] = []
    vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL) => {
      urls.push(String(input))
      return new Response('{}', { status: 500 })
    }))
    const { getCatalog, getHealth, postRecommend } = await import('./endpoints')
    await Promise.allSettled([getHealth(), getCatalog(), postRecommend({ budgetCents: 1 })])
    expect(urls.sort()).toEqual(['https://api.exemplo.test/api/v1/catalog/components', 'https://api.exemplo.test/api/v1/mount/recommend', 'https://api.exemplo.test/health'])
  })
})
