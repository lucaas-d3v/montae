import { useEffect } from 'react'

const BASE = 'Montaê'

export function useDocumentTitle(title: string | null): void {
  useEffect(() => {
    document.title = title ? `${title} · ${BASE}` : `${BASE}: monte seu PC com inteligência`
  }, [title])
}
