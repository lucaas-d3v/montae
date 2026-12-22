import { useEffect, useRef, useState, type FormEvent } from 'react'
import { Button } from '../../components/ui/Button'
import { Field } from '../../components/ui/Field'
import { MoneyInput } from '../../components/ui/MoneyInput'
import { MAX_BUDGET_CENTS, formatBRL, isPlausibleBudget, parseBRLInput } from '../../lib/money'
import styles from './BudgetForm.module.css'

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
  payWithPix?: boolean
  /** Sem ele, a escolha de pagamento não aparece. */
  onPayWithPix?: (pix: boolean) => void
}

export function BudgetForm({ budgetCents, onSubmit, busy = false, serverError = null, submitLabel = 'Montar meu PC', payWithPix = false, onPayWithPix }: BudgetFormProps) {
  const [text, setText] = useState(() => centsToInput(budgetCents))
  const [localError, setLocalError] = useState<string | null>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const error = localError ?? serverError

  const [syncedBudget, setSyncedBudget] = useState(budgetCents)
  if (syncedBudget !== budgetCents) {
    setSyncedBudget(budgetCents)
    setText(centsToInput(budgetCents))
    setLocalError(null)
  }

  // A caixa marca na hora do toque, sem esperar o endereço da página mudar.
  const [pix, setPix] = useState(payWithPix)
  const [syncedPix, setSyncedPix] = useState(payWithPix)
  if (syncedPix !== payWithPix) {
    setSyncedPix(payWithPix)
    setPix(payWithPix)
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
    <form className={styles.form} onSubmit={submit} noValidate aria-label="Orçamento da montagem">
      <div className={styles.row}>
        <Field label="Quanto você pretende gastar?" error={error} className={styles.field}>
          {({ id, describedBy, invalid }) => (
            <MoneyInput ref={inputRef} id={id} value={text} onChange={setText} aria-describedby={describedBy} aria-invalid={invalid} placeholder="3.000" />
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
      {onPayWithPix ? (
        <label className={styles.pix}>
          <input type="checkbox" checked={pix} onChange={(event) => {
            setPix(event.target.checked)
            onPayWithPix(event.target.checked)
          }} />
          <span>
            Vou pagar no PIX
            <span className={styles.pixHint}>A conta usa o desconto à vista das lojas que informam um.</span>
          </span>
        </label>
      ) : null}
    </form>
  )
}
