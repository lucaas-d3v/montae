import type { ReactNode } from 'react'
import { Link } from 'react-router-dom'
import type { BuildConfigOut } from '../../api/dto'
import { Button } from '../../components/ui/Button'
import { Panel } from '../../components/ui/Panel'
import { StatusPill } from '../../components/ui/StatusPill'
import { CATEGORY_LABELS, COMPAT_LABELS, FINANCIAL_LABELS, PSU_LABELS } from '../../lib/labels'
import { formatBRL } from '../../lib/money'
import { boxedCoolerName, configEyebrow, configLabel, configSlotRows } from './configHelpers'
import styles from './CompareView.module.css'

export interface CompareEntry {
  config: BuildConfigOut
  position: number
}

interface CompareViewProps {
  entries: readonly CompareEntry[]
  budgetCents: number
  onRemove: (id: string) => void
  onClear: () => void
}

function Row({ title, values, same = false }: { title: string; values: ReactNode[]; same?: boolean }) {
  return (
    <>
      <tr>
        <th colSpan={values.length} scope="colgroup" className={styles.rowTitle}>
          {title}
          {same ? <span className={styles.same}> · igual nas duas</span> : null}
        </th>
      </tr>
      <tr>
        {values.map((value, index) => (
          <td key={index} className={styles.cell} data-same={same}>
            {value}
          </td>
        ))}
      </tr>
    </>
  )
}

function totalText(config: BuildConfigOut): string {
  return config.total_price_cents !== null ? formatBRL(config.total_price_cents) : `Indeterminado (subtotal conhecido: ${formatBRL(config.known_subtotal_cents)})`
}

/** Comparação só no navegador, entre configurações já carregadas. Não usa `/mount/compare` (501). */
export function CompareView({ entries, budgetCents, onRemove, onClear }: CompareViewProps) {
  if (entries.length === 0) return null
  const configs = entries.map((entry) => entry.config)
  const rows = configs.map(configSlotRows)
  const sameBy = (read: (config: BuildConfigOut) => string) => configs.length === 2 && new Set(configs.map(read)).size === 1

  return (
    <Panel
      eyebrow="Comparação no navegador"
      title={entries.length === 2 ? 'Duas configurações lado a lado' : 'Escolha mais uma configuração'}
      tone="elevated"
      aria-label="Comparação de configurações"
      actions={
        <Button size="sm" variant="ghost" onClick={onClear}>
          Limpar
        </Button>
      }
    >
      <p className={styles.notice}>Vale só para esta página: a comparação não fica salva e não é compartilhada.</p>
      <table className={styles.table}>
        <thead>
          <tr>
            {entries.map((entry) => (
              <th key={entry.config.id} scope="col" className={styles.head}>
                <span className="mono">{configEyebrow(entry.config, entry.position)}</span>
                <Button size="sm" variant="ghost" aria-label={`Tirar da comparação: ${configLabel(entry.config, entry.position)}`} onClick={() => onRemove(entry.config.id)}>
                  Tirar
                </Button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <Row
            title={configs.some((config) => config.owned_component_ids.length > 0) ? 'Falta comprar' : 'Preço total'}
            values={configs.map((config) => <span key={config.id} className="num">{totalText(config)}</span>)}
          />
          <Row
            title="Em relação ao orçamento"
            values={configs.map((config) => {
              if (config.total_price_cents === null) return <span key={config.id}>Não calculado</span>
              const difference = budgetCents - config.total_price_cents
              return <span key={config.id} className="num">{difference >= 0 ? `Sobram ${formatBRL(difference)}` : `Excede em ${formatBRL(-difference)}`}</span>
            })}
          />
          <Row title="Compatibilidade" same={sameBy((config) => config.compatibility)} values={configs.map((config) => <StatusPill key={config.id} status={COMPAT_LABELS[config.compatibility]} variant="short" />)} />
          <Row
            title="Adequação da fonte"
            same={sameBy((config) => `${config.psu_adequacy}-${config.psu_assessment.required_watts}-${config.psu_assessment.psu_watts}`)}
            values={configs.map((config) => (
              <span key={config.id} className={styles.stack}>
                <StatusPill status={PSU_LABELS[config.psu_adequacy]} variant="short" />
                <span className="num text-sm text-secondary">
                  {config.psu_assessment.required_watts} W exigidos de {config.psu_assessment.psu_watts ?? '?'} W
                </span>
              </span>
            ))}
          />
          <Row title="Estado financeiro" same={sameBy((config) => config.financial_status)} values={configs.map((config) => <StatusPill key={config.id} status={FINANCIAL_LABELS[config.financial_status]} variant="short" />)} />
          {(rows[0] ?? []).map((row, slotIndex) => {
            const cells = rows.map((list) => list[slotIndex]?.components ?? [])
            const same = configs.length === 2 && cells[0]?.map((c) => c.id).join() === cells[1]?.map((c) => c.id).join() && (row.slot !== 'cooler' || sameBy((config) => boxedCoolerName(config) ?? ''))
            return (
              <Row
                key={row.slot}
                title={CATEGORY_LABELS[row.slot]}
                same={same}
                values={cells.map((components, cellIndex) =>
                  components.length === 0 ? (
                    <span key={cellIndex}>{row.slot === 'cooler' && configs[cellIndex] ? `${boxedCoolerName(configs[cellIndex]) ?? 'Cooler'}, na caixa` : 'Não incluída'}</span>
                  ) : (
                    <span key={cellIndex} className={styles.stack}>
                      {components.map((component) => (
                        <span key={component.id}>
                          <Link to={`/catalogo/${encodeURIComponent(component.id)}`}>{component.short_name}</Link>
                          {configs[cellIndex]?.owned_component_ids.includes(component.id) ? ' · você já tem' : null}
                        </span>
                      ))}
                    </span>
                  ),
                )}
              />
            )
          })}
        </tbody>
      </table>
    </Panel>
  )
}
