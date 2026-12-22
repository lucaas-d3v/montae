import { render } from '@testing-library/react'
import type { ReactElement } from 'react'
import { RouterProvider, createMemoryRouter, useLocation, type RouteObject } from 'react-router-dom'
import { vi } from 'vitest'
import { BuildProvider } from '../features/build/BuildProvider'
import { createBuildStore, type BuildStore } from '../features/build/buildStore'
import type { BuildSnapshot } from '../features/build/buildReducer'
import { INITIAL_SNAPSHOT } from '../features/build/buildReducer'
import { resetCatalogStore } from '../features/catalog/catalogStore'
import { resetRecommendClient } from '../features/recommend/recommendClient'
import catalogFixture from './fixtures/catalog.json'
import { makeCheck } from './factories'

export function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })
}

type Handler = (url: string, init: RequestInit | undefined) => Response | Promise<Response>

export interface ApiHandlers {
  catalog?: Handler
  recommend?: Handler
  health?: Handler
  check?: Handler
  options?: Handler
}

/** Substitui `fetch` só neste teste; a aplicação em si não tem mock nenhum. */
export function stubApi(handlers: ApiHandlers = {}) {
  const fetchMock = vi.fn(async (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const url = String(input)
    if (url.includes('/api/v1/catalog/components')) return (handlers.catalog ?? (() => jsonResponse(catalogFixture)))(url, init)
    if (url.includes('/api/v1/mount/recommend')) {
      if (!handlers.recommend) throw new Error(`recommend não esperado: ${url}`)
      return handlers.recommend(url, init)
    }
    if (url.includes('/api/v1/mount/check')) return (handlers.check ?? (() => jsonResponse(makeCheck())))(url, init)
    if (url.includes('/api/v1/mount/options')) return (handlers.options ?? (() => jsonResponse({ component_type: 'cpu', options: [] })))(url, init)
    if (url.includes('/health')) return (handlers.health ?? (() => jsonResponse({ status: 'ok' })))(url, init)
    throw new Error(`fetch não esperado: ${url}`)
  })
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

export function resetStores(): void {
  resetCatalogStore()
  resetRecommendClient()
}

function LocationProbe() {
  const location = useLocation()
  return <span data-testid="location">{`${location.pathname}${location.search}`}</span>
}

interface RenderRouteOptions {
  path?: string
  route?: string
  build?: Partial<BuildSnapshot>
  extraRoutes?: RouteObject[]
}

/** Renderiza um elemento em rota real, com a bancada isolada e a URL observável. */
export function renderRoute(element: ReactElement, options: RenderRouteOptions = {}): { store: BuildStore; router: ReturnType<typeof createMemoryRouter> } & ReturnType<typeof render> {
  const store = createBuildStore({ ...INITIAL_SNAPSHOT, ...options.build })
  const router = createMemoryRouter(
    [
      {
        path: options.path ?? '/',
        element: (
          <>
            {element}
            <LocationProbe />
          </>
        ),
      },
      ...(options.extraRoutes ?? []),
    ],
    { initialEntries: [options.route ?? options.path ?? '/'] },
  )
  const view = render(
    <BuildProvider store={store}>
      <RouterProvider router={router} />
    </BuildProvider>,
  )
  return { store, router, ...view }
}
