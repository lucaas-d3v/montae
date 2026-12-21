import { Outlet } from 'react-router-dom'
import styles from './ContentLayout.module.css'

/** Páginas sem bancada: início, como funciona, institucionais e página não encontrada. */
export function ContentLayout() {
  return (
    <main id="conteudo" tabIndex={-1} className={styles.main}>
      <Outlet />
    </main>
  )
}
