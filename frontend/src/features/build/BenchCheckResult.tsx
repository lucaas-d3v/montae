import { Link } from 'react-router-dom'
import type { ComponentOut } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { Button } from '../../components/ui/Button'
import { CATEGORY_LABELS } from '../../lib/labels'
import { benchVerdict } from './benchVerdict'
import type { BenchCheck } from './useBenchCheck'
import styles from './BuildPanel.module.css'

const LIST = new Intl.ListFormat('pt-BR', { style: 'long', type: 'conjunction' })

/** O que o motor diz das peças da bancada. Sem resposta, a compatibilidade aparece como não verificada. */
export function BenchCheckResult({ check, byId }: { check: BenchCheck; byId: ReadonlyMap<string, ComponentOut> }) {
  if (check.status === 'idle') return null
  if (check.status === 'loading') {
    return (
      <Alert tone="neutral" live="none">
        Verificando as peças no motor…
      </Alert>
    )
  }
  if (check.status === 'error') {
    return (
      <Alert
        tone="warning"
        live="none"
        title="Compatibilidade não verificada"
        actions={
          <Button size="sm" onClick={check.retry}>
            Verificar de novo
          </Button>
        }
      >
        O motor não respondeu agora. Suas peças continuam na bancada.
      </Alert>
    )
  }
  const { data } = check
  const verdict = benchVerdict(data)
  const missing = data.missing_component_types.map((type) => CATEGORY_LABELS[type].toLowerCase().replace('ram', 'RAM'))
  return (
    <Alert tone={verdict.tone} live="none" title={verdict.title}>
      <div className={styles.verdict}>
        {verdict.items.length > 0 ? (
          <ul className={styles.verdictList}>
            {verdict.items.map((item) => (
              <li key={item.key}>
                <strong>{item.label}:</strong> {item.text}
              </li>
            ))}
          </ul>
        ) : null}
        {data.spec_conflict_component_ids.map((id) => (
          <p key={id}>
            A loja publica dados que se contradizem para <Link to={`/catalogo/${encodeURIComponent(id)}`}>{byId.get(id)?.name ?? id}</Link>. Confira antes de comprar.
          </p>
        ))}
        {missing.length > 0 ? <p>Falta escolher: {LIST.format(missing)}.</p> : null}
        <p>
          O motor não confere tamanho das peças nem conexão do armazenamento. <Link to="/como-funciona#compatibilidade">O que ele verifica</Link>.
        </p>
      </div>
    </Alert>
  )
}
