import { StrictMode } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { StaticRouterProvider, createStaticHandler, createStaticRouter } from 'react-router-dom'
import type { CatalogResponse } from './api/dto'
import { Providers } from './app/providers'
import { routes } from './app/router'
import { seedCatalog } from './features/catalog/catalogStore'

/** Usado só no build (`guides/prerender.ts`): o HTML de uma página do app, com o catálogo capturado. */
export async function prerender(path: string, catalog: CatalogResponse): Promise<string> {
  seedCatalog(catalog)
  const handler = createStaticHandler(routes)
  const context = await handler.query(new Request(`http://montae.invalid${path}`))
  if (context instanceof Response) throw new Error(`${path} redireciona: não tem HTML próprio`)
  if (context.errors) throw new Error(`${path} falhou no build`, { cause: Object.values(context.errors)[0] })
  return renderToStaticMarkup(
    <StrictMode>
      <Providers>
        <StaticRouterProvider router={createStaticRouter(handler.dataRoutes, context)} context={context} hydrate={false} />
      </Providers>
    </StrictMode>,
  )
}
