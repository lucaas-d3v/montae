import type { DefinitionItem } from '../../components/ui/DefinitionList'
import { SPEC_GROUPS, specLabel, specValue } from '../../lib/labels'

export interface SpecGroup {
  title: string
  items: DefinitionItem[]
}

/** Agrupa as especificações para leitura; chave sem grupo conhecido cai em "Outros". */
export function groupSpecs(specs: Record<string, string>): SpecGroup[] {
  const used = new Set<string>()
  const groups: SpecGroup[] = []
  for (const group of SPEC_GROUPS) {
    const items: DefinitionItem[] = []
    for (const key of group.keys) {
      const value = specs[key]
      if (value === undefined || used.has(key)) continue
      used.add(key)
      items.push({ term: specLabel(key), value: specValue(key, value) })
    }
    if (items.length > 0) groups.push({ title: group.title, items })
  }
  const rest = Object.entries(specs).filter(([key]) => !used.has(key))
  if (rest.length > 0) {
    groups.push({ title: 'Outros', items: rest.map(([key, value]) => ({ term: specLabel(key), value: specValue(key, value) })) })
  }
  return groups
}
