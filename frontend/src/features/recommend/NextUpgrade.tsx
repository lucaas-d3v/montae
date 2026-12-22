import type { NextUpgradeOut } from '../../api/dto'
import { Button } from '../../components/ui/Button'
import { formatBRL } from '../../lib/money'
import { riskText, upgradeGains, wholeReais } from './pickSummary'
import styles from './NextUpgrade.module.css'

interface NextUpgradeProps {
  upgrade: NextUpgradeOut
  budgetCents: number
  onSuggest: (cents: number) => void
}

/** O valor sugerido sobe para o real cheio, senão o campo mostraria centavos que ninguém digitou. */
function roundUpToReal(cents: number): number {
  return Math.ceil(cents / 100) * 100
}

export function NextUpgrade({ upgrade, budgetCents, onSuggest }: NextUpgradeProps) {
  const total = budgetCents + upgrade.over_budget_cents
  const target = roundUpToReal(total)
  const risk = riskText(upgrade.config)
  return (
    <section className={styles.step} aria-labelledby="titulo-proximo-passo">
      <div>
        <h2 id="titulo-proximo-passo" className={styles.title}>
          Com mais {formatBRL(upgrade.over_budget_cents)}, dá para levar {upgradeGains(upgrade)}
        </h2>
        <p className={styles.text}>
          {risk ? `${risk} ` : null}
          {upgrade.config.owned_component_ids.length > 0 ? 'Faltaria comprar' : 'O PC completo sairia por'} {formatBRL(total)}. O resto fica igual ou melhor.
        </p>
      </div>
      <Button onClick={() => onSuggest(target)}>Ver com {wholeReais(target)}</Button>
    </section>
  )
}
