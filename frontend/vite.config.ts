import react from '@vitejs/plugin-react'
import { defineConfig, loadEnv } from 'vite'

// Em desenvolvimento e no preview, /api, /health e /r/ são encaminhados ao backend Rust na mesma origem.
// VITE_PROXY_TARGET aponta o proxy para outra instância, como o backend sem catálogo dos testes E2E.
const proxyTarget = process.env.VITE_PROXY_TARGET ?? 'http://127.0.0.1:8080'
const proxy = { '/api': proxyTarget, '/health': proxyTarget, '/r/': proxyTarget }

export default defineConfig(({ command, mode }) => {
  if (command === 'build' && !loadEnv(mode, process.cwd(), 'VITE_').VITE_API_BASE) {
    console.warn('\nAviso: VITE_API_BASE não definida; o build chamará a API na mesma origem. Em hospedagem separada, defina a URL da API no ambiente de build.\n')
  }
  return {
    plugins: [react()],
    server: { proxy },
    preview: { proxy },
  }
})
