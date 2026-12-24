import { ApiError, parseValidationIssues, type ApiFailure } from './errors'
import { GuardError, parseApiErrorBody } from './guards'
import { normalizeApiBase, offerUrl } from './offerUrl'

/** Único ponto que lê a URL da API. Vazia: mesma origem (proxy do Vite em dev). Produção: definida no build. */
export const API_BASE = normalizeApiBase(import.meta.env.VITE_API_BASE)

/** Rota do backend que registra o clique anônimo e redireciona (302) para a loja. */
export function offerHref(priceId: string): string {
  return offerUrl(API_BASE, priceId)
}

export interface RequestOptions {
  method?: 'GET' | 'POST'
  body?: unknown
  query?: Record<string, string | number | undefined>
  signal?: AbortSignal
  timeoutMs?: number
}

const DEFAULT_TIMEOUT_MS = 20_000

export function buildUrl(path: string, query?: RequestOptions['query']): string {
  const params = new URLSearchParams()
  for (const [key, value] of Object.entries(query ?? {})) {
    if (value !== undefined) params.set(key, String(value))
  }
  const qs = params.toString()
  return `${API_BASE}${path}${qs ? `?${qs}` : ''}`
}

/** Combina o sinal do chamador com o timeout; o motivo fica registrado para a classificação. */
function composeSignal(signal: AbortSignal | undefined, timeoutMs: number) {
  const controller = new AbortController()
  let timedOut = false
  const onAbort = () => controller.abort()
  if (signal) {
    if (signal.aborted) controller.abort()
    else signal.addEventListener('abort', onAbort, { once: true })
  }
  const timer = setTimeout(() => {
    timedOut = true
    controller.abort()
  }, timeoutMs)
  return {
    signal: controller.signal,
    wasTimeout: () => timedOut,
    cleanup: () => {
      clearTimeout(timer)
      signal?.removeEventListener('abort', onAbort)
    },
  }
}

/** Esperas entre as tentativas. Toda chamada da API só lê ou calcula: repetir não muda nada no servidor. */
export const retryPolicy = { delaysMs: [1_000, 3_000] as readonly number[] }

/** Conexão que caiu ou servidor trocando de versão: passa em segundos. Resposta da própria API não se repete. */
function isTransient(failure: ApiFailure): boolean {
  if (failure.kind === 'network') return navigator.onLine !== false
  return failure.kind === 'http' && failure.errorCode === null && [502, 503, 504].includes(failure.status)
}

/** Espera sem prender quem já desistiu da consulta. */
function pause(ms: number, signal: AbortSignal | undefined): Promise<void> {
  if (signal?.aborted) return Promise.resolve()
  return new Promise((resolve) => {
    const finish = () => {
      clearTimeout(timer)
      signal?.removeEventListener('abort', finish)
      resolve()
    }
    const timer = setTimeout(finish, ms)
    signal?.addEventListener('abort', finish, { once: true })
  })
}

/**
 * Executa uma requisição, valida a resposta com `parse` e normaliza toda falha em `ApiError`.
 * Nunca lança outra coisa. Falha passageira é tentada de novo antes de chegar à tela.
 */
export async function request<T>(path: string, parse: (value: unknown) => T, options: RequestOptions = {}): Promise<T> {
  for (const delay of retryPolicy.delaysMs) {
    try {
      return await requestOnce(path, parse, options)
    } catch (error) {
      if (!(error instanceof ApiError) || !isTransient(error.failure)) throw error
      await pause(delay, options.signal)
      if (options.signal?.aborted) throw new ApiError({ kind: 'aborted' })
    }
  }
  return requestOnce(path, parse, options)
}

async function requestOnce<T>(path: string, parse: (value: unknown) => T, options: RequestOptions): Promise<T> {
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS
  const composed = composeSignal(options.signal, timeoutMs)
  const url = buildUrl(path, options.query)
  const init: RequestInit = { method: options.method ?? 'GET', signal: composed.signal, headers: { Accept: 'application/json' } }
  if (options.body !== undefined) {
    init.headers = { ...init.headers, 'Content-Type': 'application/json' }
    init.body = JSON.stringify(options.body)
  }

  let response: Response
  try {
    response = await fetch(url, init)
  } catch (error) {
    composed.cleanup()
    if (composed.wasTimeout()) throw new ApiError({ kind: 'timeout', timeoutMs })
    if (options.signal?.aborted || (error instanceof DOMException && error.name === 'AbortError')) {
      throw new ApiError({ kind: 'aborted' })
    }
    throw new ApiError({ kind: 'network' })
  }

  let text: string
  try {
    text = await response.text()
  } catch {
    composed.cleanup()
    if (composed.wasTimeout()) throw new ApiError({ kind: 'timeout', timeoutMs })
    throw new ApiError({ kind: 'network' })
  }
  composed.cleanup()

  let json: unknown = undefined
  let jsonValid = false
  if (text.length > 0) {
    try {
      json = JSON.parse(text)
      jsonValid = true
    } catch {
      jsonValid = false
    }
  }

  if (!response.ok) {
    const body = jsonValid ? parseApiErrorBody(json) : null
    const failure: ApiFailure = {
      kind: 'http',
      status: response.status,
      errorCode: body?.error_code ?? null,
      message: body?.message ?? null,
      details: body?.details ?? null,
      issues: body?.error_code === 'VALIDATION_ERROR' ? parseValidationIssues(body.details) : null,
    }
    throw new ApiError(failure)
  }

  if (!jsonValid) {
    throw new ApiError({ kind: 'invalid_response', status: response.status, detail: 'corpo não é JSON' })
  }
  try {
    return parse(json)
  } catch (error) {
    const detail = error instanceof GuardError ? error.message : 'forma inesperada'
    throw new ApiError({ kind: 'invalid_response', status: response.status, detail })
  }
}
