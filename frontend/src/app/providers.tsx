import type { ReactNode } from 'react'
import { BuildProvider } from '../features/build/BuildProvider'

export function Providers({ children }: { children: ReactNode }) {
  return <BuildProvider>{children}</BuildProvider>
}
