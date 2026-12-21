# Implantar a API no Render

A API roda como Web Service Docker no plano gratuito. `Dockerfile`, `.dockerignore` e `render.yaml` ficam na raiz, porque
o catálogo (`data/catalog.json`) está fora de `backend/`.

## Antes de começar

1. Crie um repositório Git remoto, adicione-o como `origin`, faça o commit e o push. O Render só lê o que está no remoto.
   `backend/`, `Dockerfile`, `render.yaml` e `data/catalog.json` precisam estar no commit.
2. Valide a imagem na sua máquina, com o daemon do Docker ativo:

   ```bash
   docker build -t montae-api .
   docker run --rm -p 10000:10000 -e PORT=10000 montae-api
   curl http://127.0.0.1:10000/health
   curl -s http://127.0.0.1:10000/api/v1/catalog/components | head -c 300
   ```

   O log precisa mostrar `catálogo carregado` com `state="loaded"`. Sem catálogo, a API continua no ar para explicar o
   problema, mas `/health` responde 503: o Render não considera o deploy saudável e mantém a versão anterior. Com preços
   vencidos, `/health` responde 200 com `"status":"degraded"`. Veja `docs/process/ATUALIZACAO_PRECOS.md`.

## Criar o serviço

**Pelo Blueprint:** em New > Blueprint, escolha o repositório. O Render lê o `render.yaml` e pede `MONTADOR_CORS_ORIGINS`.

**Manualmente:** em New > Web Service, preencha:

| Campo | Valor |
| --- | --- |
| Name | `montae-api` |
| Language | Docker |
| Branch | a branch enviada ao remoto |
| Region | Virginia (US East) |
| Root Directory | vazio |
| Dockerfile Path | `./Dockerfile` |
| Docker Build Context Directory | `.` |
| Docker Command | vazio |
| Instance Type | Free |
| Health Check Path | `/health` |

## Variáveis de ambiente

As URLs só existem depois que os serviços são criados, então a configuração segue esta ordem:

1. **Crie o Web Service da API.** Deixe `MONTADOR_CORS_ORIGINS` vazia. Anote a URL que o Render mostrar no topo da página
   do serviço.
2. **Crie o Static Site do frontend,** com os campos da seção [Frontend](#frontend). Em Environment, adicione
   `VITE_API_BASE` com a URL da API do passo 1. Anote a URL do Static Site.
3. **Volte ao Web Service,** em Environment, e defina `MONTADOR_CORS_ORIGINS` com a URL do Static Site do passo 2. Salve e
   faça o deploy com a nova variável.

| Variável | Serviço no Render | Quando vale | Valor |
| --- | --- | --- | --- |
| `VITE_API_BASE` | Static Site | No build | URL da API |
| `VITE_SITE_URL` | O que faz o build do site | No build | URL pública, só esquema e domínio; vazia vale `https://montae.onrender.com`. Usada em canonical, `og:image`, sitemap e robots.txt |
| `MONTADOR_CORS_ORIGINS` | Web Service | Ao iniciar | URL do frontend; várias separadas por vírgula, como domínio próprio e URL do Render |

Regras:

- **`VITE_API_BASE` entra no JavaScript durante o build.** Depois de alterá-la, é preciso um novo deploy do Static Site.
  Ela é pública, então nunca coloque segredo em uma variável `VITE_`.
- **`MONTADOR_CORS_ORIGINS` só aceita origens exatas:** esquema e host, com porta opcional, sem curinga e sem caminho. Um
  valor inválido impede a API de iniciar, de propósito.
- **As origens locais continuam aceitas:** `localhost` e `127.0.0.1` nas portas 5173 e 4173. Isso não libera nenhuma outra
  origem.
- **Um domínio próprio** é outra origem: acrescente-o a `MONTADOR_CORS_ORIGINS`.

O Dockerfile já define as demais variáveis da API. Não é preciso preenchê-las:

| Variável | Valor |
| --- | --- |
| `PORT` | `10000`; o Render também a define |
| `MONTADOR_HOST` | `0.0.0.0` |
| `MONTADOR_CATALOG_PATH` | `/app/data/catalog.json` |
| `RUST_LOG` | `info` |

`MONTADOR_PORT` tem precedência sobre `PORT`. Não a defina no Render.

Em desenvolvimento nenhuma variável é necessária: `make dev` sobe a API em `127.0.0.1:8080`, e o proxy do Vite encaminha
`/api` e `/health` para ela. Os componentes são os mesmos nos dois ambientes.

## Depois do deploy

```bash
curl https://SEU-SERVICO.onrender.com/health
curl -s https://SEU-SERVICO.onrender.com/api/v1/catalog/components | head -c 300
```

O catálogo faz parte da imagem. Para atualizar preços, altere `data/catalog.json`, faça o commit e o push: isso gera um
novo deploy.

## Frontend

O frontend é publicado à parte. O build com URL externa foi testado localmente; a publicação no Render ainda não. Em um Static Site:

| Campo | Valor |
| --- | --- |
| Build Command | `cd frontend && npm ci --include=dev && npm run build` |
| Publish Directory | `frontend/dist` |
| Environment | `VITE_API_BASE` com a URL da API |
| Redirects/Rewrites | Source `/*`, Destination `/index.html`, Action Rewrite |

Sem `VITE_API_BASE`, o build avisa e o site chama a API na própria origem, onde ela não existe. A interface mostra então um
erro de resposta inesperada. As fotos de produto sem licença ficam em
`assets/product-images-unlicensed/`, fora do build e do Git.

## Limites do plano gratuito

- A instância dorme após 15 minutos sem tráfego e leva cerca de um minuto para voltar. Os prazos do frontend são de 15 s
  no catálogo e 30 s na recomendação, então o primeiro acesso depois disso pode mostrar erro de tempo esgotado, com o
  botão "Tentar novamente".
- A memória fica limitada pelo teto de buscas simultâneas (`MONTADOR_MAX_CONCURRENT_SEARCHES`, padrão 4): em uma máquina
  local, o pico foi de 84 MB com 128 pedidos e 104 MB com 256; o excedente recebe 503. Sem o teto, 128 pedidos chegavam a
  1.550 MB. A CPU do plano é bem menor que a da máquina de medição, então as recomendações serão mais lentas e a fila
  mais usada; isso ainda não foi medido no Render.
