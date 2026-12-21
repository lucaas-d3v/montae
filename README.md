# Montaê

Plataforma brasileira de montagem e recomendação de PCs ([montae.site](https://montae.site)). A pessoa informa o orçamento
ou escolhe peças, e o motor devolve PCs completos com compatibilidade verificada, estimativa de fonte e preços datados de
lojas brasileiras. A compra acontece na loja.

- **Backend:** Rust e axum, em `backend/`. Sem banco de dados: o catálogo é um arquivo versionado.
- **Frontend:** React e Vite, em `frontend/`.
- **Receita prevista:** links de afiliado. A comissão não entra no motor. Nenhum link está preenchido ainda.

## Estado

| Recurso | Situação |
| --- | --- |
| Montagem por orçamento | Funciona. O resultado não depende da ordem do catálogo |
| Montagem a partir de peças escolhidas | Funciona. As peças são obrigatórias, e o motor completa o resto |
| Saída para a loja (`/r/{price_id}`) | Funciona, com contagem de cliques sem dado pessoal |
| Páginas de busca, sitemap e robots.txt | Geradas no build a partir do motor |
| Analytics sem cookie (Umami) | Pronto e desligado até as variáveis serem definidas |
| Links de afiliado | Suportados; dependem das contas do dono (`docs/AFFILIATES.md`) |
| Comparação salva no servidor | Não existe: `POST /api/v1/mount/compare` responde `501` |
| Atualização automática de preços | Não existe: a coleta é manual |

O que falta para lançar está em `docs/LAUNCH_CHECKLIST.md`.

## Começar

Requer Rust 1.88 ou superior (validado com 1.97.1), Node 22 e npm.

```bash
make install    # dependências
make dev        # API em http://127.0.0.1:8080 e site em http://localhost:5173
```

| Comando | Função |
| --- | --- |
| `make test` / `make test-f` | Testes do backend / do frontend |
| `make test-e2e` | Playwright contra o backend real |
| `make lint` | rustfmt, clippy e oxlint |
| `make bench-engine` | Mede o motor por fase |
| `bash frontend/scripts/capture-guides.sh` | Atualiza as páginas de busca depois de mudar o catálogo |
| `bash frontend/scripts/capture-fixtures.sh` | Atualiza as respostas reais usadas nos testes do frontend |

## Catálogo e resultado atual

`data/catalog.json` tem **49 componentes e 50 preços**, observados em 20/12/2026 (40 no KaBuM!, 10 na Amazon Brasil). Com
esses preços, o motor recomenda:

| Orçamento | Montagens recomendadas |
| --- | --- |
| R$ 2.000 e R$ 3.000 | 0 |
| R$ 4.000 | 208 |
| R$ 5.000 | 1.278 |
| R$ 10.000 | 3.960 |

A mais barata recomendada custa **R$ 3.513,46**. Os preços passam a exibir aviso em 19/01/2027, e em 20/03/2027 o motor
para de recomendá-los.

## Configuração

| Variável do backend | Padrão | Função |
| --- | --- | --- |
| `MONTADOR_CATALOG_PATH` | `data/catalog.json` | Arquivo de catálogo |
| `MONTADOR_HOST` / `MONTADOR_PORT` | `127.0.0.1` / `8080` | Escuta; `PORT` vale quando `MONTADOR_PORT` falta |
| `MONTADOR_CORS_ORIGINS` | vazia | Origens adicionais, separadas por vírgula |
| `MONTADOR_PRICE_FRESH_DAYS` | `30` | Até esta idade o preço é atual |
| `MONTADOR_PRICE_MAX_AGE_DAYS` | `90` | Acima desta idade não é recomendado |
| `RUST_LOG` | `info` | Nível de log |

| Variável de build do frontend | Padrão | Função |
| --- | --- | --- |
| `VITE_API_BASE` | vazia (mesma origem) | URL da API |
| `VITE_SITE_URL` | `https://montae.site` | Base das URLs canônicas e do sitemap |
| `VITE_ANALYTICS_SRC` e `VITE_ANALYTICS_WEBSITE_ID` | vazias | Ligam o Umami, só quando as duas existem |

## Documentação

| Assunto | Arquivo |
| --- | --- |
| Contrato da API | `docs/API_CONTRACT.md` |
| Regras do motor, estados e metodologia da fonte | `docs/ENGINE.md` |
| Formato do catálogo e como atualizar preços | `docs/CATALOG.md` |
| Dados que faltam no catálogo | `docs/CATALOG_TODO.md` |
| Afiliados | `docs/AFFILIATES.md` |
| Implantação | `docs/DEPLOY_DOCKER.md`, `docs/DEPLOY_RENDER.md`, `docs/DEPLOY_VPS.md` |
| Pendências técnicas | `docs/BACKLOG.md` |
| Histórico das migrações | `docs/HISTORY.md` |

## Limitações atuais

- O catálogo é um snapshot manual, não atualizado automaticamente. Preços com
  mais de 90 dias não são recomendados; entre 31 e 90 dias são recomendados com aviso.
- O snapshot usa duas lojas (KaBuM! e Amazon Brasil). Pichau, Mercado Livre,
  Magalu e Shopee bloquearam ou não permitiram verificação automatizada de preço;
  a limitação foi registrada e nenhuma proteção foi contornada.
- A Intel ARK recusou algumas requisições diretas com HTTP 403; as URLs oficiais
  usadas como fonte técnica estão registradas em `notes`, junto com os valores
  publicados.
- Não há persistência, histórico, integração com lojas nem scraping contínuo.
- `in_stock: false` no preço selecionado tira a montagem das recomendadas
  (motivo `out_of_stock`), mas não é usado para escolher entre lojas do mesmo
  componente: vale o primeiro preço em BRL (B8 em `docs/BACKLOG.md`).
- A compatibilidade ainda não valida dimensões físicas de GPU/cooler, altura de
  RAM, canais de memória, interfaces de armazenamento nem potência de pico
  transitória.
- `must_use_existing` aceita uma peça por categoria: não há montagem com dois
  módulos de RAM diferentes nem com dois armazenamentos.
- `POST /api/v1/mount/compare` continua retornando `501 NOT_IMPLEMENTED`
  porque não existe armazenamento de configurações nesta etapa.
- `prefer_lower_price=false` mantém o mesmo desempate por preço; não altera os
  critérios de elegibilidade.
- Testes verdes não significam prontidão comercial; o catálogo, os preços e as
  estimativas de consumo precisam ser revisados antes de uso real.
