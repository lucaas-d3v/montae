import { useEffect, useRef } from 'react'
import { Outlet, ScrollRestoration, useLocation } from 'react-router-dom'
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

export function RootLayout() {
  useRouteFocus()
  return (
    <>
      <a href="#conteudo" className="skip-link">
        Pular para o conteúdo
      </a>
      <SiteHeader />
      <Outlet />
      <SiteFooter />
      <ScrollRestoration getKey={(location) => location.pathname} />
    </>
  )
}
