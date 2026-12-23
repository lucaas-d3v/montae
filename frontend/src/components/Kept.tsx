import type { ReactNode } from 'react'
import { useLocation } from 'react-router-dom'
import { keptHtml } from '../lib/entry'

/** No build, marca o trecho que depende do catálogo. No navegador, só mostra os filhos. */
export function Keep({ name, children }: { name: string; children: ReactNode }) {
  return import.meta.env.SSR ? <div data-kept={name}>{children}</div> : children
}

/**
 * Enquanto a API não responde, segura o trecho que o build pôs no HTML, em vez de apagá-lo para mostrar um esqueleto.
 * O texto é nosso, gerado no build, e cada preço dele leva a data em que foi visto.
 */
export function Kept({ name, fallback = null }: { name: string; fallback?: ReactNode }) {
  const { pathname } = useLocation()
  const html = keptHtml(name, pathname)
  return html === null ? fallback : <div dangerouslySetInnerHTML={{ __html: html }} />
}

/** Botões e filtros só funcionam com o React. No HTML do build eles guardam o lugar, sem receber foco nem clique. */
export function Controls({ children }: { children: ReactNode }) {
  return import.meta.env.SSR ? <div inert>{children}</div> : children
}
