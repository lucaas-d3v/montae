import { useMemo, useState } from 'react'
import { useNavigate, useSearchParams } from 'react-router-dom'
import type { ComponentOut, MountCheckResponse } from '../api/dto'
import { Alert } from '../components/ui/Alert'
import { Button, ButtonLink } from '../components/ui/Button'
import { EmptyState } from '../components/ui/EmptyState'
import { BenchCheckResult } from '../features/build/BenchCheckResult'
import { benchVerdict } from '../features/build/benchVerdict'
import { benchIds, benchOwnedIds, benchToBuyIds, normalizeOwned, type BuildSlots } from '../features/build/buildReducer'
import { useBenchCheck } from '../features/build/useBenchCheck'
import { useBuildDispatch } from '../features/build/useBuild'
import { CatalogGate, CatalogSkeleton } from '../features/catalog/CatalogGate'
import { catalogWithPix } from '../features/catalog/price'
import { PickSheet } from '../features/recommend/PickSheet'
import { isSlot, type Slot } from '../lib/ids'
import { isPlausibleBudget } from '../lib/money'
import { listPath, readIds, readInt, readPix, recommendPath } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './PartsList.module.css'

/** As peças do link, uma por categoria. Id que saiu do catálogo é contado, e não some calado. */
function partsFrom(params: URLSearchParams, byId: ReadonlyMap<string, ComponentOut>): { slots: BuildSlots; owned: Slot[]; gone: number } {
  const slots: BuildSlots = {}
  const owned: Slot[] = []
  let gone = 0
  for (const [key, isOwned] of [['pecas', false], ['ja_tenho', true]] as const) {
    for (const id of readIds(params, key)) {
      const type = byId.get(id)?.component_type
      if (type === undefined) gone += 1
      else if (isSlot(type) && slots[type] === undefined) {
        slots[type] = id
        if (isOwned) owned.push(type)
      }
    }
  }
  return { slots, owned: normalizeOwned(slots, owned), gone }
}

function List({ byId }: { byId: ReadonlyMap<string, ComponentOut> }) {
  const [params] = useSearchParams()
  const payWithPix = readPix(params)
  const priced = useMemo(() => (payWithPix ? catalogWithPix(byId) : byId), [byId, payWithPix])
  const navigate = useNavigate()
  const dispatch = useBuildDispatch()
  const { slots, owned, gone } = useMemo(() => partsFrom(params, byId), [params, byId])
  const linkBudget = readInt(params, 'orcamento')
  const budgetCents = linkBudget !== null && isPlausibleBudget(linkBudget) ? linkBudget : null
  const ids = benchIds(slots)
  const toBuy = benchToBuyIds(slots, owned)
  const ownedIds = benchOwnedIds(slots, owned)
  const check = useBenchCheck(ids, ownedIds, payWithPix)

  // Durante a consulta de uma troca, a folha anterior continua na tela.
  const [last, setLast] = useState<MountCheckResponse | null>(null)
  if (check.status === 'ready' && check.data !== last) setLast(check.data)
  const config = check.status === 'ready' ? check.data.config : check.status === 'loading' ? (last?.config ?? null) : null
  const verdict = check.status === 'ready' && check.data.config ? benchVerdict(check.data) : null

  const edit = () => {
    dispatch({ type: 'loadParts', slots, owned, label: 'Lista' })
    if (budgetCents !== null) dispatch({ type: 'setBudget', budgetCents })
    void navigate('/montar/pecas')
  }

  const goneNotice =
    gone > 0 ? (
      <Alert tone="warning" live="none" title={gone === 1 ? 'Uma peça desta lista saiu do catálogo' : `${gone} peças desta lista saíram do catálogo`}>
        O restante continua aqui.
      </Alert>
    ) : null

  if (ids.length === 0) {
    return (
      <>
        {goneNotice}
        <EmptyState icon="search" title="Esta lista está vazia" description="O link pode estar incompleto. Diga quanto quer gastar e a gente monta uma." actions={<ButtonLink to="/montar/orcamento">Montar por orçamento</ButtonLink>} />
      </>
    )
  }
  return (
    <>
      {goneNotice}
      {verdict && verdict.tone !== 'success' ? (
        <Alert tone={verdict.tone} live="none" title={verdict.title}>
          {verdict.items.map((item) => (
            <p key={item.key}>
              <strong>{item.label}:</strong> {item.text}
            </p>
          ))}
        </Alert>
      ) : null}
      {config ? (
        <div aria-busy={check.status === 'loading'}>
          <PickSheet
            title="Lista de compras"
            config={config}
            budgetCents={budgetCents}
            catalogById={priced}
            payWithPix={payWithPix}
            onEdit={edit}
            onSwap={(nextToBuy, nextOwned) => void navigate(listPath(nextToBuy, nextOwned, budgetCents, payWithPix), { preventScrollReset: true })}
          />
        </div>
      ) : check.status === 'loading' ? (
        <CatalogSkeleton />
      ) : (
        <>
          <BenchCheckResult check={check} byId={byId} parts={slots} owned={owned} />
          <div className="row">
            {check.status === 'ready' && check.data.compatibility !== 'incompatible' ? <ButtonLink variant="primary" to={recommendPath(budgetCents, toBuy, ownedIds, payWithPix)}>Completar a montagem</ButtonLink> : null}
            <Button onClick={edit}>Editar na bancada</Button>
          </div>
        </>
      )}
    </>
  )
}

export function Component() {
  useDocumentTitle('Sua lista de peças')
  return (
    <div className="container page">
      <div className={styles.page}>
        <header className="page-header">
          <h1>Sua lista de peças</h1>
        </header>
        <CatalogGate>{(_data, byId) => <List byId={byId} />}</CatalogGate>
      </div>
    </div>
  )
}
