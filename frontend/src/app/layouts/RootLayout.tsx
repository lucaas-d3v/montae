import { useEffect, useRef } from 'react'
import { Outlet, ScrollRestoration, useLocation } from 'react-router-dom'
import { countStoreClicks, countView } from '../../lib/analytics'
import { SiteFooter } from './SiteFooter'
import { SiteHeader } from './SiteHeader'

/** Na troca de página (não de filtro), o foco vai ao conteúdo principal, como numa navegação real. */
function useRouteFocus(): void {
  const { pathname } = useLocation()
  const first = useRef(true)
  useEffect(() => {
    if (first.current) {
      first.current = false
      return
    }
    document.getElementById('conteudo')?.focus({ preventScroll: true })
  }, [pathname])
}

/** Uma visita por página, sem os filtros da busca. */
function useVisitCount(): void {
  const { pathname } = useLocation()
  useEffect(() => countView(pathname, window.location.search), [pathname])
  useEffect(() => {
    document.addEventListener('click', countStoreClicks)
    return () => document.removeEventListener('click', countStoreClicks)
  }, [])
}

export function RootLayout() {
  useRouteFocus()
  useVisitCount()
  return (
    <>
      <a href="#conteudo" className="skip-link">
        Pular para o conteúdo
      </a>
      <SiteHeader />
      {import.meta.env.SSR ? (
        <noscript>
          <p className="container page-header">
            Para montar um PC e filtrar peças, ligue o JavaScript do navegador. Sem ele, dá para ler os <a href="/guias">guias</a> e ver as <a href="/catalogo">peças com preço e data</a>.
          </p>
        </noscript>
      ) : null}
      <Outlet />
      <SiteFooter />
      <ScrollRestoration getKey={(location) => location.pathname} />
    </>
  )
}
