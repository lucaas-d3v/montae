import { BenchAction } from '../features/build/BenchAction'
import { CatalogBrowser } from '../features/catalog/CatalogBrowser'
import { CatalogFreshness } from '../features/catalog/CatalogFreshness'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { useDocumentTitle } from '../lib/useDocumentTitle'

export function Component() {
  useDocumentTitle('Catálogo')
  return (
    <div>
      <header className="page-header">
        <h1>Peças e preços</h1>
      </header>
      <CatalogGate>
        {(data) => (
          <>
            <CatalogFreshness data={data} />
            <CatalogBrowser data={data} renderAction={(component) => <BenchAction component={component} />} />
          </>
        )}
      </CatalogGate>
    </div>
  )
}
