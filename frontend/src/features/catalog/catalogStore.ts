import { useEffect, useSyncExternalStore } from 'react'
import type { CatalogResponse, ComponentOut } from '../../api/dto'
import { getCatalog } from '../../api/endpoints'
import { toApiFailure, type ApiFailure } from '../../api/errors'

export type CatalogSnapshot =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'ready'; data: CatalogResponse; byId: ReadonlyMap<string, ComponentOut> }
  | { status: 'error'; failure: ApiFailure }

let snapshot: CatalogSnapshot = { status: 'idle' }
const listeners = new Set<() => void>()

function publish(next: CatalogSnapshot): void {
  snapshot = next
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

function getSnapshot(): CatalogSnapshot {
  return snapshot
}

/**
 * Carrega o catálogo uma vez por sessão. Chamadas concorrentes reutilizam a mesma requisição, e o
 * backend só relê o arquivo no startup, então não há revalidação automática. Falhas não são
 * guardadas: `retryCatalog` tenta de novo.
 */
export function loadCatalog(): void {
  if (snapshot.status === 'loading' || snapshot.status === 'ready') return
  publish({ status: 'loading' })
  getCatalog()
    .then((data) => {
      publish({ status: 'ready', data, byId: new Map(data.components.map((component) => [component.id, component])) })
    })
    .catch((error: unknown) => {
      publish({ status: 'error', failure: toApiFailure(error) })
    })
}

export function retryCatalog(): void {
  if (snapshot.status === 'loading') return
  snapshot = { status: 'idle' }
  loadCatalog()
}

/** Só no build: as páginas saem com o catálogo capturado, sem chamar a API. */
export function seedCatalog(data: CatalogResponse): void {
  snapshot = { status: 'ready', data, byId: new Map(data.components.map((component) => [component.id, component])) }
}

/** Só para testes: volta ao estado inicial entre cenários. */
export function resetCatalogStore(): void {
  snapshot = { status: 'idle' }
  listeners.clear()
}

export function useCatalog(): CatalogSnapshot {
  const current = useSyncExternalStore(subscribe, getSnapshot, getSnapshot)
  useEffect(() => {
    loadCatalog()
  }, [])
  return current
}

/** Mapa de componentes por id; vazio enquanto o catálogo não estiver pronto. */
const EMPTY_MAP: ReadonlyMap<string, ComponentOut> = new Map()

export function useCatalogIndex(): ReadonlyMap<string, ComponentOut> {
  const current = useCatalog()
  return current.status === 'ready' ? current.byId : EMPTY_MAP
}
