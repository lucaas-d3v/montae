import { useNavigate } from 'react-router-dom'
import { Disclosure } from '../components/ui/Disclosure'
import { BenchAction } from '../features/build/BenchAction'
import { benchIds, benchOwnedIds, benchToBuyIds } from '../features/build/buildReducer'
import { useBuildBudget, useBuildDispatch, useBuildOwned, useBuildSlots } from '../features/build/useBuild'
import { CatalogBrowser } from '../features/catalog/CatalogBrowser'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { BudgetForm } from '../features/recommend/BudgetForm'
import { recommendPath } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './Parts.module.css'

export function Component() {
  useDocumentTitle('Montar por peças')
  const budget = useBuildBudget()
  const slots = useBuildSlots()
  const owned = useBuildOwned()
  const dispatch = useBuildDispatch()
  const navigate = useNavigate()
  const pins = benchIds(slots)
  const toBuy = benchToBuyIds(slots, owned)
  const alreadyOwned = benchOwnedIds(slots, owned)

  const goToRecommendations = (cents: number) => {
    dispatch({ type: 'setBudget', budgetCents: cents })
    void navigate(recommendPath(cents, toBuy, alreadyOwned))
  }

  return (
    <div className={styles.page}>
      <header className="page-header">
        <h1>Montar por peças</h1>
        <p>Escolha as peças que você quer ou já tem. A bancada soma os preços e avisa quando duas peças não funcionam juntas.</p>
      </header>

      <Disclosure summary="Completar o resto por um valor">
        <div className={styles.bridge}>
          <p className="text-secondary text-sm">
            {alreadyOwned.length > 0
              ? 'Diga quanto dá para gastar no que falta comprar. A gente mantém as peças da bancada e completa o resto.'
              : pins.length > 0
                ? 'Diga quanto dá para gastar no PC inteiro. A gente mantém as peças da bancada e completa o resto.'
                : 'Diga quanto dá para gastar e a gente monta o PC inteiro.'}
          </p>
          <BudgetForm budgetCents={budget} onSubmit={goToRecommendations} submitLabel="Completar montagem" />
        </div>
      </Disclosure>

      <CatalogGate>
        {(data) => <CatalogBrowser data={data} includeAll={false} tabsLabel="Tipo de peça" renderAction={(component) => <BenchAction component={component} />} />}
      </CatalogGate>
    </div>
  )
}
