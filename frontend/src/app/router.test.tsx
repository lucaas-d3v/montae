import { matchRoutes, type RouteObject } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import guidesData from '../../guides/guides.json'
import { UNLISTED_PAGES, appPages, searchPages, type GuidesData } from '../../guides/render.ts'
import { routes } from './router'

const data = guidesData as unknown as GuidesData
/** Endereços do app que o build transforma em arquivo: são os únicos que o servidor responde com 200. */
const served = ['/', ...[...appPages(data), ...UNLISTED_PAGES].map((page) => page.path)]

function patterns(list: RouteObject[]): string[] {
  return list.flatMap((route) => (route.children ? patterns(route.children) : [route.index ? '/' : `/${route.path}`]))
}

/** Padrão da rota do React que atende o endereço, como `/catalogo/:id`. */
function patternOf(path: string): string {
  const route = matchRoutes(routes, path)?.at(-1)?.route
  return route?.index ? '/' : `/${route?.path}`
}

// O servidor não tem lista de rotas: só abre o que o build gerou. Rota nova no React sem página em guides/render.ts
// abriria pelos links do site e daria 404 para quem recarrega ou recebe o link.
describe('rotas do React e páginas do servidor', () => {
  it('toda rota do React tem ao menos uma página no servidor', () => {
    const reachable = new Set(served.map(patternOf))
    expect(patterns(routes).filter((pattern) => pattern !== '/*' && !reachable.has(pattern))).toEqual([])
  })

  it('nenhuma página do servidor cai na tela "não existe" do React', () => {
    expect(served.filter((path) => patternOf(path) === '/*')).toEqual([])
  })

  it('os guias são páginas estáticas, sem rota do React com o mesmo endereço', () => {
    for (const { slug } of searchPages(data)) expect(patternOf(`/${slug}`)).toBe('/*')
  })
})
