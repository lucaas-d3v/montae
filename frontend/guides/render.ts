/** Páginas estáticas de busca, geradas no build a partir de guides.json (capturado do motor). */
import type { CatalogResponse, ComponentOut, ComponentType, SoldBy } from '../src/api/dto.ts'
import { accessoriesPage } from './accessories.ts'
import { assemblyPage } from './assembly.ts'
import { comparisonPages, searchName } from './comparison.ts'
import { fpsPage } from './fps.ts'
import { marketPages } from './market.ts'
import { readyMadePages } from './ready-made.ts'
import { normalizeApiBase, offerUrl } from '../src/api/offerUrl.ts'
import { hitUrl } from '../src/lib/goatcounter.ts'
import { AFFILIATE_DISCLOSURE } from '../src/features/catalog/affiliate.ts'
import { buttonsNote, queryFor, searchStores } from '../src/lib/storeSearch.ts'
import { ACCESSORIES_PAGE, notIncluded, type Purchase } from '../src/lib/extras.ts'
import { CATEGORY_PLURAL, checkText } from '../src/lib/labels.ts'
import { biosNotice, driverNotice, lengthNotice, pairNotice, ramNotice, storageNotice } from '../src/lib/notices.ts'
import { formatBRL } from '../src/lib/money.ts'
import { listPath } from '../src/lib/url.ts'

export interface GuidePart {
  id: string
  type: string
  name: string
  /** Dois pentes de memória iguais, do mesmo anúncio. */
  pair: boolean
  priceId: string
  priceCents: number
  pixPriceCents: number | null
  store: string
  sold_by: SoldBy | null
  seller: string | null
  observedAt: string
  /** O anúncio conferido na loja que paga comissão, mais barato ou não que o da lista. */
  paid?: { store: string; priceId: string; priceCents: number } | null
}

/** Peças vendidas juntas num anúncio só: o preço e o link são do kit. */
export interface GuideKit {
  name: string
  risks: string[]
  summary: string | null
  parts: { id: string; type: string; name: string }[]
  priceId: string
  priceCents: number
  pixPriceCents: number | null
  store: string
  sold_by: SoldBy | null
  seller: string | null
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
  /** A fonte aceita o processador, mas não publica a versão da BIOS. */
  biosUnlisted: boolean
  /** `legacy`: o fabricante só corrige falhas do driver da placa de vídeo. */
  driverSupport: string | null
  ramGb: number
  storageGb: number
  kit: GuideKit | null
  /** As peças compradas separadas, fora as do kit. */
  parts: GuidePart[]
}

/** Tudo o que se compra: o kit, se houver, e cada peça avulsa. */
export const purchasesOf = ({ kit, parts }: GuideBuild) => [...(kit ? [kit] : []), ...parts]
/** Todas as peças do PC, venham ou não de um kit. */
export const componentsOf = ({ kit, parts }: GuideBuild) => [...(kit?.parts ?? []), ...parts]

/** O melhor PC da ferramenta para o mesmo valor, no modo Econômico, quando não é o do guia. */
export interface ToolBuild {
  totalCents: number
  cpu: string
  gpu: string | null
  riskyKit: boolean
}

export interface PartPage {
  id: string
  type: string
  name: string
  fullName: string
}

/** Placa-mãe confirmada para um processador, com a fonte da confirmação. */
export interface GuideBoard extends GuidePart {
  memory: string
  minBios: string | null
  biosUnlisted: boolean
  source: 'manufacturer' | 'store'
  sourceUrl: string
  checkedAt: string
}

export interface CpuGuide {
  id: string
  name: string
  socket: string
  boxedCooler: string | null
  integratedGraphics: boolean
  boards: GuideBoard[]
  /** Mesmo soquete, mas sem confirmação. */
  rejected: { id: string; name: string; code: string; reason: string }[]
}

/** Um lado da comparação, com o PC mais barato que usa a peça e segue o mínimo de SSD e memória (docs/DESEMPENHO.md). */
export interface ComparedPart extends GuidePart {
  specs: Record<string, string>
  tier: number
  basis: string
  pc: { totalCents: number; cpu: string; gpu: string | null; ram: string; ramGb: number; storage: string; storageGb: number; ids: string[] }
}

/** PC pronto de uma loja e as mesmas peças principais compradas separadas, no PIX. */
export interface ReadyMade {
  name: string
  url: string
  store: string
  /** Quando a página do PC pronto foi conferida. */
  observed_at: string
  pix_cents: number
  card_cents: number
  cpu: string
  gpu: string | null
  motherboard: string
  ram: string
  storage: string
  psu: string
  parts: {
    /** Só com ofertas da própria loja ou de loja oficial. Sem uma assim, a do modo Econômico, com o risco dela. */
    safe: boolean
    ids: string[]
    pix_cents: number
    cpu: string
    gpu: string | null
    motherboard: string
    ram: string
    storage: string
    psu: string
    risk: string | null
    /** A data do preço mais antigo. */
    observed_at: string
    offers: Purchase[]
  }
}

export interface GuidesData {
  readyMade: ReadyMade[]
  parts: PartPage[]
  comparisons: [ComparedPart, ComparedPart][]
  /** Placas de vídeo que dá para comprar, da mais barata à mais cara. */
  cards: ComparedPart[]
  /** Processadores com vídeo integrado, com o PC mais barato sem placa. */
  integrated: ComparedPart[]
  /** Fontes à venda, da mais barata à mais cara. */
  psus: (GuidePart & { watts: number; efficiency: string | null })[]
  /** Processador e placa-mãe de cada lado, e a memória que os dois usam. `null` com alguma peça em falta. */
  xeon: { kit: GuidePart[]; rival: GuidePart[]; memory: GuidePart } | null
  /** PCs do modo Estudo e trabalho, sem kit de risco. */
  work: { budgetCents: number; build: GuideBuild }[]
  cpus: CpuGuide[]
  budgets: { budgetCents: number; build: GuideBuild; tool: ToolBuild | null }[]
}

export interface GuideOptions {
  siteUrl: string
  cssHref: string
  /** A fonte do texto. Pedida junto com o CSS, chega antes do primeiro desenho, e a página não pula ao trocar de letra. */
  fontHref?: string
  /** `VITE_API_BASE`. Vazia: os botões de loja usam `/r/` na própria origem. */
  apiBase?: string
  /** Endereço de contagem, de `goatcounterUrl`. `null`: a página não conta visitas. */
  countUrl?: string | null
}

type Crumb = readonly [name: string, path: string]

export interface AppPage {
  path: string
  title: string
  description: string
  /** Arquivos de `src/` que o React carrega para mostrar a página: o CSS deles vai no HTML. */
  modules?: string[]
  /** Data mais nova entre os preços da página. */
  updatedAt?: string
  /** Caminho até a página, o mesmo que ela mostra em "Trilha", com ela no fim. */
  trail?: Crumb[]
  /** Endereço principal, quando este é só um atalho. `null`: a página depende da busca na URL e não é indexada. */
  canonical?: string | null
}

export interface GuidePage {
  slug: string
  label: string
  title: string
  description: string
  intro: string
  build: GuideBuild
  tool: ToolBuild | null
  budgetCents: number
}

/** O que uma página de busca precisa para existir, qualquer que seja o assunto. */
/** Títulos da lista "Outros guias", na ordem em que aparecem. */
export const GUIDE_GROUPS = ['PC por valor', 'Qual comprar', 'Placa-mãe certa', 'Depois da compra'] as const

export interface SearchPage {
  slug: string
  group: (typeof GUIDE_GROUPS)[number]
  label: string
  title: string
  heading: string
  description: string
  /** A data mais nova entre os preços da página, para o `lastmod`: é quando ela mudou pela última vez. */
  updatedAt: string
  /** Ids das peças que a página mostra. */
  parts: string[]
  /** A lista de compras da página, para o Google. */
  list?: { id: string; name: string }[]
  body: (apiBase: string) => string
}

export const DEFAULT_SITE_URL = 'https://montae.onrender.com'

/**
 * Páginas do React com título, descrição e conteúdo já no HTML. O início usa os metadados do index.html.
 *
 * O servidor só responde 200 para arquivo que existe, e cada rota do React vira um arquivo no build. Rota nova entra aqui
 * ou em `UNLISTED_PAGES`; `src/app/router.test.tsx` falha se faltar uma.
 */
const APP_PAGES: (AppPage & { modules: string[] })[] = [
  { path: '/montar/orcamento', modules: ['app/layouts/BuildLayout', 'pages/Budget'], title: 'Montar PC por orçamento', description: 'Diga quanto dá para gastar e veja até três PCs completos, com preço e link de cada peça em lojas brasileiras.' },
  { path: '/montar/pecas', modules: ['app/layouts/BuildLayout', 'pages/Parts'], title: 'Montar PC por peças', description: 'Escolha as peças do seu PC, some os preços e veja se elas funcionam juntas.' },
  { path: '/catalogo', modules: ['app/layouts/BuildLayout', 'pages/Catalog'], title: 'Preço de peças de PC: processador, placa de vídeo e mais', description: 'Processadores, placas de vídeo, placas-mãe, memórias e mais, com o preço visto em lojas brasileiras e a data.' },
  { path: '/como-funciona', modules: ['pages/Method'], title: 'Como o Montaê escolhe os PCs', description: 'O que conferimos entre as peças, como comparamos os PCs, de onde vêm os preços e o que ainda não fazemos.' },
  { path: '/afiliados', modules: ['pages/Affiliates'], title: 'Aviso de afiliados', description: 'O Montaê pode ganhar comissão por compras feitas pelos links de loja. Isso não muda as recomendações.' },
  { path: '/termos', modules: ['pages/Terms'], title: 'Termos de uso', description: 'O que o Montaê faz, o que ele confere, de quem é a venda e como avisar de um erro.' },
  { path: '/privacidade', modules: ['pages/Privacy'], title: 'Privacidade', description: 'Que dados o Montaê usa, por quanto tempo e com quem fala.' },
  { path: '/contato', modules: ['pages/Contact'], title: 'Contato', description: 'Como falar com o Montaê.' },
]

/** Rotas do React que respondem, mas ficam fora do sitemap: a lista de cada pessoa e os endereços antigos. */
export const UNLISTED_PAGES: AppPage[] = [
  { path: '/montar/lista', title: 'Sua lista de peças', description: 'As peças de um PC, com o preço e o link de cada loja.', canonical: null },
  { path: '/montar', title: 'Montar PC por orçamento', description: 'Diga quanto dá para gastar e veja até três PCs completos.', canonical: '/montar/orcamento' },
  { path: '/montar-orcamento', title: 'Montar PC por orçamento', description: 'Diga quanto dá para gastar e veja até três PCs completos.', canonical: '/montar/orcamento' },
  { path: '/montar-manual', title: 'Montar PC por peças', description: 'Escolha as peças do seu PC e some os preços.', canonical: '/montar/pecas' },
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

/** "R$ 1.742" e "RX 7600" não se partem no fim da linha. */
function keepTogether(html: string): string {
  return html.replace(/(R\$|RTX|RX) (?=\d)/g, '$1&nbsp;')
}

export const reais = (cents: number) => formatBRL(cents).replace(/,00$/, '')

export function dateBR(iso: string): string {
  return new Intl.DateTimeFormat('pt-BR', { timeZone: 'America/Sao_Paulo', day: '2-digit', month: '2-digit', year: 'numeric' }).format(new Date(iso))
}

/** Primeira e última visita às lojas entre os preços da montagem, em ISO. */
function observations(build: GuideBuild): [first: string, last: string] {
  const dates = purchasesOf(build).map((part) => part.observedAt).sort((left, right) => Date.parse(left) - Date.parse(right))
  return [dates[0]!, dates[dates.length - 1]!]
}

/** "vistos em 22/12/2026" ou "vistos entre 20/12/2026 e 22/12/2026": cada peça tem a própria data. */
export function seenText(build: GuideBuild, show: (iso: string) => string = dateBR): string {
  const [first, last] = observations(build)
  return dateBR(first) === dateBR(last) ? `vistos em ${show(first)}` : `vistos entre ${show(first)} e ${show(last)}`
}

function hasCard(build: GuideBuild): boolean {
  return componentsOf(build).some((part) => part.type === 'gpu')
}

/** "Ryzen 5 5500 e RTX 4060 8 GB" ou "Ryzen 3 3200G com vídeo integrado". */
function mainNames(cpu: string, gpu: string | null): string {
  return gpu === null ? `${cpu} com vídeo integrado` : `${cpu} e ${gpu}`
}

/** Como a pessoa pesquisa: "Ryzen 5 5500 e RX 580 2048SP", sem a marca da placa. */
function searchedParts(build: GuideBuild): string {
  const gpu = componentsOf(build).find((part) => part.type === 'gpu')
  return gpu ? mainParts(build).replace(gpu.name, searchName(gpu.name)) : mainParts(build)
}

function mainParts(build: GuideBuild): string {
  const named = (type: string) => componentsOf(build).find((part) => part.type === type)?.name ?? null
  return mainNames(named('cpu') ?? '', named('gpu'))
}

/** O guia e a ferramenta podem mostrar PCs diferentes para o mesmo valor. A pessoa precisa saber por quê. */
function toolText({ tool, budgetCents }: GuidePage): string {
  const link = `<a href="/montar/orcamento?orcamento=${budgetCents}">`
  if (tool === null) return `Com estes preços, a nossa ferramenta mostra este mesmo PC como o melhor até ${reais(budgetCents)}. ${link}Monte com o seu valor</a>.`
  const other = `${escapeHtml(mainNames(tool.cpu, tool.gpu))}, por ${formatBRL(tool.totalCents)}`
  const why = tool.riskyKit ? 'Ele usa um kit que sai mais barato que as peças avulsas, mas tem um risco, explicado antes do total. Este guia deixa esses kits de fora.' : 'Ele usa um kit de peças que este guia não considera.'
  return `<strong>A ferramenta pode mostrar outro PC.</strong> Com estes preços, o melhor até ${reais(budgetCents)} no modo Econômico é ${other}. ${why} ${link}Ver na ferramenta</a>.`
}

const COUNT_WORDS = ['', 'Uma', 'Duas', 'Três', 'Quatro', 'Cinco', 'Seis', 'Sete', 'Oito', 'Nove']

function oldest(dates: readonly string[]): string {
  return dates.reduce((first, date) => (Date.parse(date) < Date.parse(first) ? date : first))
}

/** Descrição também aparece na busca do Google: preço nela leva a data, como na página. */
export function seenSince(dates: readonly string[]): string {
  return `Preços vistos a partir de ${dateBR(oldest(dates))}.`
}

export function newest(dates: readonly string[]): string {
  return dates.reduce((last, date) => (Date.parse(date) > Date.parse(last) ? date : last))
}

function priceCell({ name, store, priceId, priceCents }: { name: string; store: string; priceId: string; priceCents: number }, apiBase: string): string {
  return `<span class="price">${formatBRL(priceCents)}<a class="store" href="${escapeHtml(offerUrl(apiBase, priceId))}" target="_blank" rel="sponsored noopener"><span class="sr-only">Preço </span>visto na ${escapeHtml(store)}<span class="sr-only">: ${escapeHtml(name)} (abre em nova aba)</span></a></span>`
}

/** Busca da peça nas lojas afiliadas: o destaque é delas, e o preço ao lado continua sendo o da loja citada. */
export function shopButtons(type: ComponentType, name: string, offer?: PaidOffer): string {
  return searchButtons(queryFor(type, name), name, offer)
}

/** O preço da lista e, se houver, o anúncio na loja que paga comissão: o botão dela vai direto nele e diz o valor, se for outro. */
type PaidOffer = Pick<GuidePart, 'priceCents' | 'paid'> & { apiBase: string }

function searchButtons(query: string, name: string, offer?: PaidOffer): string {
  const buttons = searchStores().map((store) => {
    const paid = offer?.paid?.store === store.name ? offer.paid : null
    const label = !paid ? `Buscar na ${store.name}` : paid.priceCents === offer?.priceCents ? `Comprar na ${store.name}` : `${store.name}: ${formatBRL(paid.priceCents)}`
    return `<a href="${escapeHtml(paid && offer ? offerUrl(offer.apiBase, paid.priceId) : store.href(query, 'guia'))}" target="_blank" rel="sponsored noopener">${label}<span class="sr-only">: ${escapeHtml(name)} (abre em nova aba)</span></a>`
  })
  return `<span class="shops">${buttons.join('')}</span>`
}

function boardItem(board: GuideBoard, apiBase: string): string {
  const name = escapeHtml(board.name)
  const bios = board.minBios ? `Precisa da BIOS ${escapeHtml(board.minBios)} ou mais nova: pergunte ao vendedor. ` : board.biosUnlisted ? 'Ninguém informa a versão da BIOS: pergunte ao vendedor se ela já liga com este processador. ' : board.source === 'store' ? 'O anúncio não fala em versão de BIOS: pergunte ao vendedor. ' : ''
  const source = board.source === 'manufacturer' ? 'Lista do fabricante' : 'Anúncio da loja'
  return `
          <li>
            <span class="type">${escapeHtml(board.memory)}</span>
            <span class="name"><a href="/catalogo/${encodeURIComponent(board.id)}">${name}</a><span class="note">${bios}<a href="${escapeHtml(board.sourceUrl)}" target="_blank" rel="noopener">${source}<span class="sr-only"> da ${name} (abre em nova aba)</span></a></span></span>
            ${priceCell(board, apiBase)}
            ${shopButtons('motherboard', board.name, { ...board, apiBase })}
          </li>`
}

function boardsBody(cpu: CpuGuide, apiBase: string): string {
  const name = escapeHtml(cpu.name)
  const observed = oldest(cpu.boards.map((board) => board.observedAt))
  const memories = [...new Set(cpu.boards.map((board) => board.memory))].join(' ou ')
  return `
      <p>${escapeHtml(boardsIntro(cpu))} Caber no soquete, o encaixe do processador na placa, não basta: a placa-mãe precisa conhecer o processador, então conferimos cada uma na lista do fabricante ou no anúncio.</p>
      <section class="sheet" aria-label="Placas-mãe que servem">
        <h2>Placas-mãe para ${name}</h2>
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${cpu.boards.map((board) => boardItem(board, apiBase)).join('')}
        </ul>
        <p class="date">Preços vistos a partir de <time datetime="${observed}">${dateBR(observed)}</time>. Podem ter mudado, sujeitos à disponibilidade de estoque.</p>
        <p><a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(cpu.id)}">Montar um PC com ele</a></p>
      </section>
      <h2>O que mais vai com ele</h2>
      <ul>
        <li>Memória ${escapeHtml(memories)}, que é a que estas placas aceitam.</li>
        <li>${cpu.boxedCooler ? `O cooler ${escapeHtml(cpu.boxedCooler)} vem na caixa, segundo o anúncio.` : 'Um cooler à parte: os anúncios que acompanhamos não incluem um.'}</li>
        <li>${cpu.integratedGraphics ? 'Placa de vídeo só se quiser jogos mais pesados: ele tem vídeo integrado.' : 'Uma placa de vídeo: ele não tem vídeo integrado, e sem ela o PC não mostra imagem.'}</li>
      </ul>${cpu.rejected.length > 0 ? `
      <h2>Mesmo soquete, mas não recomendamos</h2>
      <ul>${cpu.rejected.map((board) => `
        <li><a href="/catalogo/${encodeURIComponent(board.id)}">${escapeHtml(board.name)}</a>: ${escapeHtml(checkText(board.code, board.reason))}</li>`).join('')}
      </ul>` : ''}`
}

function boardsIntro({ boards }: CpuGuide): string {
  const cheapest = boards[0]
  if (!cheapest) throw new Error('processador sem placa-mãe confirmada')
  const count = COUNT_WORDS[boards.length] ?? String(boards.length)
  return boards.length === 1
    ? `Uma placa-mãe do nosso catálogo serve: a ${cheapest.name}, por ${formatBRL(cheapest.priceCents)}.`
    : `${count} placas-mãe do nosso catálogo servem. A mais barata é a ${cheapest.name}, por ${formatBRL(cheapest.priceCents)}.`
}

/** "Que placa-mãe serve no Ryzen 5 5500?", respondida só com o que o motor confirma. */
export function boardPages(data: GuidesData): SearchPage[] {
  return data.cpus.map((cpu) => ({
    slug: `placa-mae-para-${cpu.name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`,
    group: 'Placa-mãe certa',
    label: `Placa-mãe para ${cpu.name}`,
    title: `Que placa-mãe serve no ${cpu.name}?`,
    heading: `Que placa-mãe serve no ${cpu.name}?`,
    description: `${boardsIntro(cpu)} ${seenSince(cpu.boards.map((board) => board.observedAt))} Conferimos cada uma na lista do fabricante ou no anúncio, com a BIOS que ela precisa.`,
    updatedAt: newest(cpu.boards.map((board) => board.observedAt)),
    parts: [cpu.id, ...cpu.boards.map((board) => board.id)],
    body: (apiBase) => boardsBody(cpu, apiBase),
  }))
}

/** Todas as páginas de busca: uma por orçamento, a de montagem, uma por par de peças e uma por processador. */
export function searchPages(data: GuidesData): SearchPage[] {
  const budgets = guidePages(data).map((page): SearchPage => ({
    slug: page.slug,
    group: 'PC por valor',
    label: page.label,
    title: page.title,
    heading: page.title.replace(/^PC gamer/, 'PC'),
    description: page.description,
    updatedAt: newest(purchasesOf(page.build).map((part) => part.observedAt)),
    parts: componentsOf(page.build).map((part) => part.id),
    list: componentsOf(page.build),
    body: (apiBase) => `
      <p>${escapeHtml(page.intro)}</p>${buildSection(page, apiBase)}`,
  }))
  const market = marketPages(data)
  return [...budgets, ...market, assemblyPage, ...readyMadePages(data), accessoriesPage, fpsPage(data.parts), ...comparisonPages(data), ...boardPages(data)]
}

export function guidePages(data: GuidesData): GuidePage[] {
  return data.budgets.map(({ budgetCents, build, tool }) => {
    const budget = reais(budgetCents)
    const risk = (build.kit?.risks.length ?? 0) > 0
    return {
      slug: `pc-ate-${budgetCents / 100}-reais`,
      label: `PC até ${budget}`,
      // Quem procura diz "PC gamer", e só chamamos assim o que leva placa de vídeo.
      title: `PC ${hasCard(build) ? 'gamer ' : ''}até ${budget}: ${searchedParts(build)}`,
      description: `${mainParts(build)}, ${build.ramGb} GB de RAM e SSD de ${build.storageGb} GB por ${formatBRL(build.totalCents)}. ${seenSince(purchasesOf(build).map((part) => part.observedAt))} ${risk ? 'Tem risco: veja antes de comprar.' : 'Com o link de cada loja.'}`,
      intro: `Com preços ${seenText(build)}, este é o melhor PC até ${budget} que encontramos, pela nossa nota. Todas as peças estavam em estoque quando vimos.${risk ? ' Nesse valor, só cabe um kit que sai barato porque tem risco. Leia antes de comprar.' : ''}`,
      build,
      tool,
      budgetCents,
    }
  })
}

export function partItem(part: GuidePart, apiBase: string): string {
  const name = escapeHtml(part.name)
  return `
          <li>
            <span class="type">${escapeHtml(TYPE_LABELS[part.type] ?? part.type)}</span>
            <span class="name"><a href="/catalogo/${encodeURIComponent(part.id)}">${name}</a></span>
            ${priceCell(part, apiBase)}
            ${shopButtons(part.type as ComponentType, part.name, { ...part, apiBase })}
          </li>`
}

/** O kit ocupa uma linha com preço, e as outras peças dele dizem que vêm junto. */
function kitItems(kit: GuideKit, apiBase: string): string {
  const [lead, ...rest] = kit.parts
  if (!lead) throw new Error('kit sem peças')
  const link = ({ id, name }: { id: string; name: string }) => `<a href="/catalogo/${encodeURIComponent(id)}">${escapeHtml(name)}</a>`
  const type = (part: { type: string }) => `<span class="type">${escapeHtml(TYPE_LABELS[part.type] ?? part.type)}</span>`
  const query = `Kit ${kit.parts.filter((part) => part.type !== 'cooler').map((part) => part.name).join(' ')}`
  return `
          <li>
            ${type(lead)}
            <span class="name">${link(lead)}<span class="note">Kit num anúncio só: ${escapeHtml(kit.name)}</span></span>
            ${priceCell(kit, apiBase)}
            ${searchButtons(query, kit.name)}
          </li>${rest.map((part) => `
          <li>
            ${type(part)}
            <span class="name">${link(part)}</span>
            <span class="price">Vem no kit</span>
          </li>`).join('')}`
}

/** O risco vem antes da lista: quem chega do Google lê primeiro o que pode dar errado. */
function riskBox(kit: GuideKit | null): string {
  if (!kit || kit.risks.length === 0) return ''
  return `
        <div class="notice">
          <h3>Tem risco${kit.summary ? `: ${escapeHtml(kit.summary)}` : ''}</h3>
          <ul>${kit.risks.map((risk) => `<li>${escapeHtml(risk)}</li>`).join('')}</ul>
        </div>`
}

function boxedCoolerItem(name: string): string {
  return `
          <li>
            <span class="type">${TYPE_LABELS['cooler']}</span>
            <span class="name">${escapeHtml(name)}</span>
            <span class="price">Vem na caixa</span>
          </li>`
}

function buildSection(page: GuidePage, apiBase: string): string {
  const { build, budgetCents } = page
  const named = (type: string) => componentsOf(build).find((part) => part.type === type)?.name ?? ''
  const notices = [biosNotice({ min_bios: build.minBios, bios_unlisted: build.biosUnlisted }), pairNotice(build.parts.some((part) => part.pair)), lengthNotice(build.gpuLengthUnverified, named('gpu'), named('case')), driverNotice(build.driverSupport ?? undefined, named('gpu')), storageNotice(build.storageGb), ramNotice(build.ramGb, hasCard(build))].filter((notice) => notice !== null)
  const pix = purchasesOf(build).reduce((sum, part) => sum + (part.pixPriceCents ?? part.priceCents), 0)
  return `
      <section class="sheet" aria-label="A montagem">
        <h2>${escapeHtml(mainParts(build))}</h2>${riskBox(build.kit)}
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${build.kit ? kitItems(build.kit, apiBase) : ''}${build.parts.map((part) => partItem(part, apiBase)).join('')}${build.boxedCooler ? boxedCoolerItem(build.boxedCooler) : ''}
        </ul>${notices.map((notice) => `
        <p class="notice">${escapeHtml(notice)}</p>`).join('')}
        <p class="total"><span>Total</span> <strong>${formatBRL(build.totalCents)}</strong></p>${pix < build.totalCents ? `
        <p class="pix"><span>Pagando no PIX</span> <span>${formatBRL(pix)}</span></p>` : ''}
        <p class="date">Preços ${seenText(build, (iso) => `<time datetime="${iso}">${dateBR(iso)}</time>`)}. Podem ter mudado, sujeitos à disponibilidade de estoque.</p>
        <p><a class="cta" href="${escapeHtml(listPath(componentsOf(build).map((part) => part.id), [], budgetCents))}">Ver esta lista com os preços de agora</a></p>
        <p>${toolText(page)}</p>
      </section>
      <h2>Por que esta</h2>
      <p>${(build.kit?.risks.length ?? 0) > 0 ? 'As fichas não confirmam o que está no aviso de risco. O resto a gente conferiu. ' : ''}Conferimos o soquete (o encaixe do processador na placa), a lista de processadores da placa-mãe, tipo de memória, encaixe e altura do cooler, formato da placa-mãe no gabinete${hasCard(build) ? ' e interface da placa de vídeo' : ''} pelas fichas. A fonte tem ${build.psuWatts} W, e estimamos que o PC precise de ${build.requiredWatts} W, já com 30% de folga${build.gpuRecommendedPsuWatts !== null ? `, e o fabricante da placa de vídeo pede ${build.gpuRecommendedPsuWatts} W` : ''}. Entre os PCs que passam em tudo, este tem a melhor nota para jogos e uso geral, sem pagar caro por pouco ganho. A nota é uma avaliação nossa, não um teste.${hasCard(build) ? ' O tamanho da fonte a gente não confere: olhe na página da loja.' : ' Sem placa de vídeo, ele serve para estudo, trabalho e jogos leves, e dá para pôr uma depois.'}</p>
      <p>${hasCard(build) ? 'Quer comparar as placas antes? <a href="/melhor-placa-de-video-custo-beneficio">Veja o preço e a nota de cada uma</a>, ou <a href="/pc-gamer-barato">quanto sai o PC com cada placa</a>.' : 'Quer jogar? <a href="/pc-gamer-barato">Veja quanto custa o PC com placa de vídeo</a>. É para estudar ou trabalhar? <a href="/pc-para-trabalho-e-estudo">Há duas listas só para isso</a>.'}</p>
      <h2>O que não entra nesta conta</h2>
      <ul>${notIncluded({ storageGb: build.storageGb, purchases: purchasesOf(build) }).map((extra) => `
        <li><strong>${escapeHtml(extra.label)}:</strong> ${escapeHtml(extra.text)}</li>`).join('')}
      </ul>
      <p><a href="${ACCESSORIES_PAGE}">Veja o que olhar no monitor, no teclado e no Wi-Fi</a></p>`
}

const TYPE_ARTICLES: Record<string, string> = { cpu: 'do processador', motherboard: 'da placa-mãe', ram: 'da memória', storage: 'do SSD', gpu: 'da placa de vídeo', cooler: 'do cooler', case: 'do gabinete', psu: 'da fonte' }

/** O início: título e descrição são os do index.html. */
export const HOME = { path: '/', modules: ['pages/Home'] }

/** Data do preço mais novo de cada peça, contando os kits que a trazem. Peça sem preço nenhum fica de fora. */
export function priceDates(catalog: CatalogResponse): Map<string, string> {
  return new Map(catalog.components.flatMap((component): [string, string][] => {
    const kits = catalog.kits.filter((kit) => component.kit_ids.includes(kit.id))
    const dates = [component, ...kits].flatMap((owner) => owner.prices.map((price) => price.last_updated_iso8601))
    return dates.length > 0 ? [[component.id, newest(dates)]] : []
  }))
}

/** Com oferta à venda, o preço vem primeiro, sempre com a loja e a data. */
function partDescription(part: PartPage, component: ComponentOut | undefined): string {
  const model = `Modelo: ${part.fullName}.`
  if (!component || component.price_in_stock !== true || component.price_cents === null || component.price_store === null || component.price_updated_at === null) return `Preço e ficha ${TYPE_ARTICLES[part.type] ?? 'da peça'} ${part.name} em lojas brasileiras. ${model}`
  return `${part.name} por ${formatBRL(component.price_cents)} na ${component.price_store}, visto em ${dateBR(component.price_updated_at)}. Ficha, outras lojas e quais peças combinam. ${model}`
}

/** Páginas do app que ganham um HTML próprio no build, com as de cada peça. Com o catálogo, vão também as datas dos preços. */
export function appPages(data: GuidesData, catalog?: CatalogResponse): AppPage[] {
  const dates = catalog ? priceDates(catalog) : new Map<string, string>()
  const offers = new Map(catalog?.components.map((component) => [component.id, component]))
  const lists = dates.size > 0 ? { updatedAt: newest([...dates.values()]) } : {}
  return [
    ...APP_PAGES.map((page) => (page.path === '/catalogo' || page.path === '/montar/pecas' ? { ...page, ...lists } : page)),
    ...data.parts.map((part) => ({
      path: `/catalogo/${part.id}`,
      modules: ['app/layouts/BuildLayout', 'pages/ComponentDetail'],
      trail: [['Catálogo', '/catalogo'], [CATEGORY_PLURAL[part.type as ComponentType], `/catalogo?tipo=${part.type}`], [part.name, `/catalogo/${part.id}`]] satisfies Crumb[],
      ...(dates.has(part.id) ? { updatedAt: dates.get(part.id) } : {}),
      title: `${queryFor(part.type as ComponentType, part.name)}: preço e ficha`,
      description: partDescription(part, offers.get(part.id)),
    })),
  ]
}

/** Troca título, descrição e endereço do index.html já gerado; o resto da página é o mesmo app. */
export function renderAppPage(indexHtml: string, page: AppPage, siteUrl: string): string {
  const title = escapeHtml(`${page.title} · Montaê`)
  const description = escapeHtml(page.description)
  const url = `${siteUrl}${page.canonical ?? page.path}`
  const replace = (html: string, pattern: RegExp, value: string) => {
    if (!pattern.test(html)) throw new Error(`index.html sem ${pattern}`)
    return html.replace(pattern, () => value)
  }
  let html = replace(indexHtml, /<title>[^<]*<\/title>/, `<title>${title}</title>`)
  html = replace(html, /<link rel="canonical" href="[^"]*" \/>/, page.canonical === null ? '<meta name="robots" content="noindex" />' : `<link rel="canonical" href="${url}" />\n    <meta property="og:url" content="${url}" />`)
  html = replace(html, /<meta name="description" content="[^"]*" \/>/, `<meta name="description" content="${description}" />`)
  html = replace(html, /<meta property="og:title" content="[^"]*" \/>/, `<meta property="og:title" content="${title}" />`)
  return replace(html, /<meta property="og:description" content="[^"]*" \/>/, `<meta property="og:description" content="${description}" />`)
}

/** JSON-LD é dado, não script: a CSP `default-src 'self'` não o bloqueia. `<` escapado não fecha a tag. */
function jsonLd(data: Record<string, unknown>): string {
  return `<script type="application/ld+json">${JSON.stringify({ '@context': 'https://schema.org', ...data }).replaceAll('<', '\\u003c')}</script>`
}

function breadcrumbLd(trail: readonly Crumb[], siteUrl: string): string {
  return jsonLd({ '@type': 'BreadcrumbList', itemListElement: trail.map(([name, path], index) => ({ '@type': 'ListItem', position: index + 1, name, item: `${siteUrl}${path}` })) })
}

function siteLd(siteUrl: string): string {
  const id = `${siteUrl}/#montae`
  return jsonLd({
    '@graph': [
      { '@type': 'WebSite', '@id': `${siteUrl}/#site`, name: 'Montaê', url: `${siteUrl}/`, inLanguage: 'pt-BR', publisher: { '@id': id } },
      { '@type': 'Organization', '@id': id, name: 'Montaê', url: `${siteUrl}/`, logo: `${siteUrl}/apple-touch-icon.png` },
    ],
  })
}

/** O que o build tirou de uma página do React: o HTML e os arquivos que ela carrega. */
export interface PageContent {
  html: string
  css: string[]
  scripts: string[]
}

/**
 * Põe em `#root` a página já desenhada, com o CSS dela para não aparecer sem estilo. O React troca esse conteúdo quando
 * carrega (`src/main.tsx`), e `data-path` diz em que endereço ele vale.
 *
 * Peça não leva `Product`: o Google exige oferta ou avaliação e mostraria o preço na busca sem a data em que o vimos.
 */
export function withContent(html: string, { path, trail }: Pick<AppPage, 'path' | 'trail'>, content: PageContent, siteUrl: string): string {
  const root = '<div id="root"></div>'
  if (!html.includes(root)) throw new Error(`index.html sem ${root}`)
  const head = [
    ...content.css.map((href) => `<link rel="stylesheet" crossorigin href="${href}">`),
    ...content.scripts.map((href) => `<link rel="modulepreload" crossorigin href="${href}">`),
    ...(path === '/' ? [siteLd(siteUrl)] : []),
    ...(trail ? [breadcrumbLd(trail, siteUrl)] : []),
  ]
  return html
    .replace('</head>', () => `${head.map((tag) => `  ${tag}\n  `).join('')}</head>`)
    .replace(root, () => `<div id="root" data-path="${escapeHtml(path)}">${content.html}</div>`)
}

function guideLinks(all: SearchPage[]): string {
  return GUIDE_GROUPS.map((group) => [group, all.filter((page) => page.group === group)] as const)
    .filter(([, pages]) => pages.length > 0)
    .map(([group, pages]) => `<h3>${escapeHtml(group)}</h3>
        <p>${pages.map((page) => `<a href="/${page.slug}">${escapeHtml(page.label)}</a>`).join('\n        ')}</p>`)
    .join('\n        ')
}

/**
 * Página do status 404. Com JavaScript, é o próprio app, que mostra a tela `NotFound`; o texto abaixo fica em `<noscript>`
 * para não piscar antes dela. Sem JavaScript, o texto aparece com o estilo dos guias.
 */
export function renderNotFound(indexHtml: string, all: SearchPage[], { siteUrl, cssHref }: Pick<GuideOptions, 'siteUrl' | 'cssHref'>): string {
  const page: AppPage = { path: '/404', title: 'Página não encontrada', description: 'Esta página não existe no Montaê. Monte um PC pelo seu valor, veja as peças ou leia um guia.', canonical: null }
  return renderAppPage(indexHtml, page, siteUrl)
    .replace('</head>', () => `  <noscript><link rel="stylesheet" href="${cssHref}" /></noscript>
  </head>`)
    .replace('<div id="root"></div>', (root) => `${root}
    <noscript>
    <header>
      <a class="brand" href="/">Montaê</a>
    </header>
    <main>
      <h1>Esta página não existe</h1>
      <p>O endereço pode estar incompleto, ou a página ou a peça saiu do site.</p>
      <p class="actions"><a class="cta" href="/montar/orcamento">Montar pelo meu valor</a> <a class="cta" href="/catalogo">Ver peças e preços</a></p>
      <h2>Guias</h2>
      <nav aria-label="Guias">
        ${guideLinks(all)}
      </nav>
    </main>
    </noscript>`)
}

interface StaticPage {
  path: string
  title: string
  description: string
  type: 'article' | 'website'
  trail: Crumb[]
  main: string
  extraLd?: Record<string, unknown>[]
}

/** Só no site separado da API: acorda o servidor enquanto a pessoa lê, para o botão da loja não esperar um minuto. */
export const WAKE_SCRIPT = 'acordar.js'

export function renderWakeScript(apiBase: string): string {
  return `fetch(${JSON.stringify(`${apiBase.replace(/\/+$/, '')}/health`)}).catch(() => {})\n`
}

/** Página inteira sem o app: guias e o índice deles. */
function staticPage({ path, title, description, type, trail, main, extraLd = [] }: StaticPage, { siteUrl, cssHref, fontHref, apiBase, countUrl = null }: GuideOptions): string {
  const url = `${siteUrl}${path}`
  return `<!doctype html>
<html lang="pt-BR">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta name="color-scheme" content="dark" />
    <meta name="theme-color" content="#0F1115" />
    <title>${escapeHtml(title)} · Montaê</title>
    <meta name="description" content="${escapeHtml(description)}" />
    <link rel="canonical" href="${url}" />
    <meta property="og:type" content="${type}" />
    <meta property="og:site_name" content="Montaê" />
    <meta property="og:locale" content="pt_BR" />
    <meta property="og:title" content="${escapeHtml(title)}" />
    <meta property="og:description" content="${escapeHtml(description)}" />
    <meta property="og:url" content="${url}" />
    <meta property="og:image" content="${siteUrl}/og.png" />
    <meta name="twitter:card" content="summary_large_image" />
    <link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png" />
${fontHref ? `    <link rel="preload" href="${fontHref}" as="font" type="font/woff2" crossorigin />
` : ''}    <link rel="stylesheet" href="${cssHref}" />
    ${breadcrumbLd(trail, siteUrl)}${extraLd.map((data) => `
    ${jsonLd(data)}`).join('')}${apiBase ? `
    <script src="/${WAKE_SCRIPT}" async></script>` : ''}
  </head>
  <body>
    <header>
      <a class="brand" href="/">Montaê</a>
      <a href="/montar/orcamento">Montar pelo meu valor</a>
    </header>
    <main>${main}
    </main>
    <footer>
      <p>${escapeHtml(AFFILIATE_DISCLOSURE)}</p>
      <p><a href="/guias">Todos os guias</a> &nbsp; <a href="/catalogo">Peças e preços</a> &nbsp; <a href="/como-funciona">Como funciona</a> &nbsp; <a href="/afiliados">Aviso de afiliados</a> &nbsp; <a href="/termos">Termos de uso</a> &nbsp; <a href="/privacidade">Privacidade</a></p>${countUrl === null ? '' : `
      <img src="${escapeHtml(hitUrl(countUrl, { path }))}" alt="" width="1" height="1" referrerpolicy="no-referrer" />`}
    </footer>
  </body>
</html>
`
}

export function renderGuide(page: SearchPage, all: SearchPage[], options: GuideOptions): string {
  const path = `/${page.slug}`
  const { siteUrl } = options
  const updated = page.updatedAt
  return staticPage({
    // Sem `Product` nem `Offer`: o preço iria para a busca sem a data em que o vimos.
    extraLd: [
      { '@type': 'Article', headline: page.title, description: page.description, dateModified: updated, inLanguage: 'pt-BR', image: `${siteUrl}/og.png`, mainEntityOfPage: `${siteUrl}${path}`, author: { '@type': 'Organization', '@id': `${siteUrl}/#montae`, name: 'Montaê', url: `${siteUrl}/como-funciona` }, publisher: { '@id': `${siteUrl}/#montae` } },
      ...(page.list ? [{ '@type': 'ItemList', name: page.title, numberOfItems: page.list.length, itemListElement: page.list.map(({ id, name }, index) => ({ '@type': 'ListItem', position: index + 1, name, url: `${siteUrl}/catalogo/${encodeURIComponent(id)}` })) }] : []),
    ],
    path,
    title: page.title,
    description: page.description,
    type: 'article',
    trail: [['Início', '/'], ['Guias', GUIDE_INDEX.path], [page.label, path]],
    main: `
      <nav aria-label="Trilha"><a href="/">Início</a> <span aria-hidden="true">/</span> <a href="${GUIDE_INDEX.path}">Guias</a></nav>
      <h1>${keepTogether(escapeHtml(page.heading))}</h1>
      <p class="updated">Atualizado em <time datetime="${updated}">${dateBR(updated)}</time>. <a href="/como-funciona">Como a gente confere</a></p>${keepTogether(page.body(normalizeApiBase(options.apiBase)))}
      <h2>Outros guias</h2>
      <nav aria-label="Outros guias">
        ${guideLinks(all.filter((other) => other.slug !== page.slug))}
      </nav>`,
  }, options)
}

/** Fica fora de `searchPages`: não tem peça, preço nem grupo próprios. */
export const GUIDE_INDEX = {
  path: '/guias',
  title: 'Guias para montar seu PC',
  description: 'PCs prontos por valor, comparações entre peças, a placa-mãe certa para cada processador e como montar. Os preços levam a data em que foram vistos.',
}

const GROUP_INTROS: Record<(typeof GUIDE_GROUPS)[number], string> = {
  'PC por valor': 'Uma lista completa para cada valor, com o total e o link das lojas.',
  'Qual comprar': 'Pronto ou por peças, o que falta além delas, e duas peças lado a lado com o preço do PC inteiro.',
  'Placa-mãe certa': 'As placas-mãe que aceitam cada processador, com a fonte de cada confirmação.',
  'Depois da compra': 'O passo a passo para montar em casa.',
}

/** Lista todos os guias com a descrição de cada um, que é a mesma da página dele. */
export function renderGuideIndex(all: SearchPage[], options: GuideOptions): string {
  const groups = GUIDE_GROUPS.map((group) => [group, all.filter((page) => page.group === group)] as const).filter(([, pages]) => pages.length > 0)
  return staticPage({
    ...GUIDE_INDEX,
    type: 'website',
    trail: [['Início', '/'], ['Guias', GUIDE_INDEX.path]],
    main: `
      <nav aria-label="Trilha"><a href="/">Início</a></nav>
      <h1>${GUIDE_INDEX.title}</h1>
      <p>Tem um valor em mente que não está aqui? <a href="/montar/orcamento">Monte com o seu valor</a>.</p>${groups.map(([group, pages]) => `
      <h2>${escapeHtml(group)}</h2>
      <p>${escapeHtml(GROUP_INTROS[group])}</p>
      <ul class="guides">${pages.map((page) => `
        <li><a href="/${page.slug}">${keepTogether(escapeHtml(page.title))}</a><span>${keepTogether(escapeHtml(page.description))}</span></li>`).join('')}
      </ul>`).join('')}`,
  }, options)
}

/** `lastmod` é a data do preço mais novo da página, nunca a do build. Página sem preço fica sem ela. */
export function renderSitemap(pages: SearchPage[], apps: AppPage[], siteUrl: string): string {
  const entries = [
    { path: '/' },
    ...apps,
    { path: GUIDE_INDEX.path, updatedAt: newest(pages.map((page) => page.updatedAt)) },
    ...pages.map((page) => ({ path: `/${page.slug}`, updatedAt: page.updatedAt })),
  ] satisfies Pick<AppPage, 'path' | 'updatedAt'>[]
  const urls = entries.map(({ path, updatedAt }: Pick<AppPage, 'path' | 'updatedAt'>) => `  <url><loc>${siteUrl}${path}</loc>${updatedAt ? `<lastmod>${updatedAt}</lastmod>` : ''}</url>`)
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join('\n')}\n</urlset>\n`
}

/**
 * `/r/` conta cliques e sai do site; `/api/` não é conteúdo. A exceção é o catálogo: o Google abre as páginas com
 * JavaScript, e sem essa resposta ele leria um aviso de erro no lugar da peça.
 */
export function renderRobots(siteUrl: string): string {
  return `User-agent: *\nDisallow: /r/\nDisallow: /api/\nAllow: /api/v1/catalog/\n\nSitemap: ${siteUrl}/sitemap.xml\n`
}
