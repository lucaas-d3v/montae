import guides from 'virtual:montae-guias'
import type { ComponentOut } from '../../api/dto'
import { LinkList } from '../../components/LinkList'
import { CATEGORY_PLURAL, inSentence } from '../../lib/labels'
import { comparablePriceCents } from './price'

const SHOWN = 6

/** Peças do mesmo tipo, das mais próximas em preço para as mais distantes. Sem preço, ficam no fim. */
function similar(component: ComponentOut, catalogById: ReadonlyMap<string, ComponentOut>): ComponentOut[] {
  const own = comparablePriceCents(component) ?? 0
  const distance = (other: ComponentOut) => Math.abs((comparablePriceCents(other) ?? Number.MAX_SAFE_INTEGER) - own)
  return [...catalogById.values()]
    .filter((other) => other.component_type === component.component_type && other.id !== component.id)
    .sort((left, right) => distance(left) - distance(right) || left.short_name.localeCompare(right.short_name, 'pt-BR'))
    .slice(0, SHOWN)
}

/** Por onde seguir a partir de uma peça: os guias que a usam e as outras do mesmo tipo. */
export function RelatedLinks({ component, catalogById }: { component: ComponentOut; catalogById: ReadonlyMap<string, ComponentOut> }) {
  return (
    <>
      <LinkList title="Guias com esta peça" items={guides.filter((guide) => guide.parts.includes(component.id))} outsideApp />
      <LinkList
        title={`Outras opções de ${inSentence(CATEGORY_PLURAL[component.component_type])}`}
        items={similar(component, catalogById).map((other) => ({ path: `/catalogo/${encodeURIComponent(other.id)}`, label: other.short_name }))}
      />
    </>
  )
}
