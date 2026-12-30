/**
 * De onde o build tira os dados das páginas. O normal é o catálogo publicado: `guides.json` e `catalog.json` desta pasta.
 * Com `MONTAE_DADOS=congelados`, valem os de `test-data/`, que o robô de preços não muda: o E2E clica em peças pelo nome, e
 * um preço novo não pode fazê-lo falhar. O catálogo publicado é conferido em `static-checks/` e em `backend/tests/`.
 */
import { join } from 'node:path'

const folder = process.env['MONTAE_DADOS'] === 'congelados' ? join(import.meta.dirname, '../test-data') : import.meta.dirname

export const GUIDES_FILE = join(folder, 'guides.json')
/** A resposta do motor para o catálogo, capturada por `scripts/capture-guides.sh`. */
export const CATALOG_FILE = join(folder, folder === import.meta.dirname ? 'catalog.json' : 'snapshot.json')
