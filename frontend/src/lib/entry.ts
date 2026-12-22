/**
 * O HTML que o build deixou nesta página (`guides/prerender.ts`), lido antes de o React trocar o conteúdo de `#root`.
 * Em desenvolvimento, nos testes e na 404, `#root` chega vazio e `entry` é `null`.
 */
interface Entry {
  path: string
  title: string
  /** Trechos que dependem do catálogo, por nome. */
  kept: ReadonlyMap<string, string>
}

const withoutSlash = (path: string) => path.replace(/(.)\/+$/, '$1')

function readEntry(): Entry | null {
  const root = typeof document === 'undefined' ? null : document.getElementById('root')
  const path = root?.dataset['path']
  if (!root || path === undefined || withoutSlash(window.location.pathname) !== path) return null
  const kept = [...root.querySelectorAll<HTMLElement>('[data-kept]')].map((element): [string, string] => [element.dataset['kept'] ?? '', element.innerHTML])
  return { path, title: document.title, kept: new Map(kept) }
}

export const entry = readEntry()

/** O título do HTML vale enquanto a pessoa está na página em que chegou: é o mesmo que o Google lê. */
export function entryTitle(): string | null {
  return entry !== null && withoutSlash(window.location.pathname) === entry.path ? entry.title : null
}

export function keptHtml(name: string, pathname: string): string | null {
  return entry !== null && withoutSlash(pathname) === entry.path ? (entry.kept.get(name) ?? null) : null
}
