import type { BuildConfigOut, ComponentOut, ComponentType, NextUpgradeOut, PixUpgradeOut, PickKind, PriceOut } from '../../api/dto'
import { CATEGORY_LABELS, inSentence } from '../../lib/labels'
import type { Slot } from '../../lib/ids'
import { formatBRL } from '../../lib/money'
import { biosNotice, driverNotice, lengthNotice, noCardNotice, pairNotice, pairingNotice, ramNotice, storageNotice } from '../../lib/notices'
import { comparablePriceCents, componentPrice, withOffer } from '../catalog/price'
import { boxedCoolerName, configSlotRows } from './configHelpers'

export const PICK_LABELS: Record<PickKind, string> = {
  cheapest: 'Mais em conta',
  balanced: 'Equilibrado',
  best: 'Melhor',
}

export function wholeReais(cents: number): string {
  return formatBRL(cents).replace(/,00$/, '')
}

export function pickTitle(kind: PickKind, budgetCents: number): string {
  if (kind === 'cheapest') return 'O PC mais em conta'
  if (kind === 'balanced') return 'O PC equilibrado'
  return `O melhor PC até ${wholeReais(budgetCents)}`
}

const AND_LIST = new Intl.ListFormat('pt-BR', { style: 'long', type: 'conjunction' })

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
  /** `lead` leva o preço e o link do kit inteiro; `part` vem junto com ela. `null` em peça avulsa. */
  kit: 'lead' | 'part' | null
  /** Quanto esta peça pesa ao ser trocada. Tirar uma do kit faz comprar as outras avulsas; `null` se alguma não é vendida assim. */
  swapCents: number | null
}

/** Peça sem compra própria: a pessoa já tem, vem na caixa ou vem no kit. */
function notBought(row: SheetRow): boolean {
  return row.owned || row.boxed || row.kit === 'part'
}

/** "processador, placa-mãe e cooler": o que vem no kit desta montagem. */
export function kitCategories(rows: readonly SheetRow[]): string {
  return AND_LIST.format(rows.filter((row) => row.kit !== null).map((row) => inSentence(row.category)))
}

/** O que procurar para achar o kit inteiro num anúncio. O cooler fica de fora: cada vendedor põe um. */
export function kitQuery(rows: readonly SheetRow[]): string {
  return `Kit ${rows.filter((row) => row.kit !== null && row.slot !== 'cooler').map((row) => row.name).join(' ')}`
}

export function sheetRows(config: BuildConfigOut, catalogById: ReadonlyMap<string, ComponentOut>, pix = false): SheetRow[] {
  const owned = new Set(config.owned_component_ids)
  const boxed = boxedCoolerName(config)
  const { kit } = config
  const kitSwapCents = (id: string): number | null => {
    if (!kit) return null
    let cents = (pix ? kit.offer.pix_price_cents : null) ?? kit.offer.price_cents
    for (const otherId of kit.component_ids) {
      if (otherId === id) continue
      const other = catalogById.get(otherId)
      const loose = other ? comparablePriceCents(other) : null
      if (loose === null) return null
      cents -= loose
    }
    return cents
  }
  return configSlotRows(config).flatMap((row): SheetRow[] => {
    if (row.slot === 'cooler' && boxed !== null) {
      return [{ id: 'cooler-da-caixa', slot: row.slot, category: CATEGORY_LABELS.cooler, name: boxed, entry: null, cents: null, owned: false, boxed: true, kit: null, swapCents: null }]
    }
    return row.components.map((component) => {
      const known = catalogById.get(component.id) ?? null
      const isOwned = owned.has(component.id)
      // O processador abre a lista, então é ele que leva o preço do kit.
      const inKit = kit?.component_ids.includes(component.id) ? (row.slot === 'cpu' ? 'lead' : 'part') : null
      const entry = kit && inKit === 'lead' && known ? { ...withOffer(known, kit.offer, pix), prices: [kit.offer] } : inKit === 'part' ? null : known
      const price = entry && !isOwned ? componentPrice(entry) : null
      const cents = price?.currency === 'BRL' ? price.cents : null
      return {
        id: component.id,
        slot: row.slot,
        category: CATEGORY_LABELS[row.slot],
        name: component.short_name,
        entry,
        cents,
        owned: isOwned,
        boxed: false,
        kit: inKit,
        swapCents: inKit ? kitSwapCents(component.id) : cents,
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
    if (notBought(row)) continue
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

/** A oferta de cada compra; o kit conta uma vez. `null` enquanto o catálogo não carrega ou se não falta comprar nada. */
export function purchases(rows: readonly SheetRow[]): PriceOut[] | null {
  const offers = rows.flatMap((row) => (notBought(row) ? [] : [row.entry?.prices.find((offer) => offer.id === row.entry?.price_id) ?? null]))
  const known = offers.filter((offer) => offer !== null)
  return known.length > 0 && known.length === offers.length ? known : null
}

/** Com quem a pessoa vai comprar. `null` enquanto o catálogo não carrega ou se não falta comprar nada. */
export function sellersText(rows: readonly SheetRow[]): string | null {
  const offers = purchases(rows)
  if (offers === null) return null
  const partners = offers.filter((offer) => offer.sold_by === 'partner').length
  const unknown = offers.filter((offer) => offer.sold_by === null).length
  const total = offers.length
  // O kit conta uma vez: é um anúncio com várias peças.
  const things = rows.some((row) => row.kit) ? 'anúncios' : 'peças'
  const all = things === 'peças' ? 'Todas as peças são vendidas' : 'Todos os anúncios são vendidos'
  if (partners + unknown === 0) {
    const official = offers.filter((offer) => offer.sold_by === 'official')
    const inside = `lojas oficiais dentro da ${[...new Set(official.map((offer) => offer.store))].join(' e da ')}`
    const who = official.length === 0 ? 'pela própria loja' : official.length === total ? `por ${inside}` : `pela própria loja ou por ${inside}`
    return `${total === 1 ? 'Tudo é vendido' : all} ${who}.`
  }
  return [
    partners > 0 ? `${partners} de ${total} ${things} ${partners === 1 ? (things === 'peças' ? 'é vendida por um parceiro' : 'é vendido por um parceiro') : `${things === 'peças' ? 'são vendidas' : 'são vendidos'} por parceiros`} dentro da loja: olhe a avaliação do vendedor antes de pagar.` : null,
    unknown > 0 ? `Em ${unknown} de ${total}, não deu para saber quem vende.` : null,
  ].filter((text) => text !== null).join(' ')
}

/** Só conta peça nova: a que a pessoa já tem, ela conhece. */
function newCapacityGb(components: readonly ComponentOut[], owned: readonly string[]): number | null {
  const value = Number(components.find((component) => !owned.includes(component.id))?.specs['capacity_gb'])
  return Number.isFinite(value) ? value : null
}

export function storageGb(config: BuildConfigOut): number | null {
  return newCapacityGb(config.storage, config.owned_component_ids)
}


/** O que o próximo passo compra: "16 GB de RAM" ou "RX 580 8 GB e Ryzen 5 5500", do que mais pesa ao que menos pesa. */
export function upgradeGains({ config, improved }: Pick<NextUpgradeOut, 'config' | 'improved'>): string {
  const names: Partial<Record<ComponentType, string | null>> = {
    gpu: config.gpu?.short_name ?? null,
    cpu: config.cpu.short_name,
    ram: `${capacity(config.ram)} de RAM`,
    storage: `SSD de ${capacity(config.storage)}`,
  }
  return AND_LIST.format((['gpu', 'cpu', 'ram', 'storage'] as const).flatMap((type) => (improved.includes(type) && names[type] ? [names[type]] : [])))
}

/** O que a troca para o PIX piora: "Em troca, o SSD fica com 240 GB." `null` quando nada piora. */
export function upgradeLosses({ config, reduced }: PixUpgradeOut): string | null {
  const names: Partial<Record<ComponentType, string>> = {
    gpu: config.gpu ? `a placa de vídeo passa a ser a ${config.gpu.short_name}` : 'o PC fica sem placa de vídeo',
    cpu: `o processador passa a ser o ${config.cpu.short_name}`,
    ram: `a memória fica com ${capacity(config.ram)}`,
    storage: `o SSD fica com ${capacity(config.storage)}`,
  }
  const losses = (['gpu', 'cpu', 'ram', 'storage'] as const).flatMap((type) => (reduced.includes(type) && names[type] ? [names[type]] : []))
  return losses.length > 0 ? `Em troca, ${AND_LIST.format(losses)}.` : null
}

/** "Ryzen 5 5500, RX 580 8 GB, 16 GB de RAM e SSD de 500 GB". */
export function configSummary(config: BuildConfigOut): string {
  const ram = capacity(config.ram)
  const storage = capacity(config.storage)
  const parts = [config.cpu.short_name, config.gpu?.short_name ?? 'vídeo integrado', ram ? `${ram} de RAM` : null, storage ? `SSD de ${storage}` : null].filter((part): part is string => part !== null)
  return parts.length > 1 ? `${parts.slice(0, -1).join(', ')} e ${parts[parts.length - 1]}` : (parts[0] ?? '')
}

/** O risco do kit em uma frase, para onde o preço aparece sem a folha inteira. Vem sempre antes do valor. */
export function riskText(config: BuildConfigOut): string | null {
  if (!config.kit || config.kit.risks.length === 0) return null
  return `Tem risco: ${config.kit.risk_summary ?? 'veja quais antes de comprar'}.`
}

/** O que a pessoa precisa conferir antes de comprar esta montagem. */
export function configNotices(config: BuildConfigOut, work = false): string[] {
  const owned = new Set(config.owned_component_ids)
  return [
    noCardNotice(config.gpu !== null, work),
    biosNotice(config.cpu_support, owned.has(config.motherboard.id)),
    config.gpu ? pairingNotice(config.gpu_outpaces_cpu, config.gpu.short_name, config.cpu.short_name, owned.has(config.gpu.id)) : null,
    pairNotice(config.ram.some((component) => component.pair_of !== null), config.ram.every((component) => owned.has(component.id))),
    config.gpu ? lengthNotice(config.gpu_length_unverified, config.gpu.short_name, config.case.short_name, owned.has(config.gpu.id)) : null,
    config.gpu && !owned.has(config.gpu.id) ? driverNotice(config.gpu.specs['driver_support'], config.gpu.short_name) : null,
    storageNotice(storageGb(config)),
    ramNotice(newCapacityGb(config.ram, config.owned_component_ids), config.gpu !== null),
  ].filter((notice): notice is string => notice !== null)
}

/** Texto simples para colar em conversa. Como na folha, risco e avisos vêm antes do total. */
export function listText(title: string, rows: readonly SheetRow[], totalCents: number | null, url: string, notices: readonly string[] = [], payWithPix = false, outside: readonly string[] = [], seenAt: string | null = null): string {
  const lines = rows.map((row) =>
    row.boxed
      ? `${row.category}: ${row.name}, vem na caixa do processador`
      : row.owned
      ? `${row.category}: ${row.name}, você já tem`
      : row.kit === 'part'
      ? `${row.category}: ${row.name}, vem no kit`
      : `${row.category}: ${row.name}${row.cents !== null ? `, ${formatBRL(row.cents)}${row.entry?.price_store ? ` na ${row.entry.price_store}` : ''}` : ''}${row.kit === 'lead' ? ' (kit)' : ''}`,
  )
  const totalLabel = `${rows.some((row) => row.owned) ? 'Falta comprar' : 'Total'}${payWithPix ? ' no PIX' : ''}`
  // Quem recebe a lista (o pai, um amigo) precisa ver também o que o total não cobre e de quando é o preço.
  const after = [outside.length > 0 ? 'Fora da conta:' : null, ...outside, seenAt ? `Preços vistos em ${seenAt}; podem ter mudado.` : null]
  return [title, ...lines, ...notices, totalCents !== null ? `${totalLabel}: ${formatBRL(totalCents)}` : null, ...after, url].filter(Boolean).join('\n')
}
