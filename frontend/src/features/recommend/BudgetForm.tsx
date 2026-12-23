import { useEffect, useRef, useState, type FormEvent } from 'react'
import { Button } from '../../components/ui/Button'
import { Field } from '../../components/ui/Field'
import { MoneyInput } from '../../components/ui/MoneyInput'
import { MAX_BUDGET_CENTS, formatBRL, isPlausibleBudget, parseBRLInput } from '../../lib/money'
import { DEFAULT_BUYING, type Buying } from '../../lib/url'
import styles from './BudgetForm.module.css'

const USES = [
  { work: false, title: 'Jogos', hint: 'O dinheiro vai primeiro para a placa de vídeo.' },
  { work: true, title: 'Estudo e trabalho', hint: 'O dinheiro vai para processador, memória e SSD.' },
] as const

const MODES = [
  { safe: false, title: 'Econômico', hint: 'Menor preço: aceita parceiros das lojas e kits com risco, sempre avisados.' },
  { safe: true, title: 'Seguro', hint: 'Só o que a própria loja vende. Sai mais caro.' },
] as const

const PRESETS = [200_000, 300_000, 400_000, 800_000] as const

function centsToInput(cents: number | null): string {
  return cents === null ? '' : formatBRL(cents).replace('R$ ', '')
}

interface BudgetFormProps {
  budgetCents: number | null
  onSubmit: (cents: number) => void
  busy?: boolean
  /** Erro do backend associado ao campo. */
  serverError?: string | null
  submitLabel?: string
  buying?: Buying
  /** Sem ele, o modo e a forma de pagamento não aparecem. */
  onBuying?: (buying: Buying) => void
  /** Já há um resultado na tela: no celular, as opções cabem em uma linha, que abre com um toque. */
  compact?: boolean
}

export function BudgetForm({ budgetCents, onSubmit, busy = false, serverError = null, submitLabel = 'Montar meu PC', buying = DEFAULT_BUYING, onBuying, compact = false }: BudgetFormProps) {
  const [text, setText] = useState(() => centsToInput(budgetCents))
  const [open, setOpen] = useState(false)
  const [localError, setLocalError] = useState<string | null>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const error = localError ?? serverError

  const [syncedBudget, setSyncedBudget] = useState(budgetCents)
  if (syncedBudget !== budgetCents) {
    setSyncedBudget(budgetCents)
    setText(centsToInput(budgetCents))
    setLocalError(null)
  }

  // A escolha marca na hora do toque, sem esperar o endereço da página mudar.
  const [chosen, setChosen] = useState(buying)
  const [synced, setSynced] = useState(buying)
  if (synced.pix !== buying.pix || synced.safe !== buying.safe || synced.work !== buying.work) {
    setSynced(buying)
    setChosen(buying)
  }
  const choose = (next: Buying) => {
    setChosen(next)
    onBuying?.(next)
  }

  useEffect(() => {
    if (error) inputRef.current?.focus()
  }, [error])

  const submit = (event: FormEvent) => {
    event.preventDefault()
    const cents = parseBRLInput(text)
    if (cents === null) {
      setLocalError('Informe um valor em reais, como 3000, 3.000 ou 3.000,00.')
      return
    }
    if (!isPlausibleBudget(cents)) {
      setLocalError(cents === 0 ? 'Digite um valor maior que zero.' : `Confira os zeros: o limite aqui é ${formatBRL(MAX_BUDGET_CENTS).replace(',00', '')}.`)
      return
    }
    setLocalError(null)
    onSubmit(cents)
  }

  return (
    // `action` e `name` valem para quem envia antes de o React carregar: a página do orçamento lê `valor`.
    <form className={styles.form} data-collapsed={compact && !open ? true : undefined} action="/montar/orcamento" onSubmit={submit} noValidate aria-label="Orçamento da montagem">
      <div className={styles.row}>
        <Field label="Quanto você pretende gastar?" error={error} className={styles.field}>
          {({ id, describedBy, invalid }) => (
            <MoneyInput ref={inputRef} id={id} name="valor" value={text} onChange={setText} aria-describedby={describedBy} aria-invalid={invalid} placeholder="3.000" />
          )}
        </Field>
        <Button type="submit" variant="primary" size="lg" disabled={busy} className={styles.submit}>
          {busy ? 'Montando…' : submitLabel}
        </Button>
      </div>
      <div className={styles.presets}>
        <span className={styles.presetsLabel} id="atalhos-orcamento">
          Ou escolha um valor
        </span>
        <div className="row" role="group" aria-labelledby="atalhos-orcamento">
          {PRESETS.map((cents) => (
            <Button
              key={cents}
              size="sm"
              aria-pressed={budgetCents === cents}
              onClick={() => {
                setLocalError(null)
                setText(centsToInput(cents))
                onSubmit(cents)
              }}
            >
              <span className="num">{formatBRL(cents).replace(',00', '')}</span>
            </Button>
          ))}
        </div>
      </div>
      {onBuying && compact ? (
        <button type="button" className={styles.summary} aria-expanded={open} aria-controls="opcoes-orcamento" onClick={() => setOpen(!open)}>
          <span>{[USES.find((use) => use.work === chosen.work)?.title, MODES.find((mode) => mode.safe === chosen.safe)?.title, chosen.pix ? 'no PIX' : 'no cartão'].join(', ')}</span>
          <span className={styles.change}>{open ? 'Fechar' : 'Mudar'}</span>
        </button>
      ) : null}
      {onBuying ? (
        <div id="opcoes-orcamento" className={styles.options}>
          <fieldset className={styles.modes}>
            <legend className={styles.presetsLabel}>Para que é o PC?</legend>
            {USES.map((use) => (
              <label key={use.title} className={styles.mode} data-checked={chosen.work === use.work}>
                <input type="radio" name="uso" value={use.work ? 'trabalho' : 'jogos'} checked={chosen.work === use.work} onChange={() => choose({ ...chosen, work: use.work })} />
                <span>
                  {use.title}
                  <span className={styles.hint}>{use.hint}</span>
                </span>
              </label>
            ))}
          </fieldset>
          <fieldset className={styles.modes}>
            <legend className={styles.presetsLabel}>Como prefere comprar?</legend>
            {MODES.map((mode) => (
              <label key={mode.title} className={styles.mode} data-checked={chosen.safe === mode.safe}>
                <input type="radio" name="modo" value={mode.safe ? 'seguro' : 'economico'} checked={chosen.safe === mode.safe} onChange={() => choose({ ...chosen, safe: mode.safe })} />
                <span>
                  {mode.title}
                  <span className={styles.hint}>{mode.hint}</span>
                </span>
              </label>
            ))}
          </fieldset>
          <label className={styles.pix}>
            <input type="checkbox" name="pagar" value="pix" checked={chosen.pix} onChange={(event) => choose({ ...chosen, pix: event.target.checked })} />
            <span>
              Vou pagar no PIX
              <span className={styles.hint}>A conta usa o desconto à vista das lojas que informam um.</span>
            </span>
          </label>
        </div>
      ) : null}
    </form>
  )
}
