// Chamado por capture-guides.sh. Só copia o que a API respondeu; nenhum valor é calculado aqui.
import { writeFileSync } from 'node:fs'

const api = process.argv[2]
const BUDGETS_CENTS = [200_000, 250_000, 300_000, 400_000, 600_000, 800_000]

async function json(path, init) {
  const response = await fetch(`${api}${path}`, init)
  if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`)
  return response.json()
}

const { components } = await json('/api/v1/catalog/components')
const byId = new Map(components.map((component) => [component.id, component]))

function part(id) {
  const component = byId.get(id)
  const offer = component.prices.find((price) => price.id === component.price_id)
  return {
    id,
    type: component.component_type,
    name: component.short_name,
    priceId: offer.id,
    priceCents: offer.price_cents,
    pixPriceCents: offer.pix_price_cents,
    store: offer.store,
    observedAt: offer.last_updated_iso8601,
  }
}

const budgets = []
for (const budgetCents of BUDGETS_CENTS) {
  const body = await json('/api/v1/mount/recommend?config_page_size=1&review_page_size=1', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ budget_cents: budgetCents }),
  })
  // A última opção é a melhor dentro do valor (docs/DESEMPENHO.md).
  const config = body.picks[body.picks.length - 1]?.config
  if (!config) throw new Error(`o motor não recomenda nada até ${budgetCents} centavos: o guia desse valor não pode ser gerado`)
  const parts = [config.cpu, config.motherboard, ...config.ram, ...config.storage, config.gpu, config.cooler, config.case, config.psu]
  budgets.push({
    budgetCents,
    recommended: body.configs_pagination.total,
    build: {
      totalCents: config.total_price_cents,
      requiredWatts: config.psu_assessment.required_watts,
      gpuRecommendedPsuWatts: config.psu_assessment.gpu_recommended_psu_watts,
      psuWatts: config.psu_assessment.psu_watts,
      boxedCooler: config.cooler === null ? (config.cpu.included_cooler?.name ?? null) : null,
      gpuLengthUnverified: config.gpu_length_unverified,
      minBios: config.cpu_support?.min_bios ?? null,
      parts: parts.filter(Boolean).map(({ id }) => part(id)),
    },
  })
}

const parts = components.map(({ id, component_type, name, short_name }) => ({ id, type: component_type, name: short_name, fullName: name }))
writeFileSync('guides/guides.json', `${JSON.stringify({ budgets, parts }, null, 2)}\n`)
console.log(budgets.map((guide) => `${guide.budgetCents}: ${guide.recommended} (${guide.build.totalCents})`).join(', '))
