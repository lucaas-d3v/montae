/** Ids que ligam uma aba ao seu painel (`aria-controls`/`aria-labelledby`). */
export function tabIds(prefix: string, id: string) {
  return { tab: `${prefix}-tab-${id}`, panel: `${prefix}-panel-${id}` }
}
