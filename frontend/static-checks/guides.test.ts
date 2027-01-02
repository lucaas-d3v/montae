import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import type { CatalogResponse } from '../src/api/dto.ts'
import { DEFAULT_SITE_URL, GUIDE_GROUPS, UNLISTED_PAGES, appPages, componentsOf, guidePages, purchasesOf, renderAppPage, renderGuide, renderGuideIndex, renderNotFound, renderRobots, renderSitemap, resolveSiteUrl, searchPages, type GuidesData } from '../guides/render.ts'

const root = join(import.meta.dirname, '..')
const read = <T>(path: string): T => JSON.parse(readFileSync(join(root, path), 'utf8')) as T
const data = read<GuidesData>('guides/guides.json')
const catalog = read<{ prices: { id: string; component_id: string; price_cents: number; pix_price_cents?: number | null; store: string; observed_at: string }[] }>('../data/catalog.json')
const snapshot = read<CatalogResponse>('guides/catalog.json')
const siteUrl = 'https://exemplo.test'
const guides = guidePages(data)
const pages = searchPages(data)
const boards = pages.filter((page) => page.slug.startsWith('placa-mae-para-'))
const priced = pages.filter((page) => !['como-montar-pc', 'fps-por-placa-de-video', 'acessorios-para-pc'].includes(page.slug))

describe('páginas de busca', () => {
  it('existem de R$ 1.000 a R$ 8.000, e o risco vem antes da lista', () => {
    expect(guides.map((page) => page.slug)).toEqual(['pc-ate-1000-reais', 'pc-ate-1500-reais', 'pc-ate-2000-reais', 'pc-ate-2500-reais', 'pc-ate-3000-reais', 'pc-ate-4000-reais', 'pc-ate-6000-reais', 'pc-ate-8000-reais'])
    guides.forEach((guide, index) => {
      const sheet = new DOMParser().parseFromString(renderGuide(pages[index]!, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html').querySelector('.sheet')
      const risks = guide.build.kit?.risks ?? []
      expect(sheet?.textContent?.includes('Tem risco'), guide.slug).toBe(risks.length > 0)
      for (const risk of risks) expect(sheet?.querySelector('.parts')?.previousElementSibling?.previousElementSibling?.textContent, guide.slug).toContain(risk)
      expect(sheet?.querySelectorAll('.parts li').length).toBe(componentsOf(guide.build).length + (guide.build.boxedCooler ? 1 : 0))
    })
  })

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('os preços são os do catálogo, somam o total e cabem no orçamento', () => {
    for (const { build, budgetCents } of data.budgets) {
      for (const part of build.parts) {
        // O catálogo só guarda o preço de um pente; o par é o dobro.
        const single = (id: string) => (part.pair ? id.replace(/-x2$/, '') : id)
        const units = part.pair ? 2 : 1
        const price = catalog.prices.find((candidate) => candidate.id === single(part.priceId))
        expect(price).toMatchObject({ component_id: single(part.id), price_cents: part.priceCents / units, store: part.store })
        expect(price?.pix_price_cents ?? null).toBe(part.pixPriceCents === null ? null : part.pixPriceCents / units)
        expect(Date.parse(price?.observed_at ?? '')).toBe(Date.parse(part.observedAt))
      }
      expect(purchasesOf(build).reduce((sum, part) => sum + part.priceCents, 0)).toBe(build.totalCents)
      expect(build.totalCents).toBeLessThanOrEqual(budgetCents)
    }
  })

  it('nenhum guia com placa de vídeo economiza no SSD, nem o de placa atual na memória', () => {
    const tiers = new Map(read<{ components: { id: string; performance_tier?: number }[] }>('../data/catalog.json').components.map((part) => [part.id, part.performance_tier ?? 0]))
    for (const { build, budgetCents } of data.budgets) {
      const gpu = build.parts.find((part) => part.type === 'gpu')
      if (budgetCents >= 200_000) expect(build.storageGb, String(budgetCents)).toBeGreaterThanOrEqual(240)
      // Com 8 GB, a placa da classe 4 em diante só fica se nenhuma igual couber com 16 GB (backend/tests/minimums.rs).
      if (gpu && (tiers.get(gpu.id) ?? 0) >= 4) expect(build.ramGb, String(budgetCents)).toBeGreaterThanOrEqual(16)
    }
  })

  it('cada guia de orçamento diz as datas dos preços, avisa da pouca memória antes do total e explica a ferramenta', () => {
    guides.forEach((guide, index) => {
      const page = new DOMParser().parseFromString(renderGuide(pages[index]!, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
      const dates = purchasesOf(guide.build).map((part) => Date.parse(part.observedAt))
      const shown = [...page.querySelectorAll('.date time')].map((time) => Date.parse(time.getAttribute('datetime') ?? ''))
      expect(shown[0]).toBe(Math.min(...dates))
      if (shown.length > 1) expect(shown[1]).toBe(Math.max(...dates))
      expect(pages[index]!.updatedAt).toBe(purchasesOf(guide.build).find((part) => Date.parse(part.observedAt) === Math.max(...dates))?.observedAt)

      const sheet = page.querySelector('.sheet')?.textContent ?? ''
      const little = guide.build.ramGb < 16 && guide.build.parts.some((part) => part.type === 'gpu')
      expect(sheet.includes('muitos jogos novos pedem 16 GB'), guide.slug).toBe(little)
      if (little) expect(sheet.indexOf('muitos jogos novos')).toBeLessThan(sheet.indexOf('Total'))
      expect(sheet).toContain(guide.tool ? 'A ferramenta pode mostrar outro PC.' : 'mostra este mesmo PC')
      if (guide.tool) expect(sheet).toContain(guide.tool.cpu)
      expect(guide.description.length, guide.slug).toBeLessThanOrEqual(160)
    })
  })

  it.each(pages)('$slug tem metadados na URL configurada', (guide) => {
    const page = new DOMParser().parseFromString(renderGuide(guide, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
    const url = `${siteUrl}/${guide.slug}`
    expect(page.title).toContain('Montaê')
    expect(page.querySelector('meta[name="description"]')?.getAttribute('content')?.length).toBeGreaterThan(50)
    expect(page.querySelector('link[rel="canonical"]')?.getAttribute('href')).toBe(url)
    expect(page.querySelector('meta[property="og:url"]')?.getAttribute('content')).toBe(url)
    expect(page.querySelector('meta[property="og:image"]')?.getAttribute('content')).toBe(`${siteUrl}/og.png`)
    expect(page.querySelectorAll('h1')).toHaveLength(1)
    expect(page.querySelector('script:not([type="application/ld+json"])')).toBeNull()
    expect(page.querySelector('nav[aria-label="Trilha"] a[href="/guias"]')).toBeTruthy()
  })

  // O PC pronto não tem link de afiliado nem passa por /r/.
  it.each(priced.filter((page) => page.slug !== 'pc-pronto-ou-montar'))('$slug tem data e links patrocinados', (guide) => {
    const page = new DOMParser().parseFromString(renderGuide(guide, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
    expect(page.querySelector('time')?.textContent).toMatch(/^\d{2}\/\d{2}\/\d{4}$/)
    expect(page.querySelector('a.cta')?.getAttribute('href')).toMatch(/^\/montar\/(orcamento\?pecas=[a-z0-9-]+|lista\?(orcamento=\d+&)?pecas=[a-z0-9,%-]+(&uso=trabalho)?)$/i)
    const offers = [...page.querySelectorAll('a.store')]
    expect(offers.length).toBeGreaterThan(0)
    for (const offer of offers) {
      expect(offer.getAttribute('href')).toMatch(/^\/r\//)
      expect(offer.getAttribute('rel')).toBe('sponsored noopener')
    }
  })

  it('os botões de busca dizem o verbo e a loja, e a Shopee sabe que o clique veio do guia', () => {
    const page = new DOMParser().parseFromString(renderGuide(pages[0]!, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
    const buttons = [...page.querySelectorAll('.parts .shops a')]
    expect(buttons.length).toBeGreaterThan(0)
    for (const button of buttons) {
      const visible = [...button.childNodes].filter((node) => node.nodeType === node.TEXT_NODE).map((node) => node.textContent).join('')
      expect(visible).toMatch(/^(Buscar na (Amazon|Shopee|AliExpress)|Comprar na Shopee|Shopee: R\$\s[\d.]+,\d{2})$/)
      const url = new URL(button.getAttribute('href') ?? '', siteUrl)
      if (url.hostname === 's.shopee.com.br') expect(url.searchParams.get('sub_id')).toBe('montae-guia')
    }
  })

  it('o botão laranja não perde o contraste no hover, e o total quebra em vez de vazar', () => {
    const css = readFileSync(join(root, 'guides', 'guides.css'), 'utf8')
    expect(css).toMatch(/\.cta:hover \{ background: var\(--color-primary-hover\); color: var\(--color-text-on-primary\); \}/)
    expect(css).not.toMatch(/\.total strong \{[^}]*nowrap/)
  })

  it('cada guia de orçamento tem um link de loja por peça', () => {
    guides.forEach((guide, index) => {
      const page = new DOMParser().parseFromString(renderGuide(pages[index]!, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
      expect(page.querySelectorAll('.parts a.store')).toHaveLength(purchasesOf(guide.build).length)
    })
  })

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('as páginas de placa-mãe só listam pares confirmados, com a fonte e a BIOS', () => {
    const { components } = read<{ components: { id: string; cpu_support?: { cpu_id: string; status: string; min_bios?: string; source_url: string }[] }[] }>('../data/catalog.json')
    expect(boards.map((page) => page.slug)).toContain('placa-mae-para-ryzen-5-5500')
    data.cpus.forEach((cpu, index) => {
      const page = new DOMParser().parseFromString(renderGuide(boards[index]!, pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
      expect(page.querySelector('h1')?.textContent).toBe(`Que placa-mãe serve no ${cpu.name}?`)
      const rows = [...page.querySelectorAll('.parts li')]
      expect(rows).toHaveLength(cpu.boards.length)
      cpu.boards.forEach((board, row) => {
        const support = components.find(({ id }) => id === board.id)?.cpu_support?.find(({ cpu_id }) => cpu_id === cpu.id)
        expect(support?.status).toBe('supported')
        expect(rows[row]?.querySelector('.note a')?.getAttribute('href')).toBe(support?.source_url)
        expect(rows[row]?.textContent?.includes('ou mais nova')).toBe(Boolean(support?.min_bios))
      })
    })
  })

  it('com VITE_API_BASE, os botões de loja vão direto à API, inclusive com barra no final', () => {
    const [guide] = guides
    if (!guide) throw new Error('sem guias')
    for (const apiBase of ['https://api.exemplo.test', 'https://api.exemplo.test/']) {
      const page = new DOMParser().parseFromString(renderGuide(pages[0]!, pages, { siteUrl, cssHref: '/assets/g.css', apiBase }), 'text/html')
      expect([...page.querySelectorAll('.parts a.store')].map((offer) => offer.getAttribute('href'))).toEqual(purchasesOf(guide.build).map((part) => `https://api.exemplo.test/r/${part.priceId}`))
      expect(page.querySelector('a.cta')?.getAttribute('href')).toMatch(/^\/montar\/lista/)
    }
  })

  it('só conta visitas quando há um endereço de contagem', () => {
    const image = (countUrl: string | null) => new DOMParser().parseFromString(renderGuide(pages[0]!, pages, { siteUrl, cssHref: '/assets/g.css', countUrl }), 'text/html').querySelector('img')
    expect(image(null)).toBeNull()
    expect(image('https://montae.goatcounter.com/count')?.getAttribute('src')).toBe('https://montae.goatcounter.com/count?p=%2Fpc-ate-1000-reais')
  })

  it('preço na descrição, que aparece na busca, vem com a data', () => {
    for (const page of pages.filter(({ description }) => description.includes('R$'))) expect(page.description, page.slug).toMatch(/preços (vistos a partir de|de) \d{2}\/\d{2}\/\d{4}/i)
  })

  it('/guias leva a todos os guias', () => {
    const page = new DOMParser().parseFromString(renderGuideIndex(pages, { siteUrl, cssHref: '/assets/g.css' }), 'text/html')
    const links = [...page.querySelectorAll('.guides a')].map((link) => link.getAttribute('href'))
    expect(links).toEqual(GUIDE_GROUPS.flatMap((group) => pages.filter((guide) => guide.group === group)).map(({ slug }) => `/${slug}`))
    expect(links).toHaveLength(pages.length)
    expect(page.querySelectorAll('h1')).toHaveLength(1)
  })

  it('lastmod é a data do preço mais novo do catálogo em cada página, e página sem preço não tem', () => {
    const sitemap = new DOMParser().parseFromString(renderSitemap(pages, appPages(data, snapshot), siteUrl), 'text/xml')
    const lastmod = new Map([...sitemap.querySelectorAll('url')].map((url) => [url.querySelector('loc')?.textContent, url.querySelector('lastmod')?.textContent]))
    const at = (path: string) => lastmod.get(`${siteUrl}${path}`)
    const latest = (dates: string[]) => Math.max(...dates.map((date) => Date.parse(date)))
    const seen = (id: string) => catalog.prices.filter((price) => price.component_id === id).map((price) => price.observed_at)
    for (const id of ['cpu-amd-ryzen-5-5500', 'gpu-pcyes-rtx4060-8gb']) expect(Date.parse(at(`/catalogo/${id}`) ?? '')).toBe(latest(seen(id)))
    expect(Date.parse(at('/catalogo') ?? '')).toBe(latest(catalog.prices.map((price) => price.observed_at)))
    expect(Date.parse(at('/guias') ?? '')).toBe(latest(pages.map((page) => page.updatedAt)))
    guides.forEach(({ slug, build }) => expect(Date.parse(at(`/${slug}`) ?? '')).toBe(latest(purchasesOf(build).map((part) => part.observedAt))))
    for (const path of ['/', '/como-funciona', '/privacidade']) {
      expect(lastmod.has(`${siteUrl}${path}`)).toBe(true)
      expect(at(path), path).toBeUndefined()
    }
  })

  // O Google abre as páginas com JavaScript e obedece ao robots.txt: sem o catálogo, leria um aviso de erro.
  it('sitemap lista as páginas; robots.txt bloqueia /r/ e a API, menos o catálogo que as páginas leem', () => {
    const sitemap = renderSitemap(pages, appPages(data), siteUrl)
    for (const page of pages) expect(sitemap).toContain(`<loc>${siteUrl}/${page.slug}</loc>`)
    expect(renderRobots(siteUrl)).toContain('Disallow: /api/\nAllow: /api/v1/catalog/\n')
    expect(renderRobots(siteUrl)).toContain('Disallow: /r/')
    expect(renderRobots(siteUrl)).toContain(`Sitemap: ${siteUrl}/sitemap.xml`)
  })
})

describe('páginas do app com título próprio', () => {
  const index = readFileSync(join(root, 'index.html'), 'utf8')
  const apps = appPages(data)

  // Falhou? O catálogo mudou: rode `bash scripts/capture-guides.sh`.
  it('há uma por peça do catálogo e nenhuma a mais: peça arquivada vira 404 e sai do sitemap', () => {
    const ids = read<{ components: { id: string }[] }>('../data/catalog.json').components.map(({ id }) => `/catalogo/${id}`)
    expect(apps.map((page) => page.path).filter((path) => path.startsWith('/catalogo/')).sort()).toEqual(ids.sort())
    const archived = read<{ components: { id: string }[] }>('../data/catalog-archive.json').components.map(({ id }) => `/catalogo/${id}`)
    const sitemap = renderSitemap(pages, apps, siteUrl)
    for (const path of archived.filter((path) => !ids.includes(path))) expect(sitemap).not.toContain(`${path}</loc>`)
    expect(new Set(apps.map((page) => page.title)).size).toBe(apps.length)
  })

  it('troca só os metadados e mantém o app', () => {
    const part = apps.find((page) => page.path.endsWith('cpu-amd-ryzen-5-5500'))
    if (!part) throw new Error('peça ausente')
    const page = new DOMParser().parseFromString(renderAppPage(index, part, siteUrl), 'text/html')
    expect(page.title).toBe('Processador Ryzen 5 5500: preço e ficha · Montaê')
    expect(page.querySelector('link[rel="canonical"]')?.getAttribute('href')).toBe(`${siteUrl}/catalogo/cpu-amd-ryzen-5-5500`)
    expect(page.querySelector('meta[name="description"]')?.getAttribute('content')).toContain('Ryzen 5 5500')
    expect(page.querySelector('#root')).toBeTruthy()
  })

  it('o início tem o próprio canonical; atalhos apontam para a página principal', () => {
    const canonical = (html: string) => [...new DOMParser().parseFromString(html, 'text/html').querySelectorAll('link[rel="canonical"]')].map((link) => link.getAttribute('href'))
    expect(canonical(index)).toEqual(['__SITE_URL__/'])
    for (const page of UNLISTED_PAGES) {
      const html = renderAppPage(index, page, siteUrl)
      expect(canonical(html), page.path).toEqual(page.canonical ? [`${siteUrl}${page.canonical}`] : [])
      expect(html.includes('content="noindex"'), page.path).toBe(!page.canonical)
      expect(renderSitemap(pages, apps, siteUrl)).not.toContain(`${siteUrl}${page.path}</loc>`)
    }
  })

  it('a página 404 não é indexada e, sem JavaScript, leva a orçamento, catálogo e guias', () => {
    const html = renderNotFound(index, pages, { siteUrl, cssHref: '/assets/g.css' })
    const page = new DOMParser().parseFromString(html, 'text/html')
    expect(page.title).toBe('Página não encontrada · Montaê')
    expect(page.querySelector('meta[name="robots"]')?.getAttribute('content')).toBe('noindex')
    expect(page.querySelector('link[rel="canonical"], meta[property="og:url"]')).toBeNull()
    // O app monta em #root vazio: não há marcação para o React conferir nem texto que pisque antes dele.
    expect(page.querySelector('#root')?.childNodes).toHaveLength(0)
    // DOMParser não executa scripts, então trata <noscript> como marcação comum.
    const links = [...page.querySelectorAll('body noscript a')].map((link) => link.getAttribute('href'))
    expect(links).toEqual(expect.arrayContaining(['/', '/montar/orcamento', '/catalogo', ...pages.map(({ slug }) => `/${slug}`)]))
    expect(page.querySelectorAll('body noscript h1')).toHaveLength(1)
  })
})

describe('URL pública', () => {
  it('usa o Render por padrão e remove a barra final', () => {
    expect(DEFAULT_SITE_URL).toBe('https://montae.onrender.com')
    expect(resolveSiteUrl(undefined)).toBe(DEFAULT_SITE_URL)
    expect(resolveSiteUrl('')).toBe(DEFAULT_SITE_URL)
    expect(resolveSiteUrl('https://exemplo.test/')).toBe(siteUrl)
  })

  it.each(['exemplo.test', 'ftp://exemplo.test', 'https://exemplo.test/caminho', 'https://exemplo.test/?a=1'])('recusa %s', (value) => {
    expect(() => resolveSiteUrl(value)).toThrow(/VITE_SITE_URL/)
  })

  it('o index.html não fixa domínio', () => {
    const html = readFileSync(join(root, 'index.html'), 'utf8')
    expect(html).toContain('content="__SITE_URL__/og.png"')
    expect(html).not.toMatch(/https?:\/\//)
  })
})
