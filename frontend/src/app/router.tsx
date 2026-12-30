import { Navigate, createBrowserRouter, type RouteObject } from 'react-router-dom'
import { ContentLayout } from './layouts/ContentLayout'
import { RootLayout } from './layouts/RootLayout'
import { AppLoading, RedirectKeepingSearch } from './routeElements'
import { RouteError } from './RouteError'

export const routes: RouteObject[] = [
  {
    Component: RootLayout,
    ErrorBoundary: RouteError,
    HydrateFallback: AppLoading,
    children: [
      {
        Component: ContentLayout,
        children: [
          { index: true, lazy: () => import('../pages/Home') },
          { path: 'como-funciona', lazy: () => import('../pages/Method') },
          { path: 'contato', lazy: () => import('../pages/Contact') },
          { path: 'termos', lazy: () => import('../pages/Terms') },
          { path: 'privacidade', lazy: () => import('../pages/Privacy') },
          { path: 'afiliados', lazy: () => import('../pages/Affiliates') },
          { path: 'montar/lista', lazy: () => import('../pages/PartsList') },
          { path: '*', lazy: () => import('../pages/NotFound') },
        ],
      },
      {
        lazy: () => import('./layouts/BuildLayout'),
        children: [
          { path: 'montar/orcamento', lazy: () => import('../pages/Budget') },
          { path: 'montar/pecas', lazy: () => import('../pages/Parts') },
          { path: 'catalogo', lazy: () => import('../pages/Catalog') },
          { path: 'catalogo/:id', lazy: () => import('../pages/ComponentDetail') },
        ],
      },
      { path: 'montar', element: <Navigate to="/montar/orcamento" replace /> },
      { path: 'montar-orcamento', element: <RedirectKeepingSearch to="/montar/orcamento" /> },
      { path: 'montar-manual', element: <RedirectKeepingSearch to="/montar/pecas" /> },
    ],
  },
]

export function createAppRouter() {
  return createBrowserRouter(routes)
}
