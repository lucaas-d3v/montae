import { afterEach, describe, expect, it, vi } from 'vitest'
import errorNotFound from '../test/fixtures/error-not-found.json'
import errorValidation from '../test/fixtures/error-validation.json'
import { jsonResponse } from '../test/helpers'
import { buildUrl, request, retryPolicy } from './client'
import { getCatalog, postRecommend, recommendKey } from './endpoints'
import { ApiError, type ApiFailure } from './errors'
import { parseHealth } from './guards'

afterEach(() => {
  vi.unstubAllGlobals()
})

async function failureOf(promise: Promise<unknown>): Promise<ApiFailure> {
  try {
    await promise
  } catch (error) {
    if (error instanceof ApiError) return error.failure
    throw error
  }
  throw new Error('esperava falha')
}

function neverResolvingFetch() {
  return vi.fn(
    (_input: RequestInfo | URL, init?: RequestInit) =>
      new Promise<Response>((_resolve, reject) => {
        init?.signal?.addEventListener('abort', () => reject(new DOMException('abortado', 'AbortError')))
      }),
  )
}

describe('buildUrl', () => {
  it('monta caminho e query, omitindo indefinidos', () => {
    expect(buildUrl('/health')).toBe('/health')
    expect(buildUrl('/x', { a: 1, b: undefined, c: 'd e' })).toBe('/x?a=1&c=d+e')
  })
})

describe('novas tentativas', () => {
  const failing = (times: number, failure: () => Response | never) => {
    let calls = 0
    return vi.fn(async () => (++calls <= times ? failure() : jsonResponse({ status: 'ok' })))
  }
  const dropped = (): never => { throw new TypeError('failed to fetch') }

  it('conexão que cai ou servidor trocando de versão não chegam à tela', async () => {
    retryPolicy.delaysMs = [0, 0]
    for (const failure of [dropped, () => new Response('Bad Gateway', { status: 502 })]) {
      const fetch = failing(2, failure)
      vi.stubGlobal('fetch', fetch)
      await expect(request('/health', parseHealth)).resolves.toEqual({ status: 'ok' })
      expect(fetch).toHaveBeenCalledTimes(3)
    }
  })

  it('desiste depois da última e mostra o erro', async () => {
    retryPolicy.delaysMs = [0, 0]
    const fetch = failing(9, dropped)
    vi.stubGlobal('fetch', fetch)
    expect(await failureOf(request('/health', parseHealth))).toEqual({ kind: 'network' })
    expect(fetch).toHaveBeenCalledTimes(3)
  })

  it('erro que a própria API explicou não se repete', async () => {
    retryPolicy.delaysMs = [0, 0]
    const fetch = vi.fn(async () => jsonResponse(errorValidation, 422))
    vi.stubGlobal('fetch', fetch)
    expect(await failureOf(request('/x', parseHealth))).toMatchObject({ kind: 'http', status: 422 })
    expect(fetch).toHaveBeenCalledTimes(1)
  })

  it('quem saiu da página não espera a próxima tentativa', async () => {
    retryPolicy.delaysMs = [60_000]
    const fetch = failing(9, dropped)
    vi.stubGlobal('fetch', fetch)
    const controller = new AbortController()
    const pending = failureOf(request('/health', parseHealth, { signal: controller.signal }))
    await vi.waitFor(() => expect(fetch).toHaveBeenCalledTimes(1))
    controller.abort()
    expect(await pending).toEqual({ kind: 'aborted' })
    expect(fetch).toHaveBeenCalledTimes(1)
  })
})

describe('request', () => {
  it('valida a resposta com o parser', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse({ status: 'ok' })))
    await expect(request('/health', parseHealth)).resolves.toEqual({ status: 'ok' })
  })

  it('classifica erro de rede', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => { throw new TypeError('failed to fetch') }))
    expect(await failureOf(request('/health', parseHealth))).toEqual({ kind: 'network' })
  })

  it('classifica timeout', async () => {
    vi.stubGlobal('fetch', neverResolvingFetch())
    expect(await failureOf(request('/health', parseHealth, { timeoutMs: 5 }))).toEqual({ kind: 'timeout', timeoutMs: 5 })
  })

  it('distingue cancelamento de timeout', async () => {
    vi.stubGlobal('fetch', neverResolvingFetch())
    const controller = new AbortController()
    const pending = failureOf(request('/health', parseHealth, { signal: controller.signal }))
    controller.abort()
    expect(await pending).toEqual({ kind: 'aborted' })
  })

  it('lê o formato de erro do contrato', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse(errorNotFound, 404)))
    expect(await failureOf(request('/nada', parseHealth))).toMatchObject({ kind: 'http', status: 404, errorCode: 'NOT_FOUND', message: 'Rota não encontrada.' })
  })

  it('interpreta os erros de validação', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse(errorValidation, 422)))
    const failure = await failureOf(request('/x', parseHealth))
    expect(failure.kind === 'http' && failure.issues?.[0]?.loc).toEqual(['body', 'budget_cents'])
  })

  it('aguenta erro sem JSON (500 em texto puro do backend)', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response('Internal Server Error', { status: 500 })))
    expect(await failureOf(request('/x', parseHealth))).toMatchObject({ kind: 'http', status: 500, errorCode: null, message: null })
  })

  it('classifica JSON inválido e forma inesperada', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => new Response('<html>', { status: 200 })))
    expect(await failureOf(request('/x', parseHealth))).toMatchObject({ kind: 'invalid_response', status: 200 })
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse({ outro: 1 })))
    const failure = await failureOf(request('/x', parseHealth))
    expect(failure.kind === 'invalid_response' && failure.detail).toContain('health.status')
  })
})

describe('endpoints', () => {
  it('recommend envia só o que tem efeito', async () => {
    const fetchMock = vi.fn(async (_input: RequestInfo | URL, _init?: RequestInit) => jsonResponse({}, 500))
    vi.stubGlobal('fetch', fetchMock)
    await failureOf(postRecommend({ budgetCents: 300_000, configPage: 2, configPageSize: 10, reviewPage: 3, reviewPageSize: 10 }))
    const [url, init] = fetchMock.mock.calls[0] ?? []
    expect(String(url)).toBe('/api/v1/mount/recommend?config_page=2&config_page_size=10&review_page=3&review_page_size=10')
    expect(init?.method).toBe('POST')
    expect(JSON.parse(String(init?.body))).toEqual({ budget_cents: 300_000 })
    expect(new Headers(init?.headers).get('Content-Type')).toBe('application/json')
  })

  it('recommend só envia peças obrigatórias quando há alguma', async () => {
    const fetchMock = vi.fn(async (_input: RequestInfo | URL, _init?: RequestInit) => jsonResponse({}, 500))
    vi.stubGlobal('fetch', fetchMock)
    await failureOf(postRecommend({ budgetCents: 1, mustUseExisting: ['cpu-a'] }))
    expect(JSON.parse(String(fetchMock.mock.calls[0]?.[1]?.body))).toEqual({ budget_cents: 1, must_use_existing: ['cpu-a'] })
  })

  it('catálogo usa o caminho real', async () => {
    const fetchMock = vi.fn(async (_input: RequestInfo | URL) => jsonResponse({}, 500))
    vi.stubGlobal('fetch', fetchMock)
    await failureOf(getCatalog())
    expect(String(fetchMock.mock.calls[0]?.[0])).toBe('/api/v1/catalog/components')
  })

  it('a chave da consulta considera valores padrão', () => {
    expect(recommendKey({ budgetCents: 1 })).toBe(recommendKey({ budgetCents: 1, configPage: 1, configPageSize: 20, reviewPage: 1, reviewPageSize: 20 }))
    expect(recommendKey({ budgetCents: 1 })).not.toBe(recommendKey({ budgetCents: 2 }))
    expect(recommendKey({ budgetCents: 1, configPage: 1 })).not.toBe(recommendKey({ budgetCents: 1, configPage: 2 }))
  })
})
