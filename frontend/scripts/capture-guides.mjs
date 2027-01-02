// Chamado por capture-guides.sh. Só copia o que a API respondeu; a classificação vem do catálogo; nenhum valor é calculado aqui.
import { readFileSync, writeFileSync } from 'node:fs'

const api = process.argv[2]
// O catálogo inteiro, com os kits de risco: é o que a ferramenta usa no modo Econômico.
const toolApi = process.argv[3]
// A pasta com catalog.json e pc-pronto.json, e onde gravar.
const source = process.argv[4]
const output = process.argv[5]
const BUDGETS_CENTS = [100_000, 150_000, 200_000, 250_000, 300_000, 400_000, 600_000, 800_000]

async function json(path, init, base = api) {
  const response = await fetch(`${base}${path}`, init)
  if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`)
  return response.json()
}

const { components } = await json('/api/v1/catalog/components')
const byId = new Map(components.map((component) => [component.id, component]))
// A API não expõe a classificação: ela vem do mesmo catálogo que o motor carregou.
const ranking = new Map(JSON.parse(readFileSync(`${source}/catalog.json`, 'utf8')).components.map((component) => [component.id, component]))

function part(id, component = byId.get(id)) {
  const offer = component.prices.find((price) => price.id === component.price_id)
  // O anúncio conferido na loja que paga comissão, mesmo quando o preço da lista é de outra: o botão vai direto nele.
  const paid = component.prices.filter((price) => price.store === 'Shopee' && price.in_stock === true && price.freshness !== 'stale').sort((left, right) => left.price_cents - right.price_cents)[0]
  return {
    id,
    type: component.component_type,
    name: component.short_name,
    pair: component.pair_of !== null,
    priceId: offer.id,
    priceCents: offer.price_cents,
    pixPriceCents: offer.pix_price_cents,
    store: offer.store,
    sold_by: offer.sold_by,
    seller: offer.seller,
    observedAt: offer.last_updated_iso8601,
    paid: paid ? { store: paid.store, priceId: paid.id, priceCents: paid.price_cents } : null,
  }
}

const toolCatalog = new Map((await json('/api/v1/catalog/components', undefined, toolApi)).components.map((component) => [component.id, component]))

/** O kit do PC, vendido num anúncio só: o preço é dele, e as peças vêm juntas. */
function kitPart({ component_ids: ids, offer, risks, risk_summary: summary, name }) {
  return {
    name,
    risks,
    summary,
    parts: ids.map((id) => ({ id, type: toolCatalog.get(id).component_type, name: toolCatalog.get(id).short_name })),
    priceId: offer.id,
    priceCents: offer.price_cents,
    pixPriceCents: offer.pix_price_cents,
    store: offer.store,
    sold_by: offer.sold_by,
    seller: offer.seller,
    observedAt: offer.last_updated_iso8601,
  }
}

/** O PC como o guia mostra: o total, o que foi conferido e as peças com a oferta de cada uma. */
function buildOf(config) {
  const fromKit = new Set(config.kit?.component_ids ?? [])
  const parts = [config.cpu, config.motherboard, ...config.ram, ...config.storage, config.gpu, config.cooler, config.case, config.psu]
  return {
    totalCents: config.total_price_cents,
    requiredWatts: config.psu_assessment.required_watts,
    gpuRecommendedPsuWatts: config.psu_assessment.gpu_recommended_psu_watts,
    psuWatts: config.psu_assessment.psu_watts,
    boxedCooler: config.cooler === null ? (config.cpu.included_cooler?.name ?? null) : null,
    gpuLengthUnverified: config.gpu_length_unverified,
    minBios: config.cpu_support?.min_bios ?? null,
    biosUnlisted: config.cpu_support?.bios_unlisted ?? false,
    driverSupport: config.gpu?.specs.driver_support ?? null,
    ramGb: Number(config.ram[0].specs.capacity_gb),
    storageGb: Number(config.storage[0].specs.capacity_gb),
    kit: config.kit ? kitPart(config.kit) : null,
    parts: parts.filter((entry) => entry && !fromKit.has(entry.id)).map(({ id }) => part(id, toolCatalog.get(id))),
  }
}

const budgets = []
for (const budgetCents of BUDGETS_CENTS) {
  const recommend = (base) => json('/api/v1/mount/recommend?config_page_size=1&review_page_size=1', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ budget_cents: budgetCents }),
  }, base)
  const body = await recommend(api)
  // A última opção é a melhor dentro do valor (docs/DESEMPENHO.md).
  const tool = (await recommend(toolApi)).picks.at(-1)?.config
  // Sem PC sem risco nesse valor, o guia mostra o do modo Econômico, com o risco antes da lista.
  const config = body.picks[body.picks.length - 1]?.config ?? tool
  if (!config) throw new Error(`o motor não recomenda nada até ${budgetCents} centavos: o guia desse valor não pode ser gerado`)
  budgets.push({
    budgetCents,
    build: buildOf(config),
    // `null`: a ferramenta mostra o mesmo PC.
    tool: tool.id === config.id ? null : { totalCents: tool.total_price_cents, cpu: tool.cpu.short_name, gpu: tool.gpu?.short_name ?? null, riskyKit: (tool.kit?.risks ?? []).length > 0 },
  })
}

const post = (path, body) => json(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })

// Para cada processador com placa confirmada: as que servem, com a fonte, e as do mesmo soquete que não servem.
const cpus = []
for (const cpu of components.filter((component) => component.component_type === 'cpu')) {
  const { options } = await post('/api/v1/mount/options', { component_ids: [cpu.id], component_type: 'motherboard' })
  const boards = []
  const rejected = []
  for (const option of options) {
    const board = byId.get(option.component_id)
    if (option.fit === 'confirmed') {
      if (board.price_in_stock !== true || board.price_currency !== 'BRL') continue
      const { cpu_support: support } = await post('/api/v1/mount/check', { component_ids: [cpu.id, board.id] })
      boards.push({ ...part(board.id), memory: board.specs.ram_type, minBios: support.min_bios, biosUnlisted: support.bios_unlisted, source: support.source, sourceUrl: support.source_url, checkedAt: support.checked_at })
    } else if (board.socket === cpu.socket) {
      rejected.push({ id: board.id, name: board.short_name, code: option.problems[0]?.code ?? '', reason: option.problems[0]?.reason ?? '' })
    }
  }
  if (boards.length === 0) continue
  boards.sort((left, right) => left.priceCents - right.priceCents)
  cpus.push({ id: cpu.id, name: cpu.short_name, socket: cpu.socket, boxedCooler: cpu.included_cooler?.name ?? null, integratedGraphics: cpu.specs.integrated_graphics === 'yes', boards, rejected })
}

/**
 * O mais barato que o motor recomenda com a peça e que segue o mínimo dos destaques (docs/DESEMPENHO.md): SSD de 240 GB,
 * 16 GB de RAM para placa de nível 4 ou mais, e placa até quatro níveis acima do processador. Sem isso, a comparação
 * mostrava uma RTX 4060 com 8 GB e SSD de 120 GB. A lista vem em ordem de preço.
 */
async function cheapestWithMinimum(id) {
  const level = (component) => ranking.get(component.id).performance_tier
  const gigabytes = (component) => Number(component.specs.capacity_gb)
  for (let page = 1; page !== null; ) {
    const { configs, configs_pagination: pagination } = await post(`/api/v1/mount/recommend?config_page_size=100&config_page=${page}&review_page_size=1`, { budget_cents: NO_LIMIT_CENTS, must_use_existing: [id] })
    const found = configs.find(({ cpu, gpu, ram, storage }) => gigabytes(storage[0]) >= 240 && (!gpu || (level(gpu) <= level(cpu) + 4 && (level(gpu) < 4 || gigabytes(ram[0]) >= 16))))
    if (found) return found
    page = pagination.next_page
  }
  return null
}

// Pares que a pessoa costuma ter em dúvida.
const PAIRS = [
  ['gpu-pcyes-rtx4060-8gb', 'gpu-pcyes-rx7600-8gb-edge'],
  ['gpu-msi-rtx5060-ventus-2x-oc', 'gpu-pcyes-rtx4060-8gb'],
  ['gpu-msi-rtx5060-ventus-2x-oc', 'gpu-pcyes-rx7600-8gb-edge'],
  ['gpu-inno3d-rtx3060-twin-x2-12gb', 'gpu-pcyes-rtx4060-8gb'],
  ['gpu-pcyes-rx7600-8gb-edge', 'gpu-vinik-rx580-8gb'],
  ['gpu-msi-rtx3050-ventus-2x-6gb-oc', 'gpu-vinik-rx580-8gb'],
  ['cpu-amd-ryzen-3-3200g', 'cpu-intel-core-i3-12100'],
  ['cpu-amd-ryzen-5-5500', 'cpu-amd-ryzen-3-3200g'],
  ['cpu-amd-ryzen-5-5500', 'cpu-intel-core-i3-12100'],
  ['cpu-amd-ryzen-5-7600', 'cpu-amd-ryzen-5-8500g'],
]
const NO_LIMIT_CENTS = 1_500_000

/** Uma peça com ficha, nota e o PC mais barato que a usa; `null` sem oferta em estoque ou sem PC recomendado. */
const sides = new Map()
async function side(id) {
  if (!sides.has(id)) sides.set(id, await loadSide(id))
  return sides.get(id)
}
async function loadSide(id) {
  const component = byId.get(id)
  if (component?.price_in_stock !== true || component.price_currency !== 'BRL') return null
  const config = await cheapestWithMinimum(id)
  if (!config) return null
  if (typeof ranking.get(id).performance_tier !== 'number') throw new Error(`${id} sem classificação`)
  return {
    ...part(id),
    specs: component.specs,
    tier: ranking.get(id).performance_tier,
    basis: ranking.get(id).performance_basis,
    pc: {
      totalCents: config.total_price_cents, cpu: config.cpu.short_name, gpu: config.gpu?.short_name ?? null, ram: config.ram[0].short_name, ramGb: Number(config.ram[0].specs.capacity_gb), storage: config.storage[0].short_name, storageGb: Number(config.storage[0].specs.capacity_gb),
      ids: [config.cpu, config.motherboard, ...config.ram, ...config.storage, config.gpu, config.cooler, config.case, config.psu].filter(Boolean).map((entry) => entry.id),
    },
  }
}

/** Da mesma placa de vídeo, vendida por marcas diferentes, a comparação usa a mais barata em estoque. */
const SAME_CHIP = [
  ['gpu-vinik-rx580-8gb', 'gpu-kinology-rx580-2048sp-8gb'],
  ['gpu-msi-rtx5060-ventus-2x-oc', 'gpu-inno3d-rtx5060-twin-x2'],
]
function cheapestTwin(id) {
  const twins = (SAME_CHIP.find((ids) => ids.includes(id)) ?? [id]).map((twin) => byId.get(twin)).filter((twin) => twin?.price_in_stock === true && twin.price_currency === 'BRL')
  return twins.sort((left, right) => left.price_cents - right.price_cents)[0]?.id ?? id
}

const comparisons = []
for (const pair of PAIRS) {
  const found = [await side(cheapestTwin(pair[0])), await side(cheapestTwin(pair[1]))]
  if (found.every(Boolean)) comparisons.push(found)
  else console.log(`sem comparação: ${pair.join(' e ')}, porque uma delas está sem oferta ou sem PC recomendado`)
}

// Todas as placas de vídeo e todos os processadores com vídeo integrado que dá para comprar, do mais barato ao mais caro.
const byPrice = (left, right) => left.priceCents - right.priceCents
const sellable = async (test) => (await Promise.all(components.filter(test).map(({ id }) => side(id)))).filter(Boolean).sort(byPrice)
const cards = await sellable(({ component_type }) => component_type === 'gpu')
const integrated = (await sellable(({ component_type, specs }) => component_type === 'cpu' && specs.integrated_graphics === 'yes')).filter(({ pc }) => pc.gpu === null)

// Fontes que dá para comprar, da mais barata à mais cara.
const psus = components.filter(({ component_type: type, price_in_stock: stock, price_currency: currency }) => type === 'psu' && stock === true && currency === 'BRL').map(({ id, specs }) => ({ ...part(id), watts: Number(specs.wattage), efficiency: specs.efficiency ?? null })).sort(byPrice)

// O kit Xeon que todo mundo vê em anúncio, contra um processador atual com a mesma memória. A placa X99 é fixa: a descrição
// dela cita os Xeon v4. Sem uma das peças em estoque, a página não sai.
const inStock = (id) => byId.get(id)?.price_in_stock === true && byId.get(id).price_currency === 'BRL'
const rivalBoard = cpus.find(({ id }) => id === 'cpu-amd-ryzen-5-5500')?.boards[0]
const memory = components.filter(({ id, component_type: type, pair_of: pair, specs }) => type === 'ram' && pair === null && specs.ram_type === 'DDR4' && specs.capacity_gb === '16' && specs.ecc_type === 'non_ecc' && inStock(id)).sort((left, right) => left.price_cents - right.price_cents)[0]
const XEON = ['cpu-intel-xeon-e5-2650-v4', 'mb-machinist-pr9-x99']
const xeon = [...XEON, 'cpu-amd-ryzen-5-5500'].every(inStock) && rivalBoard && memory ? { kit: XEON.map((id) => part(id)), rival: [part('cpu-amd-ryzen-5-5500'), part(rivalBoard.id)], memory: part(memory.id) } : null

// Estudo e trabalho, sem kit de risco: o motor pesa processador e memória, e a placa de vídeo não conta.
const work = []
for (const budgetCents of [200_000, 250_000]) {
  const { picks } = await post('/api/v1/mount/recommend?config_page_size=1&review_page_size=1', { budget_cents: budgetCents, usage: 'work' })
  const config = picks.at(-1)?.config
  if (config && !work.some(({ build }) => build.totalCents === config.total_price_cents)) work.push({ budgetCents, build: buildOf(config) })
}

// PC pronto de loja contra as mesmas peças compradas separadas. Só entra montagem de vendedor da própria loja; sem ela, a do
// modo Econômico, com o risco. As páginas dos PCs prontos são conferidas à mão, com a data, em data/pc-pronto.json.
const ready = JSON.parse(readFileSync(`${source}/pc-pronto.json`, 'utf8'))
const capacity = (part) => Number(part.specs.capacity_gb)
const matches = (config, match) =>
  match.cpu.includes(config.cpu.id) &&
  (match.gpu === null ? config.gpu === null : (config.gpu?.short_name.includes(match.gpu) ?? false)) &&
  capacity(config.ram[0]) === match.ram_gb &&
  capacity(config.storage[0]) >= match.min_storage_gb
const PAGE = 100

/** A montagem mais barata no PIX com as mesmas peças principais. `configs` vem na ordem de preço. */
async function sameParts(match, safe) {
  const gpus = match.gpu === null ? [null] : components.filter((component) => component.component_type === 'gpu' && component.short_name.includes(match.gpu)).map(({ id }) => id)
  const found = []
  for (const cpu of match.cpu) for (const gpu of gpus) {
    const body = { budget_cents: NO_LIMIT_CENTS, pay_with_pix: true, store_sold_only: safe, must_use_existing: [cpu, gpu].filter(Boolean) }
    for (let page = 1; ; page += 1) {
      const response = await fetch(`${toolApi}/api/v1/mount/recommend?config_page=${page}&config_page_size=${PAGE}&review_page_size=1`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) })
      // Nenhuma montagem com essas peças nesse modo.
      if (!response.ok) break
      const { configs, configs_pagination: pagination } = await response.json()
      const config = configs.find((entry) => matches(entry, match))
      if (config) found.push(config)
      if (config || page * PAGE >= pagination.total) break
    }
  }
  return found.sort((left, right) => left.total_price_cents - right.total_price_cents)[0] ?? null
}

const readyMade = []
for (const { match, ...build } of ready.builds) {
  const safe = await sameParts(match, true)
  const config = safe ?? (await sameParts(match, false))
  if (!config) {
    console.log(`sem comparação com PC pronto: ${build.name}`)
    continue
  }
  const ids = [config.cpu, config.motherboard, ...config.ram, ...config.storage, config.gpu, config.cooler, config.case, config.psu].filter(Boolean).map(({ id }) => id)
  const kit = config.kit ? new Set(config.kit.component_ids) : new Set()
  const offers = [...ids.filter((id) => !kit.has(id)).map((id) => {
    const component = toolCatalog.get(id)
    return component.prices.find((price) => price.id === (safe ? component.store_pix_price_id : (component.pix_price_id ?? component.price_id)))
  }), ...(config.kit ? [config.kit.offer] : [])]
  const sum = offers.reduce((total, offer) => total + (offer.pix_price_cents ?? offer.price_cents), 0)
  if (sum !== config.total_price_cents) throw new Error(`${build.name}: as ofertas somam ${sum}, e o motor diz ${config.total_price_cents}`)
  readyMade.push({ ...build, store: ready.store, observed_at: ready.observed_at, parts: { safe: safe !== null, ids, pix_cents: config.total_price_cents, cpu: config.cpu.short_name, gpu: config.gpu?.short_name ?? null, motherboard: config.motherboard.short_name, ram: config.ram[0].short_name, storage: config.storage[0].short_name, psu: config.psu.short_name, risk: config.kit?.risk_summary ?? null, observed_at: offers.map((offer) => offer.last_updated_iso8601).sort()[0], offers: offers.map(({ store, sold_by, seller }) => ({ store, sold_by, seller })) } })
}

const parts = components.map(({ id, component_type, name, short_name }) => ({ id, type: component_type, name: short_name, fullName: name }))
writeFileSync(output, `${JSON.stringify({ budgets, cpus, comparisons, cards, integrated, psus, xeon, work, readyMade, parts }, null, 2)}\n`)
console.log(budgets.map((guide) => `${guide.budgetCents}: ${guide.build.totalCents}${guide.build.kit ? ' com kit' : ''}`).join(', '), cpus.map((cpu) => `${cpu.name}: ${cpu.boards.length} placas`).join(', '))
