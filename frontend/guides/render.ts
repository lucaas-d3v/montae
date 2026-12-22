/** Páginas estáticas de busca, geradas no build a partir de guides.json (capturado do motor). */
import { normalizeApiBase, offerUrl } from '../src/api/offerUrl.ts'
import { AFFILIATE_DISCLOSURE } from '../src/features/catalog/affiliate.ts'
import { biosNotice, lengthNotice } from '../src/lib/notices.ts'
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
  gpuRecommendedPsuWatts: number | null
  psuWatts: number
  /** Cooler que vem na caixa do processador; com ele, `parts` não tem cooler. */
  boxedCooler: string | null
  /** Placa de vídeo sem comprimento conferido, com o limite do gabinete. */
  gpuLengthUnverified: { max_length_mm: number | null } | null
  /** BIOS mínima que a placa-mãe exige para o processador. */
  minBios: string | null
  parts: GuidePart[]
}

export interface PartPage {
  id: string
  type: string
  name: string
  fullName: string
}

export interface GuidesData {
  parts: PartPage[]
  budgets: { budgetCents: number; recommended: number; build: GuideBuild }[]
}

export interface GuideOptions {
  siteUrl: string
  cssHref: string
  /** `VITE_API_BASE`. Vazia: os botões de loja usam `/r/` na própria origem. */
  apiBase?: string
}

export interface AppPage {
  path: string
  title: string
  description: string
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

/** Páginas do React com título e descrição próprios já no HTML. O início usa o index.html como está. */
const APP_PAGES: AppPage[] = [
  { path: '/montar/orcamento', title: 'Montar PC por orçamento', description: 'Diga quanto dá para gastar e veja até três PCs completos, com preço e link de cada peça em lojas brasileiras.' },
  { path: '/montar/pecas', title: 'Montar PC por peças', description: 'Escolha as peças do seu PC, some os preços e veja se elas funcionam juntas.' },
  { path: '/catalogo', title: 'Peças de PC e preços', description: 'Processadores, placas de vídeo, placas-mãe, memórias e mais, com o preço visto em lojas brasileiras e a data.' },
  { path: '/como-funciona', title: 'Como o Montaê escolhe os PCs', description: 'O que conferimos entre as peças, como comparamos os PCs, de onde vêm os preços e o que ainda não fazemos.' },
  { path: '/afiliados', title: 'Aviso de afiliados', description: 'O Montaê pode ganhar comissão por compras feitas pelos links de loja. Isso não muda as recomendações.' },
  { path: '/privacidade', title: 'Privacidade', description: 'Que dados o Montaê usa, por quanto tempo e com quem fala.' },
  { path: '/contato', title: 'Contato', description: 'Como falar com o Montaê.' },
]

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

function hasCard(build: GuideBuild): boolean {
  return build.parts.some((part) => part.type === 'gpu')
}

/** "Ryzen 5 5500 e RTX 4060 8 GB" ou "Ryzen 3 3200G com vídeo integrado". */
function mainParts(build: GuideBuild): string {
  const names = build.parts.filter((part) => part.type === 'cpu' || part.type === 'gpu').map((part) => part.name)
  return hasCard(build) ? names.join(' e ') : `${names.join(' e ')} com vídeo integrado`
}

export function guidePages(data: GuidesData): GuidePage[] {
  return data.budgets.map(({ budgetCents, recommended, build }) => {
    const budget = reais(budgetCents)
    const found = `${recommended.toLocaleString('pt-BR')} ${recommended === 1 ? 'montagem que cabe' : 'montagens que cabem'}`
    return {
      slug: `pc-ate-${budgetCents / 100}-reais`,
      label: `PC até ${budget}`,
      title: `PC até ${budget}: ${mainParts(build)}`,
      description: `O melhor PC completo que cabe em ${budget} pelos preços de ${dateBR(oldestObservation(build))}: ${build.parts.length} peças por ${formatBRL(build.totalCents)}, com o link de cada loja.`,
      // A página é estática: a data deixa claro a quando a contagem se refere.
      intro: `Com os preços vistos em ${dateBR(oldestObservation(build))}, encontramos ${found} até ${budget}. Esta é a de melhor nota, com todas as peças em estoque naquele momento.`,
      build,
      budgetCents,
    }
  })
}

function partItem(part: GuidePart, apiBase: string): string {
  const store = escapeHtml(part.store)
  const name = escapeHtml(part.name)
  return `
          <li>
            <span class="type">${escapeHtml(TYPE_LABELS[part.type] ?? part.type)}</span>
            <span class="name"><a href="/catalogo/${encodeURIComponent(part.id)}">${name}</a></span>
            <span class="price">${formatBRL(part.priceCents)}</span>
            <a class="store" href="${escapeHtml(offerUrl(apiBase, part.priceId))}" target="_blank" rel="sponsored noopener">Ver na ${store}<span class="sr-only">: ${name} (abre em nova aba)</span></a>
          </li>`
}

function boxedCoolerItem(name: string): string {
  return `
          <li>
            <span class="type">${TYPE_LABELS['cooler']}</span>
            <span class="name">${escapeHtml(name)}</span>
            <span class="price">Vem na caixa</span>
          </li>`
}

function buildSection({ build, budgetCents }: GuidePage, apiBase: string): string {
  const observed = oldestObservation(build)
  const named = (type: string) => build.parts.find((part) => part.type === type)?.name ?? ''
  const notices = [biosNotice({ min_bios: build.minBios }), lengthNotice(build.gpuLengthUnverified, named('gpu'), named('case'))].filter((notice) => notice !== null)
  const pix = build.parts.reduce((sum, part) => sum + (part.pixPriceCents ?? part.priceCents), 0)
  return `
      <section class="sheet" aria-label="A montagem">
        <h2>${escapeHtml(mainParts(build))}</h2>
        <ul class="parts">${build.parts.map((part) => partItem(part, apiBase)).join('')}${build.boxedCooler ? boxedCoolerItem(build.boxedCooler) : ''}
        </ul>${notices.map((notice) => `
        <p class="notice">${escapeHtml(notice)}</p>`).join('')}
        <p class="total"><span>Total</span> <strong>${formatBRL(build.totalCents)}</strong></p>${pix < build.totalCents ? `
        <p class="pix"><span>Pagando no PIX</span> <span>${formatBRL(pix)}</span></p>` : ''}
        <p class="date">Preços vistos em <time datetime="${observed}">${dateBR(observed)}</time>. Eles podem ter mudado.</p>
        <p><a class="cta" href="/montar/orcamento?orcamento=${budgetCents}">Ver com os preços de agora</a></p>
      </section>
      <h2>Por que esta</h2>
      <p>Conferimos soquete, a lista de processadores da placa-mãe, tipo de memória, encaixe e altura do cooler, formato da placa-mãe no gabinete${hasCard(build) ? ' e interface da placa de vídeo' : ''} pelas fichas. A fonte tem ${build.psuWatts} W, e estimamos que o PC precise de ${build.requiredWatts} W, já com 30% de folga${build.gpuRecommendedPsuWatts !== null ? `, e o fabricante da placa de vídeo pede ${build.gpuRecommendedPsuWatts} W` : ''}. Entre os PCs que passam em tudo, este tem a melhor nota para jogos e uso geral. A nota é uma avaliação nossa, não um teste.${hasCard(build) ? ' O tamanho da fonte a gente não confere: olhe na página da loja.' : ' Sem placa de vídeo, ele serve para estudo, trabalho e jogos leves, e dá para pôr uma depois.'}</p>`
}

const TYPE_ARTICLES: Record<string, string> = { cpu: 'do processador', motherboard: 'da placa-mãe', ram: 'da memória', storage: 'do SSD', gpu: 'da placa de vídeo', cooler: 'do cooler', case: 'do gabinete', psu: 'da fonte' }

/** Páginas do app que ganham um HTML próprio no build, com as de cada peça. */
export function appPages(data: GuidesData): AppPage[] {
  return [
    ...APP_PAGES,
    ...data.parts.map((part) => ({
      path: `/catalogo/${part.id}`,
      title: `${part.name}: preço e ficha`,
      description: `Preço e ficha ${TYPE_ARTICLES[part.type] ?? 'da peça'} ${part.name} em lojas brasileiras. Modelo: ${part.fullName}.`,
    })),
  ]
}

/** Troca título, descrição e endereço do index.html já gerado; o resto da página é o mesmo app. */
export function renderAppPage(indexHtml: string, page: AppPage, siteUrl: string): string {
  const title = escapeHtml(`${page.title} · Montaê`)
  const description = escapeHtml(page.description)
  const url = `${siteUrl}${page.path}`
  const replace = (html: string, pattern: RegExp, value: string) => {
    if (!pattern.test(html)) throw new Error(`index.html sem ${pattern}`)
    return html.replace(pattern, () => value)
  }
  let html = replace(indexHtml, /<title>[^<]*<\/title>/, `<title>${title}</title>\n    <link rel="canonical" href="${url}" />\n    <meta property="og:url" content="${url}" />`)
  html = replace(html, /<meta name="description" content="[^"]*" \/>/, `<meta name="description" content="${description}" />`)
  html = replace(html, /<meta property="og:title" content="[^"]*" \/>/, `<meta property="og:title" content="${title}" />`)
  return replace(html, /<meta property="og:description" content="[^"]*" \/>/, `<meta property="og:description" content="${description}" />`)
}

export function renderGuide(page: GuidePage, all: GuidePage[], { siteUrl, cssHref, apiBase }: GuideOptions): string {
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
    <meta property="og:image" content="${siteUrl}/og.png" />
    <meta name="twitter:card" content="summary_large_image" />
    <link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png" />
    <link rel="stylesheet" href="${cssHref}" />
  </head>
  <body>
    <header>
      <a class="brand" href="/">Montaê</a>
      <a href="/montar/orcamento">Montar pelo meu valor</a>
    </header>
    <main>
      <h1>${title}</h1>
      <p>${escapeHtml(page.intro)}</p>${buildSection(page, normalizeApiBase(apiBase))}
      <h2>Outros guias</h2>
      <nav aria-label="Outros guias">
        ${others}
      </nav>
    </main>
    <footer>
      <p>${escapeHtml(AFFILIATE_DISCLOSURE)}</p>
      <p><a href="/como-funciona">Como funciona</a> &nbsp; <a href="/afiliados">Aviso de afiliados</a> &nbsp; <a href="/privacidade">Privacidade</a></p>
    </footer>
  </body>
</html>
`
}

export function renderSitemap(pages: GuidePage[], apps: AppPage[], siteUrl: string): string {
  const app = ['/', ...apps.map((page) => page.path)].map((path) => `  <url><loc>${siteUrl}${path}</loc></url>`)
  const guides = pages.map((page) => `  <url><loc>${siteUrl}/${page.slug}</loc><lastmod>${oldestObservation(page.build).slice(0, 10)}</lastmod></url>`)
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${[...app, ...guides].join('\n')}\n</urlset>\n`
}

/** `/r/` conta cliques e sai do site; `/api/` não é conteúdo. */
export function renderRobots(siteUrl: string): string {
  return `User-agent: *\nDisallow: /r/\nDisallow: /api/\n\nSitemap: ${siteUrl}/sitemap.xml\n`
}
