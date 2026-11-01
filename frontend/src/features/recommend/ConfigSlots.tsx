import { Link } from 'react-router-dom'
import type { BuildConfigOut, ComponentOut } from '../../api/dto'
import { Icon, type IconName } from '../../components/ui/Icon'
import { CATEGORY_LABELS } from '../../lib/labels'
import { formatMoney } from '../catalog/price'
import { configSlotRows } from './configHelpers'
import styles from './ConfigSlots.module.css'

interface ConfigSlotsProps {
  config: BuildConfigOut
  /** Catálogo em memória; os componentes de uma montagem vêm da API sem preço individual. */
  catalogById: ReadonlyMap<string, ComponentOut>
}

export function ConfigSlots({ config, catalogById }: ConfigSlotsProps) {
  return (
    <ul className={styles.grid} aria-label="Componentes da configuração">
      {configSlotRows(config).map((row) => (
        <li key={row.slot} className={styles.slot}>
          <Icon name={row.slot as IconName} size={18} className={styles.icon} />
          <div className={styles.body}>
            <p className={styles.label}>{CATEGORY_LABELS[row.slot]}</p>
            {row.components.length === 0 ? (
              <p className={styles.none}>Não incluída: o processador documenta gráficos integrados.</p>
            ) : (
              row.components.map((component) => {
                const entry = catalogById.get(component.id)
                return (
                  <div key={component.id}>
                    <Link className={styles.name} to={`/catalogo/${encodeURIComponent(component.id)}`}>
                      {component.name}
                    </Link>
                    {entry ? (
                      <p className={`${styles.price} num`}>
                        {entry.price_cents !== null && entry.price_currency ? (
                          <>
                            {formatMoney(entry.price_cents, entry.price_currency)}
                            {entry.price_store ? ` · ${entry.price_store}` : ''}
                          </>
                        ) : (
                          'Sem preço registrado.'
                        )}
                      </p>
                    ) : null}
                  </div>
                )
              })
            )}
          </div>
        </li>
      ))}
    </ul>
  )
}
