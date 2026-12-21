// Chamado por capture-guides.sh. Só copia o que a API respondeu; nenhum valor é calculado aqui.
import { writeFileSync } from 'node:fs'

const api = process.argv[2]
/** Orçamento alto o bastante para nenhuma montagem do catálogo ficar de fora. */
const UNBOUNDED_CENTS = 100_000_000

async function json(path, init) {
  const response = await fetch(`${api}${path}`, init)
  const body = await response.json()
  if (!response.ok && body.error_code !== 'NO_CONFIG_MATCH') throw new Error(`${path}: ${JSON.stringify(body)}`)
  return body
}

const { components } = await json('/api/v1/catalog/components')
const byId = new Map(components.map((component) => [component.id, component]))

async function best(budgetCents, pins = []) {
  const body = await json('/api/v1/mount/recommend?config_page_size=1&review_page_size=1', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ budget_cents: budgetCents, must_use_existing: pins }),
  })
  const config = body.configs?.[0]
  return { recommended: body.configs_pagination?.total ?? 0, build: config ? summary(config) : null }
}

function summary(config) {
  const parts = [config.cpu, config.motherboard, ...config.ram, ...config.storage, config.gpu, config.cooler, config.case, config.psu]
  return {
    totalCents: config.total_price_cents,
    requiredWatts: config.psu_assessment.required_watts,
    psuWatts: config.psu_assessment.psu_watts,
    parts: parts.filter(Boolean).map(({ id }) => {
      const component = byId.get(id)
      const offer = component.prices.find((price) => price.currency === 'BRL')
      return {
        id,
        type: component.component_type,
        name: component.name,
        priceId: offer.id,
        priceCents: offer.price_cents,
        store: offer.store,
        observedAt: offer.last_updated_iso8601,
      }
    }),
  }
}

const budgets = []
for (const budgetCents of [200_000, 300_000, 400_000, 500_000]) budgets.push({ budgetCents, ...(await best(budgetCents)) })

const xeons = components.filter((component) => component.component_type === 'cpu' && /\bxeon\b/i.test(component.name))
let xeon = { recommended: 0, build: null }
for (const { id } of xeons) {
  const found = await best(UNBOUNDED_CENTS, [id])
  const cheaper = found.build && (!xeon.build || found.build.totalCents < xeon.build.totalCents)
  xeon = { recommended: xeon.recommended + found.recommended, build: cheaper ? found.build : xeon.build }
}

const cheapest = (await best(UNBOUNDED_CENTS)).build
const guides = { cheapest, budgets, xeon: { cpuCount: xeons.length, ...xeon } }
writeFileSync('guides/guides.json', `${JSON.stringify(guides, null, 2)}\n`)
console.log(budgets.map((guide) => `${guide.budgetCents}: ${guide.recommended}`).join(', '), `xeon: ${xeon.recommended} ${xeon.build?.totalCents}`, `mínimo: ${cheapest?.totalCents}`)
