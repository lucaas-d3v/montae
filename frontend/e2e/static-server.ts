/**
 * Sobe o site estático em duas origens e a porta de entrada da API em uma terceira, repassando ao backend real.
 * Para `SLEEPY_SITE_ORIGIN`, a API está dormindo: tudo espera `WAKE_MS` desde a primeira chamada, como no plano gratuito.
 * `POST /__dormir` faz a API dormir de novo.
 */
import { createReadStream } from 'node:fs'
import { createServer, request as httpRequest } from 'node:http'
import { extname, join, resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { API_GATEWAY, GUIDE_API, SITE_ORIGIN, SLEEPY_SITE_ORIGIN, WAKE_MS, fileExists, guideHeaders, resolveFile } from './static-host.ts'

const root = resolve(process.argv[2] ?? 'dist')
const backend = process.env['STATIC_E2E_BACKEND'] ?? 'http://127.0.0.1:18080'
const port = (origin: string) => Number(new URL(origin).port)

const TYPES: Record<string, string> = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png',
  '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8', '.xml': 'application/xml',
}
const headers = guideHeaders().map((header) => {
  if (header.path !== '/*') throw new Error(`caminho de header não simulado: ${header.path}`)
  return [header.name, header.value.replaceAll(GUIDE_API, API_GATEWAY)] as const
})
const exists = fileExists(root)

const site = () =>
  createServer((req, res) => {
    for (const [name, value] of headers) res.setHeader(name, value)
    const file = resolveFile(decodeURIComponent(new URL(req.url ?? '/', SITE_ORIGIN).pathname), exists, [], true)
    if (!file) {
      res.writeHead(404, { 'content-type': TYPES['.html'] })
      createReadStream(join(root, '404.html')).pipe(res)
      return
    }
    res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' })
    createReadStream(join(root, file)).pipe(res)
  })

let awakeAt: number | null = null

const gateway = createServer(async (req, res) => {
  if (req.method === 'POST' && req.url === '/__dormir') {
    awakeAt = null
    res.writeHead(204).end()
    return
  }
  if (req.headers.origin === SLEEPY_SITE_ORIGIN) {
    awakeAt ??= Date.now() + WAKE_MS
    await sleep(Math.max(0, awakeAt - Date.now()))
  }
  const upstream = httpRequest(new URL(req.url ?? '/', backend), { method: req.method, headers: req.headers }, (response) => {
    res.writeHead(response.statusCode ?? 502, response.headers)
    response.pipe(res)
  })
  upstream.on('error', () => res.destroy())
  req.pipe(upstream)
})

gateway.listen(port(API_GATEWAY), '127.0.0.1')
site().listen(port(SLEEPY_SITE_ORIGIN), '127.0.0.1')
site().listen(port(SITE_ORIGIN), '127.0.0.1')
