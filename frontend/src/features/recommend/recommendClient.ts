import type { MountRecommendResponse } from '../../api/dto'
import { postRecommend, recommendKey, type RecommendParams } from '../../api/endpoints'

const CACHE_LIMIT = 24
const CACHE_TTL_MS = 5 * 60 * 1000

interface CacheEntry {
  data: MountRecommendResponse
  storedAt: number
}

interface InFlight {
  promise: Promise<MountRecommendResponse>
  controller: AbortController
  holders: number
}

const cache = new Map<string, CacheEntry>()
const inFlight = new Map<string, InFlight>()

/** Leitura sem efeitos, para a renderização mostrar de imediato o que já está guardado. */
export function peekCached(key: string): MountRecommendResponse | null {
  return cache.get(key)?.data ?? null
}

function readCached(key: string, now = Date.now()): MountRecommendResponse | null {
  const entry = cache.get(key)
  if (!entry) return null
  if (now - entry.storedAt > CACHE_TTL_MS) {
    cache.delete(key)
    return null
  }
  // Reinsere para manter a ordem de uso (LRU).
  cache.delete(key)
  cache.set(key, entry)
  return entry.data
}

function store(key: string, data: MountRecommendResponse): void {
  cache.set(key, { data, storedAt: Date.now() })
  while (cache.size > CACHE_LIMIT) {
    const oldest = cache.keys().next().value
    if (oldest === undefined) break
    cache.delete(oldest)
  }
}

/**
 * Pedidos idênticos em andamento compartilham a mesma requisição. O último a desistir cancela de
 * verdade; o cancelamento espera um microtask para que o ciclo duplo do StrictMode não refaça a chamada.
 */
export function acquireRecommend(params: RecommendParams): { key: string; promise: Promise<MountRecommendResponse>; release: () => void } {
  const key = recommendKey(params)
  const cached = readCached(key)
  if (cached) return { key, promise: Promise.resolve(cached), release: () => undefined }
  let flight = inFlight.get(key)
  if (!flight) {
    const controller = new AbortController()
    const promise = postRecommend(params, controller.signal)
      .then((data) => {
        store(key, data)
        return data
      })
      .finally(() => {
        inFlight.delete(key)
      })
    flight = { promise, controller, holders: 0 }
    inFlight.set(key, flight)
  }
  flight.holders += 1
  const current = flight
  let released = false
  return {
    key,
    promise: current.promise,
    release: () => {
      if (released) return
      released = true
      current.holders -= 1
      queueMicrotask(() => {
        if (current.holders === 0) {
          current.controller.abort()
          if (inFlight.get(key) === current) inFlight.delete(key)
        }
      })
    },
  }
}

/** Só para testes. */
export function resetRecommendClient(): void {
  cache.clear()
  inFlight.clear()
}
