import { useEffect } from 'react'
import { entryTitle } from './entry'

const BASE = 'Montaê'

export function useDocumentTitle(title: string | null): void {
  useEffect(() => {
    document.title = entryTitle() ?? (title ? `${title} · ${BASE}` : `${BASE}: monte seu PC com inteligência`)
  }, [title])
}
