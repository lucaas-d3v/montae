import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { guideFallbackRules, guideHeaders, resolveFile } from '../e2e/static-host.ts'
import { UNLISTED_PAGES, appPages, searchPages, type GuidesData } from '../guides/render.ts'

const data = JSON.parse(readFileSync(join(import.meta.dirname, '../guides/guides.json'), 'utf8')) as GuidesData
const guides = searchPages(data).map((page) => `/${page.slug}`)
const pages = [...guides, ...[...appPages(data), ...UNLISTED_PAGES].map((page) => page.path)]
const files = new Set(['/index.html', '/404.html', '/robots.txt', ...pages.map((path) => `${path}.html`)])
const exists = (file: string) => files.has(file)

describe('regras de docs/DEPLOY_ESTATICO.md', () => {
  const missing = ['/nao-existe', '/nao-existe/', '/catalogo/nao-existe', '/montar/nao-existe']

  it('sem regra nenhuma, cada página abre o próprio arquivo e o resto é 404', () => {
    for (const path of pages) {
      expect(resolveFile(path, exists, [], true)).toBe(`${path}.html`)
      expect(resolveFile(`${path}/`, exists, [], true)).toBe(`${path}.html`)
    }
    expect(resolveFile('/robots.txt', exists, [], true)).toBe('/robots.txt')
    expect(resolveFile('/', exists, [], true)).toBe('/index.html')
    for (const path of missing) expect(resolveFile(path, exists, [], true)).toBeNull()
  })

  it('se o Render não abrir páginas sem .html, a regra extra cobre todas, e o resto continua 404', () => {
    const rules = guideFallbackRules()
    for (const path of pages) {
      expect(resolveFile(path, exists, [], false)).toBeNull()
      expect(resolveFile(path, exists, rules, false)).toBe(`${path}.html`)
    }
    expect(resolveFile('/', exists, rules, false)).toBe('/index.html')
    for (const path of missing) expect(resolveFile(path, exists, rules, false)).toBeNull()
  })

  it('a CSP é a do Nginx mais a API em connect-src', () => {
    const nginx = /Content-Security-Policy "([^"]+)"/.exec(readFileSync(join(import.meta.dirname, '../nginx.conf'), 'utf8'))?.[1]
    const csp = guideHeaders().find((header) => header.name === 'Content-Security-Policy')?.value
    expect(csp?.replace(' connect-src https://montae.onrender.com;', '')).toBe(nginx)
    expect(csp).not.toBe(nginx)
  })
})
