import { Outlet } from 'react-router-dom'
import { BuildPanel } from '../../features/build/BuildPanel'
import styles from './BuildLayout.module.css'

/** Conteúdo + bancada persistente, usado nos fluxos de montagem e no catálogo. */
export function Component() {
  return (
    <div className={`container ${styles.layout}`}>
      <main id="conteudo" tabIndex={-1} className={styles.main}>
        <Outlet />
      </main>
      <BuildPanel />
    </div>
  )
}
