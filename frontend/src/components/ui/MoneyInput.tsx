import type { InputHTMLAttributes, Ref } from 'react'
import { inputClass } from './fieldClasses'
import styles from './MoneyInput.module.css'

interface MoneyInputProps extends Omit<InputHTMLAttributes<HTMLInputElement>, 'onChange' | 'value' | 'type'> {
  value: string
  onChange: (raw: string) => void
  ref?: Ref<HTMLInputElement>
}

/** Entrada monetária em reais; o texto é interpretado por `parseBRLInput` na submissão. */
export function MoneyInput({ value, onChange, className, ref, ...rest }: MoneyInputProps) {
  return (
    <div className={styles.wrapper}>
      <span className={styles.prefix} aria-hidden="true">
        R$
      </span>
      <input
        ref={ref}
        type="text"
        inputMode="decimal"
        autoComplete="off"
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className={[inputClass, styles.input, 'num', className].filter(Boolean).join(' ')}
        {...rest}
      />
    </div>
  )
}
