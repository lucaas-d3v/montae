import type { ComponentOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { formatDateBR } from '../../lib/dates'
import { PRICE_STATE_LABELS, componentPrice, formatMoney, priceStateOf, priceStateText } from './price'
import styles from './PriceTag.module.css'

interface PriceTagProps {
  component: ComponentOut
}

/** Preço em destaque com loja, data de observação e estado. Sem preço, diz exatamente isso. */
export function PriceTag({ component }: PriceTagProps) {
  const price = componentPrice(component)
  if (!price) {
    return (
      <div className={styles.tag}>
        <p className={styles.none}>Sem preço registrado.</p>
      </div>
    )
  }
  const state = priceStateOf(price)
  const stateLabel = PRICE_STATE_LABELS[state]
  return (
    <div className={styles.tag}>
      <p className={`${styles.amount} num`}>{formatMoney(price.cents, price.currency)}</p>
      <p className={styles.meta}>
        {price.store ? <span>{price.store}</span> : null}
        {price.observedIso && state !== 'aging' ? <span> · observado em {formatDateBR(price.observedIso)}</span> : null}
      </p>
      <Badge tone={stateLabel.tone}>{priceStateText(state, price.observedIso)}</Badge>
    </div>
  )
}
