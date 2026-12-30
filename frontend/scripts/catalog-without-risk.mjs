// Grava em argv[2] o catálogo de argv[3] sem os kits de risco. Usado pelas capturas.
import { readFileSync, writeFileSync } from 'node:fs'

const catalog = JSON.parse(readFileSync(process.argv[3], 'utf8'))
const risky = new Set((catalog.kits ?? []).filter((kit) => (kit.risks ?? []).length > 0).map((kit) => kit.id))
catalog.kits = (catalog.kits ?? []).filter((kit) => !risky.has(kit.id))
catalog.prices = catalog.prices.filter((price) => !risky.has(price.component_id))
writeFileSync(process.argv[2], JSON.stringify(catalog))
