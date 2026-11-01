/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** URL base da API. Vazia ou ausente: mesma origem, atendida pelo proxy do Vite em desenvolvimento. */
  readonly VITE_API_BASE?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}
