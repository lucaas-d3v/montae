import type { BuildConfigOut, ComponentOut, ReviewCandidateOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { Button } from '../../components/ui/Button'
import { Disclosure } from '../../components/ui/Disclosure'
import { Icon } from '../../components/ui/Icon'
import { StatusPill } from '../../components/ui/StatusPill'
import { COMPAT_LABELS, FINANCIAL_LABELS, PSU_LABELS, RECOMMENDATION_LABELS } from '../../lib/labels'
import { formatBRL } from '../../lib/money'
import { configEyebrow, configLabel, countBenchMatches } from './configHelpers'
import type { BuildSlots } from '../build/buildReducer'
import { ConfigSlots } from './ConfigSlots'
import { ConfigWhy, ReviewReasons } from './ConfigWhy'
import styles from './ConfigCard.module.css'

function isReview(config: BuildConfigOut): config is ReviewCandidateOut {
  return 'review_reasons' in config
}

function shortCpuName(config: BuildConfigOut): string {
  return config.cpu.name.replace(/^Processador\s+/i, '')
}

interface ConfigCardProps {
  config: BuildConfigOut | ReviewCandidateOut
  /** Posição na lista completa, para identificar a opção. */
  position: number
  budgetCents: number
  catalogById: ReadonlyMap<string, ComponentOut>
  bench: BuildSlots
  expanded: boolean
  onToggleExpanded: (open: boolean) => void
  compareSelected: boolean
  compareDisabled: boolean
  onToggleCompare: () => void
  onApply: () => void
}

export function ConfigCard({
  config,
  position,
  budgetCents,
  catalogById,
  bench,
  expanded,
  onToggleExpanded,
  compareSelected,
  compareDisabled,
  onToggleCompare,
  onApply,
}: ConfigCardProps) {
  const total = config.total_price_cents
  const difference = total !== null ? budgetCents - total : null
  const benchCount = Object.keys(bench).length
  const matches = benchCount > 0 ? countBenchMatches(config, bench) : 0
  const label = configLabel(config, position)

  return (
    <article className={styles.card} data-status={config.recommendation_status} data-expanded={expanded} aria-label={label}>
      <header className={styles.header}>
        <div className={styles.identity}>
          <div className="row">
            <span className={`${styles.position} mono`}>{configEyebrow(config, position)}</span>
            <StatusPill status={RECOMMENDATION_LABELS[config.recommendation_status]} variant="short" />
          </div>
          <h3 className={styles.title}>{shortCpuName(config)}</h3>
        </div>
        <div className={styles.price}>
          {total !== null ? (
            <>
              <p className={styles.priceLabel}>Total pelos preços registrados</p>
              <p className={`${styles.total} num`}>{formatBRL(total)}</p>
              {config.price_notice ? (
                <p className={styles.priceNotice}>
                  <Icon name="alert" size={14} /> {config.price_notice}
                </p>
              ) : null}
              {difference !== null ? (
                <p className={`${styles.difference} num`} data-over={difference < 0}>
                  {difference >= 0 ? `Sobram ${formatBRL(difference)} do orçamento` : `Excede o orçamento em ${formatBRL(-difference)}`}
                </p>
              ) : null}
            </>
          ) : (
            <>
              <p className={styles.priceLabel}>Custo indeterminado</p>
              <p className={`${styles.subtotal} num`}>Subtotal conhecido: {formatBRL(config.known_subtotal_cents)}</p>
            </>
          )}
        </div>
      </header>

      <div className={styles.statuses}>
        <StatusPill status={COMPAT_LABELS[config.compatibility]} />
        <StatusPill status={PSU_LABELS[config.psu_adequacy]} />
        <StatusPill status={FINANCIAL_LABELS[config.financial_status]} />
      </div>

      <ConfigSlots config={config} catalogById={catalogById} />

      {isReview(config) ? (
        <div className={styles.review}>
          <h4 className={styles.reviewTitle}>Por que está em revisão</h4>
          <ReviewReasons reasons={config.review_reasons} catalogById={catalogById} />
        </div>
      ) : null}

      <div className={styles.actions}>
        <Button size="sm" variant="primary" icon="bench" onClick={onApply} aria-label={`Levar para a bancada: ${label}`}>
          Levar para a bancada
        </Button>
        <Button size="sm" icon="compare" aria-pressed={compareSelected} disabled={compareDisabled && !compareSelected} onClick={onToggleCompare} aria-label={`${compareSelected ? 'Na comparação' : 'Comparar'}: ${label}`}>
          {compareSelected ? 'Na comparação' : 'Comparar'}
        </Button>
        {benchCount > 0 ? (
          <Badge tone={matches > 0 ? 'primary' : 'neutral'}>
            {matches} de {benchCount} {benchCount === 1 ? 'peça da bancada coincide' : 'peças da bancada coincidem'}
          </Badge>
        ) : null}
      </div>

      <Disclosure summary="Por que esta configuração?" open={expanded} onToggle={onToggleExpanded}>
        <ConfigWhy config={config} catalogById={catalogById} />
      </Disclosure>
    </article>
  )
}
