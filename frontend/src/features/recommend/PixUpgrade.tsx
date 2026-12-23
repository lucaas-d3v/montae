import type { PixUpgradeOut } from '../../api/dto'
import { Button } from '../../components/ui/Button'
import { formatBRL } from '../../lib/money'
import { riskText, upgradeGains, upgradeLosses, wholeReais } from './pickSummary'
import styles from './NextUpgrade.module.css'

/** O mesmo valor compra mais no PIX: não custa nada a mais, então vem no lugar do próximo passo. */
export function PixUpgrade({ upgrade, budgetCents, onPayWithPix }: { upgrade: PixUpgradeOut; budgetCents: number; onPayWithPix: () => void }) {
  const { config } = upgrade
  if (config.total_price_cents === null) return null
  const gains = upgradeGains(upgrade)
  return (
    <section className={styles.step} aria-labelledby="titulo-no-pix">
      <div>
        <h2 id="titulo-no-pix" className={styles.title}>
          {gains ? `No PIX, os mesmos ${wholeReais(budgetCents)} levam ${gains}` : `No PIX, ${wholeReais(budgetCents)} já bastam`}
        </h2>
        <p className={styles.text}>
          {[riskText(config), `${config.owned_component_ids.length > 0 ? 'Falta comprar' : 'O PC completo sai por'} ${formatBRL(config.total_price_cents)} no PIX.`, upgradeLosses(upgrade)].filter(Boolean).join(' ')}
        </p>
      </div>
      <Button onClick={onPayWithPix}>Ver no PIX</Button>
    </section>
  )
}
