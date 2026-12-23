import { Link } from 'react-router-dom'
import type { ComponentOut } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { Button } from '../../components/ui/Button'
import { CATEGORY_LABELS, inSentence } from '../../lib/labels'
import { biosNotice, driverNotice, lengthNotice, pairNotice, pairingNotice } from '../../lib/notices'
import type { Slot } from '../../lib/ids'
import type { BuildSlots } from './buildReducer'
import { benchVerdict } from './benchVerdict'
import type { BenchCheck } from './useBenchCheck'
import styles from './BuildPanel.module.css'

const LIST = new Intl.ListFormat('pt-BR', { style: 'long', type: 'conjunction' })

/** O que o motor diz das peças da bancada. Sem resposta, a compatibilidade aparece como não verificada. */
export function BenchCheckResult({ check, byId, parts, owned }: { check: BenchCheck; byId: ReadonlyMap<string, ComponentOut>; parts: BuildSlots; owned: readonly Slot[] }) {
  if (check.status === 'idle') return null
  if (check.status === 'loading') {
    return (
      <Alert tone="neutral" live="none">
        Conferindo as peças…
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
        O servidor não respondeu agora. Suas peças continuam na bancada.
      </Alert>
    )
  }
  const { data } = check
  const verdict = benchVerdict(data)
  const name = (slot: Slot) => byId.get(parts[slot] ?? '')?.short_name ?? inSentence(CATEGORY_LABELS[slot])
  const notices = [
    biosNotice(data.cpu_support, owned.includes('motherboard')),
    pairingNotice(data.gpu_outpaces_cpu, name('gpu'), name('cpu'), owned.includes('gpu')),
    owned.includes('gpu') ? null : driverNotice(byId.get(parts.gpu ?? '')?.specs['driver_support'], name('gpu')),
    pairNotice(Boolean(byId.get(parts.ram ?? '')?.pair_of), owned.includes('ram')),
    lengthNotice(data.gpu_length_unverified, name('gpu'), name('case'), owned.includes('gpu')),
  ].filter((notice): notice is string => notice !== null)
  const missing = data.missing_component_types.map((type) => inSentence(CATEGORY_LABELS[type]))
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
        {notices.map((notice) => (
          <p key={notice}>{notice}</p>
        ))}
        {data.spec_conflict_component_ids.map((id) => (
          <p key={id}>
            A loja publica dados que se contradizem para <Link to={`/catalogo/${encodeURIComponent(id)}`}>{byId.get(id)?.short_name ?? id}</Link>. Confira antes de comprar.
          </p>
        ))}
        {missing.length > 0 ? <p>Falta escolher: {LIST.format(missing)}.</p> : null}
        <p>
          Não conferimos o tamanho da fonte nem a conexão do armazenamento. <Link to="/como-funciona#compatibilidade">O que é conferido</Link>.
        </p>
      </div>
    </Alert>
  )
}
