import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'

/**
 * O site estático de `docs/DEPLOY_ESTATICO.md`, sem o Render: headers e regras vêm das tabelas do guia, então um erro no
 * guia derruba o teste. Usado por `static-server.ts` (E2E) e por `static-checks/deploy-estatico.test.ts`.
 */
const GUIDE = join(import.meta.dirname, '../../docs/DEPLOY_ESTATICO.md')
/** Endereço da API escrito no guia. */
export const GUIDE_API = 'https://montae.onrender.com'

export const SITE_ORIGIN = 'http://127.0.0.1:14175'
/** O mesmo site, para quem a API está dormindo. */
export const SLEEPY_SITE_ORIGIN = 'http://127.0.0.1:14176'
export const API_GATEWAY = 'http://127.0.0.1:18082'
export const WAKE_MS = 40_000

export interface Rule {
  source: string
  destination: string
  action: string
}

/** Linhas da tabela com esse cabeçalho, sem os acentos graves. */
function table(markdown: string, header: string): string[][] {
  const section = markdown.split(`${header}\n`)[1]
  if (!section) throw new Error(`docs/DEPLOY_ESTATICO.md sem a tabela ${header}`)
  const rows = section.split('\n').slice(1)
  return rows.slice(0, rows.findIndex((row) => !row.startsWith('|'))).map((row) =>
    row.split('|').slice(1, -1).map((cell) => cell.trim().replace(/^`|`$/g, '')),
  )
}

export function guideHeaders(markdown = readFileSync(GUIDE, 'utf8')): Array<{ path: string; name: string; value: string }> {
  return table(markdown, '| Path | Name | Value |').map(([path = '', name = '', value = '']) => ({ path, name, value }))
}

/** A regra que o guia manda criar só se o Render não abrir páginas sem `.html`. No caso normal, não há regra nenhuma. */
export function guideFallbackRules(markdown = readFileSync(GUIDE, 'utf8')): Rule[] {
  return table(markdown, '| Source | Destination | Action |').map(([source = '', destination = '', action = '']) => ({ source, destination, action }))
}

/**
 * Arquivo servido para um caminho, como o Render documenta: arquivo que existe vence; senão, a primeira regra que combina,
 * com `*` levando o trecho capturado. `cleanUrls` é abrir `/pagina` e `/pagina/` a partir de `pagina.html`: observado nos
 * sites do Render, mas não documentado. `null` é o 404, que o Render responde com o `404.html` do site.
 */
export function resolveFile(path: string, exists: (file: string) => boolean, rules: Rule[], cleanUrls: boolean): string | null {
  const page = path.replace(/\/+$/, '')
  const candidates = [path.endsWith('/') ? `${path}index.html` : path, ...(cleanUrls && page ? [`${page}.html`] : [])]
  const found = candidates.find(exists)
  if (found) return found
  for (const rule of rules) {
    if (rule.action !== 'Rewrite') throw new Error(`ação não simulada: ${rule.action}`)
    const [before = '', after = ''] = rule.source.split('*')
    if (!path.startsWith(before) || !path.endsWith(after)) continue
    const target = rule.destination.replace('*', () => path.slice(before.length, path.length - after.length))
    return exists(target) ? target : null
  }
  return null
}

export function fileExists(root: string): (file: string) => boolean {
  return (file) => {
    const full = join(root, file)
    return full.startsWith(root) && existsSync(full) && statSync(full).isFile()
  }
}
