import { useState, type ReactNode } from 'react'
import { createBuildStore, type BuildStore } from './buildStore'
import { BuildContext } from './useBuild'

export function BuildProvider({ children, store }: { children: ReactNode; store?: BuildStore }) {
  const [value] = useState(() => store ?? createBuildStore())
  return <BuildContext.Provider value={value}>{children}</BuildContext.Provider>
}
