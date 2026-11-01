import type { ReactNode } from 'react'
import { Link } from 'react-router-dom'
import type { ComponentOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { Icon } from '../../components/ui/Icon'
import { CATEGORY_LABELS, HEADLINE_SPECS, PLATFORM_LABELS, specLabel, specValue } from '../../lib/labels'
import { ComponentImage } from './ComponentImage'
import { PriceTag } from './PriceTag'
import styles from './ComponentCard.module.css'

interface ComponentCardProps {
  component: ComponentOut
  maxAgeDays: number
  action?: ReactNode
  now?: Date
}

function headlineSpecs(component: ComponentOut): Array<{ key: string; label: string; value: string }> {
  return HEADLINE_SPECS[component.component_type]
    .flatMap((key) => {
      const value = component.specs[key]
      return value ? [{ key, label: specLabel(key), value: specValue(key, value) }] : []
    })
    .filter((item) => item.value.length <= 32)
}

/** Linha densa de catálogo: identificação, dados principais, preço e ação. */
export function ComponentCard({ component, maxAgeDays, action, now }: ComponentCardProps) {
  const specs = headlineSpecs(component)
  const platform = component.platform !== 'unknown' ? PLATFORM_LABELS[component.platform] : null
  const meta = [component.brand, CATEGORY_LABELS[component.component_type], component.socket, platform].filter(Boolean)
  return (
    <article className={styles.card}>
      <ComponentImage type={component.component_type} size={72} className={styles.image} />
      <div className={styles.main}>
        <h3 className={styles.name}>
          <Link to={`/catalogo/${encodeURIComponent(component.id)}`}>{component.name}</Link>
        </h3>
        <p className={styles.meta}>{meta.join(' · ')}</p>
        {specs.length > 0 ? (
          <ul className={styles.specs}>
            {specs.map((item) => (
              <li key={item.key}>
                <span className={styles.specLabel}>{item.label}</span> {item.value}
              </li>
            ))}
          </ul>
        ) : null}
        {component.spec_conflicts.length > 0 ? (
          <Badge tone="warning" className={styles.conflict}>
            <Icon name="alert" size={12} /> Conflito de especificação registrado
          </Badge>
        ) : null}
      </div>
      <div className={styles.side}>
        <PriceTag component={component} maxAgeDays={maxAgeDays} now={now} />
        {action ? <div className={styles.action}>{action}</div> : null}
      </div>
    </article>
  )
}
