/** Páginas estáticas de busca, geradas no build a partir de guides.json (capturado do motor). */
import { formatBRL } from '../src/lib/money.ts'
import { AFFILIATE_DISCLOSURE } from '../src/features/catalog/affiliate.ts'

export interface GuidePart {
  id: string
  type: string
  name: string
  priceId: string
  priceCents: number
  store: string
  observedAt: string
}

export interface GuideBuild {
  totalCents: number
  requiredWatts: number
  psuWatts: number | null
  parts: GuidePart[]
}

export interface GuidesData {
  cheapest: GuideBuild | null
  budgets: { budgetCents: number; recommended: number; build: GuideBuild | null }[]
  xeon: { cpuCount: number; recommended: number; build: GuideBuild | null }
}

export interface GuideOptions {
  siteUrl: string
  cssHref: string
  analytics?: { src: string; websiteId: string } | undefined
}

export interface GuidePage {
  slug: string
  label: string
  title: string
  description: string
  /** Texto de abertura, em HTML já seguro. */
  intro: string
  build: GuideBuild | null
  budgetCents: number
}

const TYPE_LABELS: Record<string, string> = {
  cpu: 'Processador',
  motherboard: 'Placa-mãe',
  ram: 'Memória',
  storage: 'Armazenamento',
  gpu: 'Placa de vídeo',
  cooler: 'Cooler',
  case: 'Gabinete',
  psu: 'Fonte',
}

export function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`)
}

const reais = (cents: number) => formatBRL(cents).replace(/,00$/, '')
const count = (value: number, one: string, many: string) => `${value.toLocaleString('pt-BR')} ${value === 1 ? one : many}`

function dateBR(iso: string): string {
  return new Intl.DateTimeFormat('pt-BR', { timeZone: 'America/Sao_Paulo', day: '2-digit', month: '2-digit', year: 'numeric' }).format(new Date(iso))
}

/** Data mais antiga entre os preços da montagem, em ISO. */
export function oldestObservation(build: GuideBuild): string {
  return build.parts.map((part) => part.observedAt).reduce((oldest, date) => (Date.parse(date) < Date.parse(oldest) ? date : oldest))
}

export function guidePages(data: GuidesData): GuidePage[] {
  const pages = data.budgets.map(({ budgetCents, recommended, build }): GuidePage => {
    const budget = reais(budgetCents)
    const page = { slug: `pc-ate-${budgetCents / 100}-reais`, label: `PC até ${budget}`, budgetCents }
    if (build) {
      return {
        ...page,
        title: `PC até ${budget}: montagem completa por ${reais(build.totalCents)}`,
        description: `A montagem mais barata que o motor do Montaê recomenda até ${budget}: ${build.parts.length} peças, ${formatBRL(build.totalCents)}, com loja e data de cada preço.`,
        intro: `Com até ${budget}, o motor encontrou ${count(recommended, 'montagem recomendada', 'montagens recomendadas')} no catálogo. A primeira da lista é a mais barata, com todas as peças disponíveis na loja quando o preço foi visto.`,
        build,
      }
    }
    const minimum = data.cheapest
    return {
      ...page,
      title: `PC até ${budget}: dá para montar?`,
      description: minimum
        ? `Com os preços do catálogo, nenhuma montagem completa cabe em ${budget}. A mais barata recomendada custa ${formatBRL(minimum.totalCents)}. Veja as peças.`
        : `Com os preços do catálogo, nenhuma montagem completa cabe em ${budget}.`,
      intro: `Com os preços atuais do catálogo, o motor não recomenda nenhuma montagem completa até ${budget}.${minimum ? ` A mais barata com todas as peças disponíveis custa ${formatBRL(minimum.totalCents)}, ${formatBRL(minimum.totalCents - budgetCents)} acima desse valor. É a que está abaixo.` : ''}`,
      build: minimum,
    }
  })
  const { xeon } = data
  if (xeon.build) {
    pages.push({
      slug: 'pc-com-xeon',
      label: 'PC com Xeon',
      title: `PC com Xeon: montagem completa por ${reais(xeon.build.totalCents)}`,
      description: `A montagem com Xeon mais barata que o motor do Montaê recomenda: ${formatBRL(xeon.build.totalCents)}, com placa-mãe, memória e placa de vídeo compatíveis.`,
      intro: `O catálogo tem ${count(xeon.cpuCount, 'processador Xeon', 'processadores Xeon')}. Esta é a montagem recomendada mais barata com um deles, com todas as peças disponíveis na loja quando o preço foi visto.`,
      build: xeon.build,
      budgetCents: Math.ceil(xeon.build.totalCents / 50_000) * 50_000,
    })
  }
  return pages
}

function buildSection(page: GuidePage, build: GuideBuild): string {
  const parts = build.parts
    .map(
      (part) => `
        <li>
          <span class="type">${TYPE_LABELS[part.type] ?? escapeHtml(part.type)} · ${escapeHtml(part.store)}</span>
          <span class="name">${escapeHtml(part.name)}</span>
          <span class="price">${formatBRL(part.priceCents)}<br /><a href="/r/${encodeURIComponent(part.priceId)}" target="_blank" rel="sponsored noopener" data-umami-event="oferta" data-umami-event-loja="${escapeHtml(part.store)}" data-umami-event-categoria="${escapeHtml(part.type)}" aria-label="Ver na loja ${escapeHtml(part.store)}: ${escapeHtml(part.name)} (abre em nova aba)">Ver na loja</a></span>
        </li>`,
    )
    .join('')
  const pins = build.parts.map((part) => part.id).join(',')
  const budget = Math.max(page.budgetCents, build.totalCents)
  const wattage = build.psuWatts === null ? '' : ` A fonte tem ${build.psuWatts} W, e a estimativa de consumo com margem de 30% é de ${build.requiredWatts} W.`
  return `
      <h2>A montagem</h2>
      <p class="total">${formatBRL(build.totalCents)}</p>
      <p class="date">Preços vistos em <time datetime="${oldestObservation(build).slice(0, 10)}">${dateBR(oldestObservation(build))}</time>. Confira na loja antes de comprar.</p>
      <ul class="parts">${parts}
      </ul>
      <p><a class="cta" href="/montar/orcamento?${escapeHtml(new URLSearchParams({ orcamento: String(budget), pecas: pins }).toString())}">Abrir esta montagem no Montaê</a></p>
      <h2>Por que esta</h2>
      <p>O motor testa as peças do catálogo entre si: soquete, tipo de memória, cooler, tamanho do gabinete e interface da placa de vídeo.${wattage} Só entra na lista a montagem em que todas essas verificações passam, e o menor preço vem primeiro. Não medimos desempenho.</p>`
}

export function renderGuide(page: GuidePage, all: GuidePage[], options: GuideOptions): string {
  const url = `${options.siteUrl}/${page.slug}`
  const title = escapeHtml(page.title)
  const description = escapeHtml(page.description)
  const analytics = options.analytics
    ? `\n    <script defer src="${escapeHtml(options.analytics.src)}" data-website-id="${escapeHtml(options.analytics.websiteId)}" data-exclude-search="true" data-do-not-track="true"></script>`
    : ''
  const others = all
    .filter((other) => other.slug !== page.slug)
    .map((other) => `<a href="/${other.slug}">${other.label}</a>`)
    .join('\n        ')
  return `<!doctype html>
<html lang="pt-BR">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta name="color-scheme" content="dark" />
    <meta name="theme-color" content="#0F1115" />
    <title>${title} · Montaê</title>
    <meta name="description" content="${description}" />
    <link rel="canonical" href="${url}" />
    <meta property="og:type" content="article" />
    <meta property="og:site_name" content="Montaê" />
    <meta property="og:locale" content="pt_BR" />
    <meta property="og:title" content="${title}" />
    <meta property="og:description" content="${description}" />
    <meta property="og:url" content="${url}" />
    <meta property="og:image" content="${options.siteUrl}/apple-touch-icon.png" />
    <link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png" />
    <link rel="stylesheet" href="${options.cssHref}" />${analytics}
  </head>
  <body>
    <header>
      <a class="brand" href="/">Montaê</a>
      <a href="/montar/orcamento">Montar por orçamento</a>
    </header>
    <main>
      <h1>${title}</h1>
      <p>${page.intro}</p>${page.build ? buildSection(page, page.build) : ''}
      <h2>Outros guias</h2>
      <nav aria-label="Outros guias">
        ${others}
      </nav>
    </main>
    <footer>
      <p>${AFFILIATE_DISCLOSURE}</p>
      <p><a href="/como-funciona">Como o motor funciona</a></p>
    </footer>
  </body>
</html>
`
}

export function renderSitemap(pages: GuidePage[], siteUrl: string): string {
  const app = ['/', '/montar/orcamento', '/montar/pecas', '/catalogo', '/como-funciona'].map((path) => `  <url><loc>${siteUrl}${path}</loc></url>`)
  const guides = pages.map((page) => {
    const lastmod = page.build ? `<lastmod>${oldestObservation(page.build).slice(0, 10)}</lastmod>` : ''
    return `  <url><loc>${siteUrl}/${page.slug}</loc>${lastmod}</url>`
  })
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${[...app, ...guides].join('\n')}\n</urlset>\n`
}

/** `/r/` conta cliques e sai do site; `/api/` não é conteúdo. */
export function renderRobots(siteUrl: string): string {
  return `User-agent: *\nDisallow: /r/\nDisallow: /api/\n\nSitemap: ${siteUrl}/sitemap.xml\n`
}
