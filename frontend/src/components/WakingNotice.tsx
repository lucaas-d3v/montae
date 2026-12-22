import { useEffect, useState } from 'react'

const NOTICE_AFTER_MS = 3_000

/** Aparece quando a resposta demora: no plano gratuito o servidor dorme e volta em cerca de um minuto. */
export function WakingNotice() {
  const [visible, setVisible] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setVisible(true), NOTICE_AFTER_MS)
    return () => clearTimeout(timer)
  }, [])
  return (
    <p role="status" className="text-secondary text-sm">
      {visible ? 'Acordando o servidor. Na primeira visita isso leva até um minuto.' : ''}
    </p>
  )
}
