/** Páginas estáticas de busca, geradas no build a partir de guides.json (capturado do motor). */
import { AFFILIATE_DISCLOSURE } from '../src/features/catalog/affiliate.ts'
import { formatBRL } from '../src/lib/money.ts'

export interface GuidePart {
  id: string
  type: string
  name: string
  priceId: string
  priceCents: number
  pixPriceCents: number | null
  store: string
  observedAt: string
}

export interface GuideBuild {
  totalCents: number
  requiredWatts: number
  psuWatts: number
  parts: GuidePart[]
}

export interface GuidesData {
  budgets: { budgetCents: number; recommended: number; build: GuideBuild }[]
}

export interface GuideOptions {
  siteUrl: string
  cssHref: string
}

export interface GuidePage {
  slug: string
  label: string
  title: string
  description: string
  intro: string
  build: GuideBuild
  budgetCents: number
}

export const DEFAULT_SITE_URL = 'https://montae.onrender.com'

const APP_PATHS = ['/', '/montar/orcamento', '/montar/pecas', '/catalogo', '/como-funciona', '/afiliados', '/privacidade', '/contato']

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

/** URL pública sem barra final. Vazia vale o padrão; inválida falha o build em vez de publicar links quebrados. */
export function resolveSiteUrl(raw: string | undefined): string {
  const value = raw?.trim() || DEFAULT_SITE_URL
  const url = URL.canParse(value) ? new URL(value) : null
  if (!url || !/^https?:$/.test(url.protocol) || url.pathname !== '/' || url.search || url.hash || url.username) {
    throw new Error(`VITE_SITE_URL deve ser só esquema e domínio, como ${DEFAULT_SITE_URL}: ${value}`)
  }
  return url.origin
}

export function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (char) => `&#${char.charCodeAt(0)};`)
}

const reais = (cents: number) => formatBRL(cents).replace(/,00$/, '')

function dateBR(iso: string): string {
  return new Intl.DateTimeFormat('pt-BR', { timeZone: 'America/Sao_Paulo', day: '2-digit', month: '2-digit', year: 'numeric' }).format(new Date(iso))
}

/** Data mais antiga entre os preços da montagem, em ISO. */
export function oldestObservation(build: GuideBuild): string {
  return build.parts.map((part) => part.observedAt).reduce((oldest, date) => (Date.parse(date) < Date.parse(oldest) ? date : oldest))
}

export function guidePages(data: GuidesData): GuidePage[] {
  return data.budgets.map(({ budgetCents, recommended, build }) => {
    const budget = reais(budgetCents)
    const found = `${recommended.toLocaleString('pt-BR')} ${recommended === 1 ? 'montagem recomendada' : 'montagens recomendadas'}`
    return {
      slug: `pc-ate-${budgetCents / 100}-reais`,
      label: `PC até ${budget}`,
      title: `PC até ${budget}: montagem completa por ${reais(build.totalCents)}`,
      description: `A montagem mais barata que o motor do Montaê recomenda até ${budget}: ${build.parts.length} peças, ${formatBRL(build.totalCents)}, com loja e data de cada preço.`,
      // A página é estática: a data deixa claro a quando a contagem se refere.
      intro: `Com os preços vistos em ${dateBR(oldestObservation(build))}, o motor encontrou ${found} até ${budget}. Esta é a mais barata, com todas as peças disponíveis na loja naquele momento.`,
      build,
      budgetCents,
    }
  })
}

function partItem(part: GuidePart): string {
  const store = escapeHtml(part.store)
  const name = escapeHtml(part.name)
  const pix = part.pixPriceCents === null ? '' : `<span class="pix">${formatBRL(part.pixPriceCents)} no PIX</span>`
  return `
        <li>
          <span class="type">${escapeHtml(TYPE_LABELS[part.type] ?? part.type)} · ${store}</span>
          <span class="name">${name}</span>
          <span class="price">${formatBRL(part.priceCents)}${pix}<a href="/r/${encodeURIComponent(part.priceId)}" target="_blank" rel="sponsored noopener" aria-label="Ver na loja ${store}: ${name} (abre em nova aba)">Ver na loja</a></span>
        </li>`
}

function buildSection({ build, budgetCents }: GuidePage): string {
  const observed = oldestObservation(build)
  const query = new URLSearchParams({ orcamento: String(budgetCents), pecas: build.parts.map((part) => part.id).join(',') })
  return `
      <h2>A montagem</h2>
      <p class="total">${formatBRL(build.totalCents)}</p>
      <p class="date">Preços vistos em <time datetime="${observed}">${dateBR(observed)}</time>. O total usa o preço normal, não o do PIX. Confira na loja antes de comprar.</p>
      <ul class="parts">${build.parts.map(partItem).join('')}
      </ul>
      <p><a class="cta" href="/montar/orcamento?${escapeHtml(query.toString())}">Abrir esta montagem no Montaê</a></p>
      <h2>Por que esta</h2>
      <p>O motor testa as peças do catálogo entre si: soquete, tipo de memória, cooler, formato da placa-mãe no gabinete e interface da placa de vídeo. A fonte tem ${build.psuWatts} W, e a estimativa de consumo com margem de 30% é de ${build.requiredWatts} W. Só é recomendada a montagem em que todas essas verificações passam, e o menor preço vem primeiro. Não medimos desempenho nem conferimos o tamanho físico das peças.</p>`
}

export function renderGuide(page: GuidePage, all: GuidePage[], { siteUrl, cssHref }: GuideOptions): string {
  const url = `${siteUrl}/${page.slug}`
  const title = escapeHtml(page.title)
  const description = escapeHtml(page.description)
  const others = all
    .filter((other) => other.slug !== page.slug)
    .map((other) => `<a href="/${other.slug}">${escapeHtml(other.label)}</a>`)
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
    <meta property="og:image" content="${siteUrl}/apple-touch-icon.png" />
    <link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png" />
    <link rel="stylesheet" href="${cssHref}" />
  </head>
  <body>
    <header>
      <a class="brand" href="/">Montaê</a>
      <a href="/montar/orcamento">Montar por orçamento</a>
    </header>
    <main>
      <h1>${title}</h1>
      <p>${escapeHtml(page.intro)}</p>${buildSection(page)}
      <h2>Outros guias</h2>
      <nav aria-label="Outros guias">
        ${others}
      </nav>
    </main>
    <footer>
      <p>${escapeHtml(AFFILIATE_DISCLOSURE)}</p>
      <p><a href="/como-funciona">Como o motor funciona</a> · <a href="/afiliados">Aviso de afiliados</a> · <a href="/privacidade">Privacidade</a></p>
    </footer>
  </body>
</html>
`
}

export function renderSitemap(pages: GuidePage[], siteUrl: string): string {
  const app = APP_PATHS.map((path) => `  <url><loc>${siteUrl}${path}</loc></url>`)
  const guides = pages.map((page) => `  <url><loc>${siteUrl}/${page.slug}</loc><lastmod>${oldestObservation(page.build).slice(0, 10)}</lastmod></url>`)
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${[...app, ...guides].join('\n')}\n</urlset>\n`
}

/** `/r/` conta cliques e sai do site; `/api/` não é conteúdo. */
export function renderRobots(siteUrl: string): string {
  return `User-agent: *\nDisallow: /r/\nDisallow: /api/\n\nSitemap: ${siteUrl}/sitemap.xml\n`
}
