import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { guideHeaders, guideRules, resolveFile } from '../e2e/static-host.ts'
import { appPages, searchPages, type GuidesData } from '../guides/render.ts'

const data = JSON.parse(readFileSync(join(import.meta.dirname, '../guides/guides.json'), 'utf8')) as GuidesData
const guides = searchPages(data).map((page) => `/${page.slug}`)
const parts = appPages(data).map((page) => page.path).filter((path) => path.startsWith('/catalogo/'))
const files = new Set(['/index.html', '/robots.txt', ...[...guides, ...parts].map((path) => `${path}.html`)])
const exists = (file: string) => files.has(file)

describe('regras de docs/DEPLOY_ESTATICO.md', () => {
  const main = guideRules('main')
  const all = [...guideRules('fallback'), ...main]

  it('com a regra principal, arquivo que existe vence e o resto cai no app', () => {
    for (const path of [...guides, ...parts]) expect(resolveFile(path, exists, main, true)).toBe(`${path}.html`)
    expect(resolveFile('/robots.txt', exists, main, true)).toBe('/robots.txt')
    expect(resolveFile('/', exists, main, true)).toBe('/index.html')
    expect(resolveFile('/montar', exists, main, true)).toBe('/index.html')
  })

  it('se o Render não abrir páginas sem .html, as regras extras cobrem todos os guias e peças', () => {
    for (const path of [...guides, ...parts]) {
      expect(resolveFile(path, exists, main, false)).toBe('/index.html')
      expect(resolveFile(path, exists, all, false)).toBe(`${path}.html`)
    }
    expect(resolveFile('/montar', exists, all, false)).toBe('/index.html')
  })

  it('a CSP é a do Nginx mais a API em connect-src', () => {
    const nginx = /Content-Security-Policy "([^"]+)"/.exec(readFileSync(join(import.meta.dirname, '../nginx.conf'), 'utf8'))?.[1]
    const csp = guideHeaders().find((header) => header.name === 'Content-Security-Policy')?.value
    expect(csp?.replace(' connect-src https://montae.onrender.com;', '')).toBe(nginx)
    expect(csp).not.toBe(nginx)
  })
})
