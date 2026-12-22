import type { BuildConfigOut, ComponentOut, ComponentType, NextUpgradeOut, PickKind } from '../../api/dto'
import { CATEGORY_LABELS, inSentence } from '../../lib/labels'
import type { Slot } from '../../lib/ids'
import { formatBRL } from '../../lib/money'
import { biosNotice, lengthNotice, pairNotice } from '../../lib/notices'
import { componentPrice } from '../catalog/price'
import { boxedCoolerName, configSlotRows } from './configHelpers'

export const PICK_LABELS: Record<PickKind, string> = {
  cheapest: 'Mais barato',
  balanced: 'Equilibrado',
  best: 'Melhor',
}

export function wholeReais(cents: number): string {
  return formatBRL(cents).replace(/,00$/, '')
}

export function pickTitle(kind: PickKind, budgetCents: number): string {
  if (kind === 'cheapest') return 'O PC mais barato'
  if (kind === 'balanced') return 'O PC equilibrado'
  return `O melhor PC até ${wholeReais(budgetCents)}`
}

export interface SheetRow {
  id: string
  slot: Slot
  category: string
  name: string
  /** Oferta que o motor somou; `null` enquanto o catálogo não carrega. */
  entry: ComponentOut | null
  cents: number | null
  /** A pessoa já tem esta peça: sem preço nem loja na folha. */
  owned: boolean
  /** Vem na caixa do processador: sem página, preço nem loja próprios. */
  boxed: boolean
}

export function sheetRows(config: BuildConfigOut, catalogById: ReadonlyMap<string, ComponentOut>): SheetRow[] {
  const owned = new Set(config.owned_component_ids)
  const boxed = boxedCoolerName(config)
  return configSlotRows(config).flatMap((row): SheetRow[] => {
    if (row.slot === 'cooler' && boxed !== null) {
      return [{ id: 'cooler-da-caixa', slot: row.slot, category: CATEGORY_LABELS.cooler, name: boxed, entry: null, cents: null, owned: false, boxed: true }]
    }
    return row.components.map((component) => {
      const entry = catalogById.get(component.id) ?? null
      const isOwned = owned.has(component.id)
      const price = entry && !isOwned ? componentPrice(entry) : null
      return {
        id: component.id,
        slot: row.slot,
        category: CATEGORY_LABELS[row.slot],
        name: component.short_name,
        entry,
        cents: price?.currency === 'BRL' ? price.cents : null,
        owned: isOwned,
        boxed: false,
      }
    })
  })
}

export interface PixTotal {
  cents: number
  /** As mesmas ofertas, pelo preço normal. */
  cardCents: number
  /** Categorias em que a loja não informa valor no PIX e o preço normal foi usado. */
  withoutPix: string[]
}

/** Soma informativa: PIX onde a loja informa, preço normal no resto. Não entra em nenhuma decisão. */
export function pixTotal(rows: readonly SheetRow[]): PixTotal | null {
  let cents = 0
  let cardCents = 0
  let hasPix = false
  const withoutPix: string[] = []
  for (const row of rows) {
    if (row.owned || row.boxed) continue
    if (row.cents === null) return null
    const pix = row.entry?.pix_price_cents ?? null
    if (pix === null) withoutPix.push(inSentence(row.category))
    else hasPix = true
    // No modo PIX, `row.cents` já é o preço no PIX: o normal vem da própria oferta.
    const card = row.entry?.prices.find((offer) => offer.id === row.entry?.price_id)?.price_cents ?? row.cents
    cents += pix ?? card
    cardCents += card
  }
  return hasPix ? { cents, cardCents, withoutPix } : null
}

function capacity(components: readonly ComponentOut[]): string | null {
  const value = components[0]?.specs['capacity_gb']
  return value ? `${value} GB` : null
}

/** Com quem a pessoa vai comprar. `null` enquanto o catálogo não carrega ou se não falta comprar nada. */
export function sellersText(rows: readonly SheetRow[]): string | null {
  const offers = rows.flatMap((row) => (row.owned || row.boxed ? [] : [row.entry?.prices.find((offer) => offer.id === row.entry?.price_id) ?? null]))
  if (offers.length === 0 || offers.includes(null)) return null
  const partners = offers.filter((offer) => offer?.sold_by === 'partner').length
  const unknown = offers.filter((offer) => offer?.sold_by === null).length
  if (partners + unknown === 0) return offers.length === 1 ? 'A peça é vendida pela própria loja.' : 'Todas as peças são vendidas pela própria loja.'
  const total = offers.length
  return [
    partners > 0 ? `${partners} de ${total} ${total === 1 ? 'peça é vendida' : 'peças são vendidas'} por parceiros dentro da loja: olhe a avaliação do vendedor antes de pagar.` : null,
    unknown > 0 ? `Em ${unknown} de ${total}, não deu para saber quem vende.` : null,
  ].filter((text) => text !== null).join(' ')
}

/** Só SSD novo conta: o que a pessoa já tem, ela conhece. */
export function storageGb(config: BuildConfigOut): number | null {
  const owned = new Set(config.owned_component_ids)
  const value = Number(config.storage.find((component) => !owned.has(component.id))?.specs['capacity_gb'])
  return Number.isFinite(value) ? value : null
}

const AND_LIST = new Intl.ListFormat('pt-BR', { style: 'long', type: 'conjunction' })

/** O que o próximo passo compra: "16 GB de RAM" ou "RX 580 8 GB e Ryzen 5 5500", do que mais pesa ao que menos pesa. */
export function upgradeGains({ config, improved }: NextUpgradeOut): string {
  const names: Partial<Record<ComponentType, string | null>> = {
    gpu: config.gpu?.short_name ?? null,
    cpu: config.cpu.short_name,
    ram: `${capacity(config.ram)} de RAM`,
    storage: `SSD de ${capacity(config.storage)}`,
  }
  return AND_LIST.format((['gpu', 'cpu', 'ram', 'storage'] as const).flatMap((type) => (improved.includes(type) && names[type] ? [names[type]] : [])))
}

/** "Ryzen 5 5500, RX 580 8 GB, 16 GB de RAM e SSD de 500 GB". */
export function configSummary(config: BuildConfigOut): string {
  const ram = capacity(config.ram)
  const storage = capacity(config.storage)
  const parts = [config.cpu.short_name, config.gpu?.short_name ?? 'vídeo integrado', ram ? `${ram} de RAM` : null, storage ? `SSD de ${storage}` : null].filter((part): part is string => part !== null)
  return parts.length > 1 ? `${parts.slice(0, -1).join(', ')} e ${parts[parts.length - 1]}` : (parts[0] ?? '')
}

/** O que a pessoa precisa conferir antes de comprar esta montagem. */
export function configNotices(config: BuildConfigOut): string[] {
  const owned = new Set(config.owned_component_ids)
  return [
    biosNotice(config.cpu_support, owned.has(config.motherboard.id)),
    pairNotice(config.ram.some((component) => component.pair_of !== null), config.ram.every((component) => owned.has(component.id))),
    config.gpu ? lengthNotice(config.gpu_length_unverified, config.gpu.short_name, config.case.short_name, owned.has(config.gpu.id)) : null,
  ].filter((notice): notice is string => notice !== null)
}

/** Texto simples para colar em conversa. */
export function listText(title: string, rows: readonly SheetRow[], totalCents: number | null, url: string, notices: readonly string[] = [], payWithPix = false): string {
  const lines = rows.map((row) =>
    row.boxed
      ? `${row.category}: ${row.name}, vem na caixa do processador`
      : row.owned
      ? `${row.category}: ${row.name}, você já tem`
      : `${row.category}: ${row.name}${row.cents !== null ? `, ${formatBRL(row.cents)}${row.entry?.price_store ? ` na ${row.entry.price_store}` : ''}` : ''}`,
  )
  const totalLabel = `${rows.some((row) => row.owned) ? 'Falta comprar' : 'Total'}${payWithPix ? ' no PIX' : ''}`
  return [title, ...lines, totalCents !== null ? `${totalLabel}: ${formatBRL(totalCents)}` : null, ...notices, url].filter(Boolean).join('\n')
}
