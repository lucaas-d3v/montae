import { BUILD_STATUSES, type BuildStatus, type ComponentOut, type ComponentType, type Platform } from '../../api/dto'
import { PLATFORM_LABELS, specValue } from '../../lib/labels'
import { comparablePriceCents, componentPrice } from './price'

/**
 * Busca, filtros e ordenação do catálogo, sempre client-side e somente sobre campos presentes nos
 * objetos. Filtro é recorte de texto: nenhum filtro afirma compatibilidade entre peças.
 */

export function normalizeText(value: string | null | undefined): string {
  if (!value) return ''
  return value
    .toLowerCase()
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
}

export interface Facet {
  /** Nome do parâmetro na URL. */
  param: string
  label: string
  values: (component: ComponentOut) => string[]
  format?: (value: string) => string
  numeric?: boolean
}

function spec(key: string, options: { split?: boolean } = {}) {
  return (component: ComponentOut): string[] => {
    const value = component.specs[key]
    if (!value) return []
    if (!options.split) return [value]
    return value
      .split(/[,/;]/)
      .map((part) => part.trim())
      .filter(Boolean)
  }
}

const brand: Facet = {
  param: 'marca',
  label: 'Marca',
  values: (component) => (component.brand ? [component.brand] : []),
}

const socket: Facet = {
  param: 'socket',
  label: 'Socket',
  values: (component) => (component.socket ? [component.socket] : []),
}

const platform: Facet = {
  param: 'plataforma',
  label: 'Plataforma',
  values: (component) => [component.platform],
  format: (value) => PLATFORM_LABELS[value as Platform] ?? value,
}

const unitFormat = (key: string) => (value: string) => specValue(key, value)

const memoryType: Facet = { param: 'memoria', label: 'Tipo de memória', values: spec('ram_type') }
const supportedMemory: Facet = { param: 'memoria', label: 'Memória suportada', values: spec('memory_types', { split: true }) }
const formFactor: Facet = { param: 'formato', label: 'Formato', values: spec('form_factor', { split: true }) }
const capacity: Facet = { param: 'capacidade', label: 'Capacidade', values: spec('capacity_gb'), format: unitFormat('capacity_gb'), numeric: true }
const cores: Facet = { param: 'nucleos', label: 'Núcleos', values: spec('cores'), numeric: true }
const chipset: Facet = { param: 'chipset', label: 'Chipset', values: spec('chipset') }
const speed: Facet = { param: 'frequencia', label: 'Frequência', values: spec('speed_mhz'), format: unitFormat('speed_mhz'), numeric: true }
const ecc: Facet = { param: 'ecc', label: 'ECC', values: spec('ecc_type'), format: (value) => specValue('ecc_type', value) }
const storageInterface: Facet = { param: 'interface', label: 'Interface', values: spec('interface') }
const vram: Facet = { param: 'vram', label: 'Memória de vídeo', values: spec('memory_gb'), format: unitFormat('memory_gb'), numeric: true }
const wattage: Facet = { param: 'potencia', label: 'Potência', values: spec('wattage'), format: unitFormat('wattage'), numeric: true }
const efficiency: Facet = { param: 'eficiencia', label: 'Eficiência', values: spec('efficiency') }

/** Como cada situação aparece na URL e no filtro. */
const STATUS_FILTER: Record<BuildStatus, { value: string; label: string }> = {
  ready: { value: 'prontas', label: 'Entram num PC conferido' },
  kit_only: { value: 'kit', label: 'Só em kit' },
  unconfirmed: { value: 'sem-confirmacao', label: 'Sem PC confirmado' },
  unavailable: { value: 'sem-oferta', label: 'Sem oferta agora' },
}
export const STATUS_PARAM = 'situacao'
export const READY_FILTER = STATUS_FILTER.ready.value

const buildStatus: Facet = {
  param: STATUS_PARAM,
  label: 'Situação',
  values: (component) => (component.build_status ? [STATUS_FILTER[component.build_status].value] : []),
  format: (value) => Object.values(STATUS_FILTER).find((status) => status.value === value)?.label ?? value,
}

export type CatalogCategory = ComponentType | 'all'

export const FACETS: Record<CatalogCategory, readonly Facet[]> = {
  all: [brand, buildStatus],
  cpu: [socket, platform, cores, supportedMemory, brand, buildStatus],
  motherboard: [socket, platform, chipset, memoryType, formFactor, brand, buildStatus],
  ram: [memoryType, capacity, speed, ecc, brand, buildStatus],
  storage: [storageInterface, capacity, formFactor, brand, buildStatus],
  gpu: [vram, storageInterface, brand, buildStatus],
  cooler: [brand, buildStatus],
  case: [formFactor, brand, buildStatus],
  psu: [wattage, efficiency, brand, buildStatus],
  other: [brand, buildStatus],
}

export interface FacetOption {
  value: string
  label: string
  count: number
}

export function facetOptions(components: readonly ComponentOut[], facet: Facet): FacetOption[] {
  const options = new Map<string, FacetOption>()
  for (const component of components) {
    const seen = new Set<string>()
    for (const value of facet.values(component)) {
      const key = normalizeText(value)
      if (!key || seen.has(key)) continue
      seen.add(key)
      const existing = options.get(key)
      if (existing) existing.count += 1
      else options.set(key, { value, label: facet.format ? facet.format(value) : value, count: 1 })
    }
  }
  const sorted = [...options.values()]
  if (facet.numeric) sorted.sort((a, b) => Number.parseFloat(a.value) - Number.parseFloat(b.value))
  else sorted.sort((a, b) => a.label.localeCompare(b.label, 'pt-BR'))
  return sorted
}

export type PriceFilter = 'com' | 'sem' | ''
export const SORT_OPTIONS = ['', 'nome', 'preco_asc', 'preco_desc'] as const
export type SortOption = (typeof SORT_OPTIONS)[number]

export const SORT_LABELS: Record<SortOption, string> = {
  '': 'Conferidas e mais baratas',
  nome: 'Nome (A–Z)',
  preco_asc: 'Preço crescente',
  preco_desc: 'Preço decrescente',
}

export interface CatalogQuery {
  category: CatalogCategory
  search: string
  facets: Readonly<Record<string, string>>
  price: PriceFilter
  sort: SortOption
}

export function matchesSearch(component: ComponentOut, search: string): boolean {
  const query = normalizeText(search)
  if (!query) return true
  const haystack = [component.name, component.brand, component.id, component.platform, component.socket, component.notes, ...Object.values(component.specs)]
    .map(normalizeText)
    .join(' ')
  return query.split(' ').every((term) => haystack.includes(term))
}

function matchesFacets(component: ComponentOut, query: CatalogQuery): boolean {
  for (const facet of FACETS[query.category]) {
    const selected = query.facets[facet.param]
    if (!selected) continue
    const wanted = normalizeText(selected)
    if (!facet.values(component).some((value) => normalizeText(value) === wanted)) return false
  }
  return true
}

function matchesPrice(component: ComponentOut, price: PriceFilter): boolean {
  if (price === 'com') return componentPrice(component) !== null
  if (price === 'sem') return componentPrice(component) === null
  return true
}

/** Quanto a peça ajuda quem vai montar hoje, pelo que a API diz. Sem essa informação, por último. */
function usefulness({ build_status: status }: ComponentOut): number {
  return status === null ? BUILD_STATUSES.length : BUILD_STATUSES.indexOf(status)
}

/**
 * A ordem padrão começa pelo que dá para montar hoje e segue com só em kit, sem confirmação e sem oferta, cada grupo
 * do mais barato ao mais caro. Sem preço fica sempre depois dos preços conhecidos, nos dois sentidos, em ordem de nome.
 */
export function sortComponents(components: readonly ComponentOut[], sort: SortOption): ComponentOut[] {
  const byName = (a: ComponentOut, b: ComponentOut) => a.name.localeCompare(b.name, 'pt-BR', { numeric: true })
  const list = [...components]
  if (sort === 'nome') return list.sort(byName)
  const direction = sort === 'preco_desc' ? -1 : 1
  const byPrice = (a: ComponentOut, b: ComponentOut) => {
    const priceA = comparablePriceCents(a)
    const priceB = comparablePriceCents(b)
    if (priceA === null && priceB === null) return byName(a, b)
    if (priceA === null) return 1
    if (priceB === null) return -1
    return (priceA - priceB) * direction || byName(a, b)
  }
  return list.sort(sort === '' ? (a, b) => usefulness(a) - usefulness(b) || byPrice(a, b) : byPrice)
}

export function applyCatalogQuery(components: readonly ComponentOut[], query: CatalogQuery): ComponentOut[] {
  const filtered = components.filter(
    (component) =>
      (query.category === 'all' || component.component_type === query.category) &&
      matchesSearch(component, query.search) &&
      matchesFacets(component, query) &&
      matchesPrice(component, query.price),
  )
  return sortComponents(filtered, query.sort)
}

/** Lê o estado da URL, ignorando parâmetros de outra categoria e valores desconhecidos. */
export function readCatalogQuery(params: URLSearchParams, allowed: readonly CatalogCategory[]): CatalogQuery {
  const rawCategory = params.get('tipo')
  const category = allowed.find((item) => item === rawCategory) ?? allowed[0] ?? 'all'
  const facets: Record<string, string> = {}
  for (const facet of FACETS[category]) {
    const value = params.get(facet.param)
    if (value) facets[facet.param] = value
  }
  const rawPrice = params.get('preco')
  const rawSort = params.get('ordem') ?? ''
  return {
    category,
    search: params.get('q') ?? '',
    facets,
    price: rawPrice === 'com' || rawPrice === 'sem' ? rawPrice : '',
    sort: SORT_OPTIONS.find((option) => option === rawSort) ?? '',
  }
}

/** Quantos filtros (fora a categoria e a ordenação) estão ativos. */
export function activeFilterCount(query: CatalogQuery): number {
  return Object.keys(query.facets).length + (query.price ? 1 : 0) + (query.search.trim() ? 1 : 0)
}

/** Parâmetros que os filtros usam, para limpá-los ao trocar de categoria. */
export const FILTER_PARAMS: readonly string[] = [...new Set(Object.values(FACETS).flatMap((list) => list.map((facet) => facet.param)))]
