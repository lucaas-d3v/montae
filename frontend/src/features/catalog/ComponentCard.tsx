import type { ReactNode } from 'react'
import { Link } from 'react-router-dom'
import type { ComponentOut, PartOption } from '../../api/dto'
import { Controls } from '../../components/Kept'
import { Badge } from '../../components/ui/Badge'
import { ExternalLink } from '../../components/ui/ExternalLink'
import { Icon } from '../../components/ui/Icon'
import { HEADLINE_SPECS, checkText, specLabel, specValue } from '../../lib/labels'
import { searchQuery, searchStores } from '../../lib/storeSearch'
import { ComponentImage } from './ComponentImage'
import { PriceTag } from './PriceTag'
import { UnconfirmedNote } from './UnconfirmedNote'
import styles from './ComponentCard.module.css'

interface ComponentCardProps {
  component: ComponentOut
  action?: ReactNode
  /** Como a peça combina com as da bancada, quando há o que comparar. */
  fit?: PartOption | undefined
}

const FITS = {
  confirmed: { tone: 'success', icon: 'check', label: 'Serve na sua montagem' },
  unknown: { tone: 'warning', icon: 'info', label: 'Não deu para confirmar' },
  incompatible: { tone: 'error', icon: 'alert', label: 'Não serve' },
} as const

function FitNote({ option }: { option: PartOption }) {
  if (option.fit === null) return null
  const fit = FITS[option.fit]
  // Quem não serve precisa dizer por quê; os problemas confirmados vêm antes dos dados que faltam.
  const reason = option.problems.find((problem) => problem.status === option.fit)
  return (
    <p className={styles.fit}>
      <Badge tone={fit.tone}>
        <Icon name={fit.icon} size={12} /> {fit.label}
      </Badge>
      {reason ? <span>{checkText(reason.code, reason.reason)}</span> : null}
    </p>
  )
}

function headlineSpecs(component: ComponentOut): Array<{ key: string; label: string; value: string }> {
  return HEADLINE_SPECS[component.component_type]
    .flatMap((key) => {
      const value = component.specs[key]
      return value ? [{ key, label: specLabel(key), value: specValue(key, value) }] : []
    })
    .filter((item) => item.value.length <= 32)
    .slice(0, 2)
}

/** Linha densa de catálogo: identificação, dados principais, preço e ação. */
export function ComponentCard({ component, action, fit }: ComponentCardProps) {
  const specs = headlineSpecs(component)
  // Quem não dá para comprar avulsa e montar hoje aparece com menos destaque.
  const quiet = component.build_status !== null && component.build_status !== 'ready'
  // Não convida a comprar o que não serve na montagem da pessoa.
  const query = fit?.fit === 'incompatible' ? null : searchQuery(component)
  return (
    <article className={`${styles.card} ${quiet ? styles.quiet : ''}`}>
      <ComponentImage component={component} size={72} className={styles.image} />
      <div className={styles.main}>
        <h3 className={styles.name}>
          <Link to={`/catalogo/${encodeURIComponent(component.id)}`}>{component.short_name}</Link>
        </h3>
        {specs.length > 0 ? (
          <ul className={styles.specs}>
            {specs.map((item) => (
              <li key={item.key}>
                <span className={styles.specLabel}>{item.label}</span> {item.value}
              </li>
            ))}
          </ul>
        ) : null}
        {fit ? <FitNote option={fit} /> : null}
        <UnconfirmedNote component={component} className={styles.unconfirmed} />
        {component.spec_conflicts.length > 0 ? (
          <Badge tone="warning" className={styles.conflict}>
            <Icon name="alert" size={12} /> A loja publica dados que se contradizem
          </Badge>
        ) : null}
        {query ? (
          <p className={styles.stores}>
            {searchStores().map((store) => (
              <ExternalLink key={store.name} href={store.href(query)} sponsored aria-label={`Procurar ${component.short_name} na ${store.name} (abre em nova aba)`}>
                {store.name}
              </ExternalLink>
            ))}
          </p>
        ) : null}
      </div>
      <div className={styles.side}>
        <PriceTag component={component} />
        {action ? <div className={styles.action}><Controls>{action}</Controls></div> : null}
      </div>
    </article>
  )
}
