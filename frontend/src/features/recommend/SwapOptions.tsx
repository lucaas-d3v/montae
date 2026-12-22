import type { ComponentOut, ComponentType, PartOption } from '../../api/dto'
import { CATEGORY_LABELS, inSentence } from '../../lib/labels'
import { formatBRL } from '../../lib/money'
import { usePartOptionsState } from '../build/usePartOptions'
import { comparablePriceCents } from '../catalog/price'
import type { SheetRow } from './pickSummary'
import styles from './PickSheet.module.css'

const LIST = new Intl.ListFormat('pt-BR', { style: 'long', type: 'conjunction' })

interface Choice {
  component: ComponentOut
  cents: number
  missing: ComponentType[]
}

/** Dá para comprar agora, com preço atual e ficha sem contradição. */
function buyableCents(component: ComponentOut): number | null {
  if (component.price_in_stock !== true || component.price_freshness === 'stale' || component.spec_conflicts.length > 0) return null
  return comparablePriceCents(component)
}

function choicesFor(options: Iterable<PartOption>, currentId: string, catalogById: ReadonlyMap<string, ComponentOut>): Choice[] {
  return [...options]
    .flatMap((option): Choice[] => {
      // `null` é o que o motor não compara, como o armazenamento; reprovada ou incerta não vira sugestão.
      if (option.component_id === currentId || (option.fit !== 'confirmed' && option.fit !== null)) return []
      const component = catalogById.get(option.component_id)
      const cents = component ? buyableCents(component) : null
      return component && cents !== null ? [{ component, cents, missing: option.missing_component_types }] : []
    })
    .sort((left, right) => left.cents - right.cents)
}

function differenceText(cents: number): string {
  if (cents === 0) return 'Mesmo preço'
  return cents > 0 ? `${formatBRL(cents)} a mais` : `${formatBRL(-cents)} a menos`
}

interface SwapOptionsProps {
  id: string
  row: SheetRow
  componentIds: readonly string[]
  catalogById: ReadonlyMap<string, ComponentOut>
  onChoose: (component: ComponentOut) => void
}

/** O que serve no lugar desta peça sem mexer nas outras, com a diferença de preço. */
export function SwapOptions({ id, row, componentIds, catalogById, onChoose }: SwapOptionsProps) {
  const { fits, failed } = usePartOptionsState(componentIds, row.slot, true)
  const choices = fits ? choicesFor(fits.values(), row.id, catalogById) : []
  const changesPlatform = row.slot === 'cpu' || row.slot === 'motherboard'
  return (
    <div id={id} className={styles.swap} aria-busy={!fits && !failed}>
      {failed ? <p>Não deu para buscar as opções agora. Feche e abra de novo para tentar outra vez.</p> : null}
      {!fits && !failed ? <p>Procurando o que serve…</p> : null}
      {fits && choices.length === 0 ? <p>Nenhuma outra opção do catálogo serve com as peças desta montagem.</p> : null}
      {choices.length > 0 ? (
        <ul className={styles.swapList}>
          {choices.map(({ component, cents, missing }) => (
            <li key={component.id}>
              <button type="button" className={styles.swapOption} onClick={() => onChoose(component)}>
                <span className={styles.swapName}>
                  {component.short_name}
                  {missing.length > 0 ? <span className={styles.rowNote}>Vai precisar de {LIST.format(missing.map((type) => inSentence(CATEGORY_LABELS[type])))} à parte</span> : null}
                </span>
                <span className="num">{row.swapCents === null ? formatBRL(cents) : differenceText(cents - row.swapCents)}</span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
      {fits && row.kit && choices.length > 0 ? <p>Trocar esta peça desfaz o kit. A diferença já conta as outras peças dele compradas avulsas.</p> : null}
      {fits && changesPlatform ? <p>{row.slot === 'cpu' ? 'Outros processadores pedem outra placa-mãe.' : 'Outras placas-mãe pedem outro processador ou outra memória.'}</p> : null}
    </div>
  )
}
