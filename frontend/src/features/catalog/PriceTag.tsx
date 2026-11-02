import type { ComponentOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { PRICE_STATE_LABELS, componentPrice, formatMoney, priceStateOf } from './price'
import { provenanceInline } from './provenance'
import styles from './PriceTag.module.css'

interface PriceTagProps {
  component: ComponentOut
  maxAgeDays: number
  now?: Date
}

/** Preço em destaque com loja, origem, data da verificação e estado. Sem preço, diz exatamente isso. */
export function PriceTag({ component, maxAgeDays, now }: PriceTagProps) {
  const price = componentPrice(component)
  if (!price) {
    return (
      <div className={styles.tag}>
        <p className={styles.none}>Sem preço registrado.</p>
      </div>
    )
  }
  const state = priceStateOf(price, maxAgeDays, now)
  const stateLabel = PRICE_STATE_LABELS[state]
  return (
    <div className={styles.tag}>
      <p className={`${styles.amount} num`}>{formatMoney(price.cents, price.currency)}</p>
      <p className={styles.meta}>
        {price.store ? <span>{price.store}</span> : null}
        <span>
          {price.store ? ' · ' : ''}
          {provenanceInline(component.price_origin, price.observedIso)}
        </span>
      </p>
      <Badge tone={stateLabel.tone}>{stateLabel.label}</Badge>
    </div>
  )
}
