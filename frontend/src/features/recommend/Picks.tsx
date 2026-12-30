import { useId, useRef, type KeyboardEvent } from 'react'
import type { BuildConfigOut, ComponentOut, PickKind, PickOut } from '../../api/dto'
import { Disclosure } from '../../components/ui/Disclosure'
import { Icon } from '../../components/ui/Icon'
import { ConfigWhy } from './ConfigWhy'
import { PickSheet } from './PickSheet'
import { PICK_LABELS, pickTitle, wholeReais } from './pickSummary'
import type { Buying } from '../../lib/url'
import styles from './Picks.module.css'

interface PicksProps {
  picks: readonly PickOut[]
  selected: PickKind | null
  budgetCents: number
  catalogById: ReadonlyMap<string, ComponentOut>
  buying: Buying
  onSelect: (kind: PickKind) => void
  onEdit: (config: BuildConfigOut) => void
  onSwap: (toBuy: string[], owned: string[]) => void
}

/** As opções em destaque: abas presas à folha, uma montagem por vez. Sem escolha na URL, abre a melhor. */
export function Picks({ picks, selected, budgetCents, catalogById, buying, onSelect, onEdit, onSwap }: PicksProps) {
  const id = useId()
  const list = useRef<HTMLDivElement>(null)
  const current = picks.find((pick) => pick.kind === selected) ?? picks[picks.length - 1]
  if (!current) return null

  const onKeyDown = (event: KeyboardEvent) => {
    const index = picks.indexOf(current)
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0
    const next = step === 0 ? undefined : picks[(index + step + picks.length) % picks.length]
    if (!next) return
    event.preventDefault()
    onSelect(next.kind)
    list.current?.querySelector<HTMLButtonElement>(`[data-kind="${next.kind}"]`)?.focus()
  }

  return (
    <section aria-label="Opções para o seu orçamento">
      {picks.length > 1 ? (
        <div ref={list} role="tablist" aria-label="Opções para o seu orçamento" className={styles.tabs} onKeyDown={onKeyDown}>
          {picks.map((pick, index) => {
            const active = pick === current
            const base = picks[0]?.config.total_price_cents ?? null
            const total = pick.config.total_price_cents
            // Quanto a mais que a opção mais barata: a escolha fica em reais, não em adjetivos.
            const diff = index > 0 && base !== null && total !== null && total > base ? Math.round((total - base) / 100) * 100 : null
            return (
              <button key={pick.kind} type="button" role="tab" data-kind={pick.kind} id={`${id}-${pick.kind}`} aria-selected={active} aria-controls={`${id}-panel`} tabIndex={active ? 0 : -1} className={styles.tab} onClick={() => onSelect(pick.kind)}>
                <span className={styles.label}>{PICK_LABELS[pick.kind]}</span>
                {pick.config.kit && pick.config.kit.risks.length > 0 ? (
                  <span className={styles.risk}>
                    <Icon name="alert" size={14} /> Tem risco
                  </span>
                ) : null}
                <span className={`${styles.amount} num`}>{pick.config.total_price_cents !== null ? wholeReais(Math.round(pick.config.total_price_cents / 100) * 100) : ''}</span>
                {diff !== null ? <span className={`${styles.diff} num`}>+{wholeReais(diff)}</span> : null}
                <span className={styles.card}>{pick.config.gpu?.short_name ?? (buying.work ? 'Vídeo integrado' : 'Sem placa de vídeo')}</span>
              </button>
            )
          })}
        </div>
      ) : null}
      <div id={`${id}-panel`} role={picks.length > 1 ? 'tabpanel' : undefined} aria-labelledby={picks.length > 1 ? `${id}-${current.kind}` : undefined}>
        <PickSheet key={current.config.id} title={pickTitle(current.kind, budgetCents)} config={current.config} budgetCents={budgetCents} catalogById={catalogById} buying={buying} withoutRisk={current.without_risk} onEdit={() => onEdit(current.config)} onSwap={onSwap} />
      </div>
      <Disclosure summary="Por que essas peças?" className={styles.why}>
        <ConfigWhy config={current.config} catalogById={catalogById} />
      </Disclosure>
    </section>
  )
}
