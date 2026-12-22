# Executar com Docker Compose

Dois containers em uma rede privada. O Nginx do frontend é o único ponto de entrada.

```text
navegador ──:8088──▶ montae-frontend (Nginx, :8080) ──rede interna──▶ montae-api (axum, :10000)
                     arquivos estáticos e fallback                    sem porta publicada
```

| Caminho | Destino |
| --- | --- |
| `/api`, `/api/*`, `/health` | API |
| `/assets/*` | Arquivo com hash no nome, com cache imutável; 404 se não existir |
| Qualquer outro | Arquivo estático, ou o `.html` da rota gerado no build. Sem arquivo, 404 com a página `404.html` |

`/docs`, `/redoc` e `/openapi.json` não são encaminhados.

## Comandos

Com o daemon do Docker ativo. No Void Linux ele continua sendo iniciado à mão: o Compose não define política de restart,
então nada volta sozinho com o daemon.

```bash
docker compose up -d --build --wait   # constrói, sobe e espera os healthchecks
docker compose ps
docker compose logs -f
docker compose down                   # remove só os containers e as redes deste projeto
```

A aplicação fica em <http://127.0.0.1:8088>. Para usar outra porta:

```bash
MONTAE_HTTP_PORT=9000 docker compose up -d --wait
```

`docker compose build` regrava a tag `montae-api:latest`. Um container criado antes com `docker run` continua na imagem
antiga, que perde a tag, mas não é apagada.

## CORS

O navegador só fala com a própria origem, então `VITE_API_BASE` fica vazia no build e `MONTADOR_CORS_ORIGINS` fica sem
valor. O Nginx ainda remove o header `Origin` antes de encaminhar. Assim, a API não emite headers CORS por este caminho,
nem para as origens de desenvolvimento que ela sempre aceita. Hospedar o frontend em outra origem é o cenário de
`docs/DEPLOY_RENDER.md`, não este.

## Testar

```bash
docker compose up -d --build --wait
cd frontend && npm run test:e2e:docker
```

Roda no navegador toda a suíte E2E contra o Nginx, mais as duas jornadas de `frontend/e2e-docker/`. As instâncias locais
do backend ainda sobem, porque os testes as consultam para comparar valores. O estado "catálogo indisponível" continua
passando pelo `vite preview` (porta 14174).

## Limites

- **Sem TLS.** O Nginx só fala HTTP. Para expor à internet, coloque um terminador TLS à frente. Nesse caso, os
  redirecionamentos 307 de barra final da API sairão com `http://`, porque ela monta o endereço sem considerar o esquema
  público.
- **`Server: nginx` continua na resposta,** sem a versão. Remover o header exige um módulo que a imagem oficial não traz.
