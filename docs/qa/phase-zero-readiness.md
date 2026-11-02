# Revisão de pré-publicação — Fase Zero

**Data:** 01/11/2026, das 14:20 às 14:45 UTC · **Base:** commit `a59bd82` + alterações locais não commitadas · **Branch:** `master` (acompanha `origin/main`)
**Parecer: NÃO APTO PARA PUBLICAÇÃO.** A justificativa completa está no fim.

**Tipo:** somente leitura. Este arquivo é a única alteração no repositório. Build, E2E e mutações rodaram em cópias fora dele. A produção recebeu poucas leituras e 1 consulta de recomendação. O Docker estava desligado e não foi iniciado.

## 1. Alterações implementadas

| Área | O que mudou | Onde |
| --- | --- | --- |
| Estoque | Oferta esgotada ou sem estoque informado vai para revisão, com motivo próprio (`unavailable_offer`, `availability_unknown`) | `mounting/build.rs`, `mounting/generator.rs`, `api/recommend.rs`, `api/dto.rs` |
| Validade | Data de observação no futuro conta como vencida; preço zero impede a carga do catálogo | `catalog/mod.rs`, `domain/price.rs` |
| Verificador | `make check-prices` lista vencidos, a vencer e esgotados, com códigos de saída 0, 1 e 2 | `check_prices.rs`, `main.rs`, `Makefile` |
| Saúde | `/health` traz estado do catálogo e dos preços; 503 sem catálogo; 200 `degraded` com preço vencido ou sem preços | `api/app.rs:216`, `api/dto.rs` |
| Carga | Até 4 buscas simultâneas, fila de 32 e espera de até 10 s; excedente recebe 503 `SERVICE_BUSY` com `Retry-After` | `api/limits.rs`, `config.rs` |
| Excesso de pedidos | 2 pedidos/s por cliente, rajada de 10; excedente recebe 429 `RATE_LIMITED` | `frontend/nginx.conf` |
| Frontend | Critérios e alertas de estoque; rodapé entende `degraded`; mensagens para 503 e 429; `/como-funciona` cita o estoque | `ConfigWhy.tsx`, `SiteFooter.tsx`, `errors.ts`, `guards.ts`, `labels.ts`, `Method.tsx` |
| Catálogo | 24 ofertas da KaBuM! recoletadas em 01/11; 2 peças novas em estoque; nova GPU posta antes da esgotada | `data/catalog.json` |
| Ferramentas | Healthcheck do Compose aceita `degraded`; Playwright espera o backend sem catálogo por outra rota; comparador classifica os novos desvios | `compose.yaml`, `playwright.config.ts`, `visual-a11y.spec.ts`, `tools/compare_backends.py` |
| Documentos | Contrato, deploy, migração, backlog, README, OpenAPI, roadmap e rotina de preços | `docs/`, `README.md`, `backend/assets/openapi.json` |

**Sem alteração:** `render.yaml`, `Dockerfile`, `Dockerfile.render`, `deploy/render-start.sh`, `.dockerignore`, `backend/Cargo.lock` e o backend Python.

## 2. Alterações ainda pendentes

### Exigidas pelas decisões operacionais desta revisão

| Pendência | Situação atual |
| --- | --- |
| Validade máxima de 7 dias | **Não implementada.** O código usa 30 dias (`catalog/mod.rs:15`), e o arquivo do catálogo não permite configurar outro valor |
| Aviso de vencimento compatível com 7 dias | O aviso também é de 7 dias (`catalog/mod.rs:17`). Com a nova janela, todo preço ficaria sempre "a vencer" |
| Amazon fora da monetização | Sem nenhuma regra ou campo que a separe. Hoje nada é monetizado, mas nada impede que seja |
| Lucas como responsável | `ATUALIZACAO_PRECOS.md:3` e o item B5 do backlog ainda dizem que falta definir |

### Da Fase Zero

| Pendência | Situação atual |
| --- | --- |
| Executar a configuração do nginx e construir a imagem do Render | **Nunca executados:** sem Docker e sem nginx nesta máquina |
| Recoletar a KaBuM! logo antes de publicar | A coleta de hoje expira em 08/11, às 13:45 UTC, com a regra de 7 dias |
| Confirmar o domínio `montae.site` | Continua sem resolver (NXDOMAIN, consultado hoje). Não impede publicar em `montae.onrender.com` |
| Monitorar o endereço público | `/health` já informa o estado, mas nenhum monitor foi configurado |
| Corrigir as fontes falsas de 20 componentes (B8) | Não corrigidas, e já estão em produção. Prioridade da Fase Um |

## 3. Estado das ofertas por loja

| Loja | Ofertas | Em estoque | Esgotadas | Idade agora | Conferência hoje |
| --- | --- | --- | --- | --- | --- |
| **KaBuM!** | 26 (24 originais + 2 novas) | 21 | 5 | Menos de 1 dia | **26 de 26 iguais à página** |
| **Amazon Brasil** | 11 | 11, registrado em 25/10 | 0 registradas | 6,86 dias | **Não conferidas:** não abri as páginas |

O pedido cita 24 ofertas da KaBuM!, mas o catálogo local tem 26. As 2 novas são a GPU PCYES e o gabinete Husky.

### KaBuM!

Conferi cada uma na página do produto, às 14:25 UTC: preço regular, estoque (objeto do produto e JSON-LD, que concordam), vendedor e identidade do produto. Das 26, 19 são de vendedores do marketplace e 7 da própria KaBuM!.

| Oferta | Preço regular | Mudança sobre a produção | Estoque | Vendedor |
| --- | --- | --- | --- | --- |
| `cpu-intel-xeon-e5-2650-v4` | R$ 699,99 | Igual | Em estoque | AM2L INFORMATICA |
| `mb-machinist-mr9a-pro` | R$ 897,00 | Igual | Em estoque | CAFOE SHOP |
| `mb-machinist-pr9-x99` | R$ 529,00 | Igual | Em estoque | CAFOE SHOP |
| `mb-oracyn-vortex-plus-x99` | R$ 899,90 | Igual | Em estoque | ORACYN IMPORT AND EXPORT LTDA |
| `mb-aitek-delta-x99` | R$ 285,00 | Igual | Em estoque | CELLFY |
| `mb-revenger-g-x99c-50v4` | R$ 312,00 | Igual | Em estoque | CELLFY |
| `ram-kingston-kvr32n22s8-16` | R$ 850,52 | +0,4% | Em estoque | Kometa |
| `ram-sgmax-sgm16gl2666cl21d` | R$ 847,36 | -1,9% | Em estoque | SGMAX TECNOLOGIA E COMERCIO |
| `ram-sgmax-sgm8gl2666l21d` | R$ 364,38 | Igual | **Esgotada** | KaBuM! |
| `ram-kingston-kvr32n22s8-8` | R$ 441,12 | -3,1% | Em estoque | Kometa |
| `ram-atermiter-22-01-16gb-ecc-reg` | R$ 1.099,99 | Igual | Em estoque | SOBRALTECH |
| `ssd-sandisk-sdssda-480g-g26` | R$ 579,00 | +23,3% | Em estoque | Hadesinfo |
| `ssd-sgmax-sgm480st` | R$ 445,20 | Igual | **Esgotada** | COMPULINK |
| `ssd-kingston-sa400s37-480g` | R$ 733,32 | Igual | Em estoque | KaBuM! |
| `ssd-wd-green-wds240g3g0a` | R$ 301,90 | -0,3% | Em estoque | Novo Market |
| `ssd-s3-plus-s3ssdc120` | R$ 169,00 | Igual | **Esgotada** | 3 R |
| `ssd-prodrive-prosata301-240g` | R$ 257,14 | -1,4% | Em estoque | Cavuca |
| `psu-duex-dx-500fse-plus` | R$ 235,18 | +19,3% | Em estoque | LevelUp Shop |
| `psu-msi-mag-a600dn` | R$ 305,87 | -10,3% | Em estoque | KaBuM! |
| `psu-corsair-cx650` | R$ 399,99 | Igual | Em estoque | KaBuM! |
| `psu-gigabyte-p650g-pg5` | R$ 322,21 | +3,6% | Em estoque | KaBuM! |
| `cooler-redragon-rind-cc-1054` | R$ 267,90 | +6,8% | Em estoque | GIGANTEC |
| `case-zalman-zm-t2-plus` | R$ 154,90 | Igual | **Esgotada** | KaBuM! |
| `case-husky-dome-100` | R$ 155,54 | Nova | Em estoque | KaBuM! |
| `gpu-rx550-4gb` | R$ 666,56 | Igual | **Esgotada** | Net Alfa Computadores |
| `gpu-pcyes-rx550-4gb-edge` | R$ 621,11 | Nova | Em estoque | HD Store Oficial |

### Amazon Brasil

| Oferta | Tipo | Preço | Observação na nota |
| --- | --- | --- | --- |
| `cpu-intel-xeon-e5-2620-v3` | Processador | R$ 561,72 | Importação incluída; envio de 4 a 5 dias |
| `cpu-intel-xeon-e5-2637-v4` | Processador | R$ 654,15 | Importação incluída; envio de 4 a 5 dias |
| `mb-shangzhaoyuan-x99-pr9` | Placa-mãe | R$ 466,05 | Em estoque |
| `mb-machinist-x99-pr9-amazon` | Placa-mãe | R$ 360,05 | Somente 10 em estoque |
| `mb-x99h-b85-4x-ddr4-reg-ecc` | Placa-mãe | R$ 449,18 | Em estoque |
| `ram-kingston-fury-beast-kf432c16bb-8` | Memória | R$ 451,24 | Somente 4 em estoque |
| `ram-ecc-reg-16gb-ddr4-2133` | Memória | R$ 506,85 | Em estoque |
| `ssd-wd-green-sn3000-500` | Armazenamento | R$ 545,30 | Em estoque |
| `ssd-kingston-nv3-500` | Armazenamento | R$ 669,00 | Em estoque |
| `psu-msi-mag-a650bn` | Fonte | R$ 329,90 | Em estoque |
| `psu-gamemax-gs600` | Fonte | R$ 241,30 | Em estoque |

**Como são tratadas hoje:** como qualquer oferta. Entram no total e na recomendação, e nenhuma tem `affiliate_url`. **Todas passam de 7 dias às 17:52 UTC de hoje.** O vendedor não está registrado.

| Orçamento | Recomendadas | Com peça da Amazon | Sem a Amazon, sobram |
| --- | --- | --- | --- |
| R$ 3.000 | 2 | 1 (50%) | **1** |
| R$ 3.500 | 75 | 54 (72%) | **21** |
| R$ 5.000 | 360 | 248 (68%) | **112** |

### Catálogo local × produção

Em produção, as 35 ofertas e os 161 componentes são iguais aos do commit `a59bd82`, então a comparação abaixo vale como produção × local.

| Item | Produção | Local |
| --- | --- | --- |
| Componentes e ofertas | 161 e 35 | 163 e 37 |
| Última observação | 25/10/2026 | 01/11/2026 |
| Ofertas esgotadas registradas | 0 | 5 |
| `/health` | `{"status":"ok"}` | Com estado do catálogo e dos preços |
| Recomendadas a R$ 3.000 | 15 | 2 |
| Primeira opção | R$ 2.814,84 | R$ 2.989,98 |
| Peças esgotadas na primeira opção | **4 de 8:** memória, SSD, GPU e gabinete | 0 |

Só mudaram 24 ofertas da KaBuM!: `observed_at` (24), `note` (23), `price_cents` (10), `source` (7) e `in_stock` (5). As ofertas da Amazon e os demais componentes estão idênticos.

## 4. Falhas encontradas

Severidade: **Bloqueador** impede publicar · **Alta** deve ser decidida antes de publicar · **Média** e **Baixa** podem seguir como pendência.

### Bloqueadores

**F-01. Oferta com mais de 7 dias continua recomendada.**
Numa cópia do catálogo, marquei a memória da opção mais barata com 8 dias: ela seguiu em 72 das 360 recomendações, e `/health` respondeu `current`. A tela informa "Validade para recomendar: 30 dias".

**F-02. A bancada mostra peça esgotada como se estivesse normal.**
Ao levar o Candidato 1 para a bancada, memória, SSD e gabinete esgotados aparecem só com preço e loja (`R$ 154,90 · KaBuM!`). Eles entram no subtotal de R$ 2.797,46, e a palavra "indisponível" não aparece no painel. A bancada só sinaliza preço vencido (`BuildPanel.tsx:74-75`). Os cartões de candidato têm o mesmo silêncio por peça (`ConfigSlots.tsx:38`), mas ali o motivo aparece logo abaixo.

**F-03. A mudança no nginx e a imagem do Render nunca foram executadas.**
A simulação do `sed` e dos `grep` do `Dockerfile.render` passou, e as diretivas conferem com a documentação oficial. Ainda assim, um erro na configuração só apareceria no deploy. A falha seria barrada pelo Render, mas travaria a publicação com o prazo correndo.

### Alta

**F-04. Quatro ofertas isoladas podem zerar o site, e `/health` não percebe.**
Testei cada peça da opção mais barata como esgotada:

| Peça esgotada | R$ 3.000 | R$ 3.500 | R$ 5.000 | `/health` |
| --- | --- | --- | --- | --- |
| Nenhuma | 2 | 75 | 360 | `ok` |
| **CPU E5-2650 v4** | **0** | **0** | **0** | `ok` |
| **GPU PCYES** | **0** | **0** | **0** | `ok` |
| **Cooler Redragon** | **0** | **0** | **0** | `ok` |
| **Gabinete Husky** | **0** | **0** | **0** | `ok` |
| Placa Revenger | 0 | 0 | 216 | `ok` |
| SSD Prodrive | 0 | 53 | 300 | `ok` |
| RAM Kingston 8 GB | 0 | 44 | 288 | `ok` |
| Fonte Duex | 1 | 59 | 300 | `ok` |

Em 7 dias, 5 de 24 ofertas esgotaram, então o cenário é plausível. As causas são as já conhecidas: o motor só usa a primeira GPU (`generator.rs:305`), e o limite de 50.000 só alcança a primeira CPU.

**F-05. O atalho de R$ 3.000 está no limite.**
A folga é de R$ 10,02. Uma alta de R$ 11,00 na CPU zera as recomendações nesse valor. Sem a Amazon, sobra 1 opção. Os outros 3 atalhos já não recomendam nada.

**F-06. A sugestão de orçamento não leva a nenhuma recomendação.**
Partindo de R$ 1.500 e clicando em cada sugestão, foram 11 etapas até R$ 2.868,79, sem recomendação e sem botão, R$ 121,19 abaixo do menor valor real. O problema já existe em produção (BUG-02), e a tela avisa que há outros motivos. A correção é da Fase Dois, item 4.6.

**F-07. O caminho até a compra continua escondido, e o vendedor não aparece na recomendação.**
Os links exigem abrir "Por que esta configuração?" (`ConfigCard.tsx:115`) e depois "Onde comprar" (`ConfigWhy.tsx:287`). As 8 peças mostram "KaBuM!", mas 7 são de terceiros e a opção envolve 8 vendedores diferentes. O aviso de frete não existe. Está previsto para as Fases Um e Três, mas é pré-requisito de qualquer link pago.

**F-08. Coberturas do E2E caíram por causa do novo catálogo.**
Os 2 testes ignorados são justamente **comparação de configurações** e **paginação**, porque R$ 3.000 agora só dá 2 recomendações (`flows.spec.ts:77` e `:97`). Corrigir F-01 tende a piorar isso: `visual-a11y.spec.ts:74` exige a Opção 2 a R$ 3.000, sem proteção, e sem a Amazon só restaria 1. Conclusão por leitura, não executada.

### Média

| ID | Falha | Evidência |
| --- | --- | --- |
| F-09 | Contrato e README não listam o estoque nos critérios de recomendação | `API_CONTRACT.md:172`, `README.md:261`; o exemplo JSON do contrato também não traz os campos novos |
| F-10 | Fontes falsas continuam visíveis | 19 de 23 links apontam para outro produto e 1 para outra variante, verificados nesta sessão. Exibidos em `ComponentDetail.tsx:88`. Já estão em produção |
| F-11 | O limite por cliente pode virar limite global | Se o Render não enviar `CF-Connecting-IP`, todos passam a dividir 2 pedidos/s. Artigos do Render indicam que o header existe; não confirmei em execução |
| F-12 | O E2E pelo Docker pode esbarrar no novo limite | `playwright.docker.config.ts` passa pelo nginx com 3 workers. Hipótese, não executada |
| F-13 | Publicar é uma ação pouco protegida | Não há CI. Render sem `autoDeploy` definido no `render.yaml`, e a configuração real da conta não é visível daqui. `master` acompanha `origin/main`, então um `git push` simples é recusado pelo nome diferente |

### Baixa

| ID | Falha | Evidência |
| --- | --- | --- |
| F-14 | Frontend e backend divergem em data futura | Backend: vencida. Tela: "Preço registrado", "Observado em 31/12/2098 (hoje)" (`price.ts:24`). Só com erro de dado |
| F-15 | Estoque desconhecido fica sem texto na oferta | Nenhuma oferta atual tem esse estado (`OfferList.tsx:14`) |
| F-16 | "Última observação" e "Catálogo atualizado" escondem as 11 ofertas de 25/10 | `CatalogFreshness.tsx:23` e `:35`. Cada oferta mostra a própria data |
| F-17 | `rel="sponsored"` em todos os links de loja, sem nenhum patrocínio | `OfferList.tsx:41`, `ConfigWhy.tsx:264` |
| F-18 | Valor enorme em `MONTADOR_MAX_CONCURRENT_SEARCHES` derruba o início com panic | `18446744073709551615` termina com código 101 |
| F-19 | Pasta `docs/qa/screenshots` está vazia | Os links de `visual-audit.md` estão quebrados, se esse arquivo entrar em um commit |
| F-20 | `AGENTS.md` ainda veta alterar o backend | Contradiz o roadmap aprovado |

## 5. Testes executados

Todos rodaram agora, com o código e o catálogo revisados.

| Verificação | Resultado |
| --- | --- |
| `cargo test --locked --no-fail-fast` | **234 aprovados, 0 falhas** (204 antes da Fase Zero) |
| `cargo fmt --check` e `cargo clippy ... -D warnings` | Aprovados |
| Vitest | **263 aprovados** em 20 arquivos (252 antes) |
| Typecheck, oxlint e `npm run build` | Aprovados, em cópia |
| Playwright contra o backend release | **90 aprovados, 2 ignorados, 0 falhas**, de 92; em cópia. Ver F-08 |
| `tools/compare_backends.py` | 4.217 casos, **0 divergências inesperadas**; 306 desvios documentados |
| Reconferência da KaBuM! | 26 de 26 iguais à página |
| Navegador (Chromium, em 1440 e 390 px) | Catálogo, detalhe, recomendação, bancada, método; erros 503 e 429 simulados |

**Não executados:**

| Verificação | Motivo |
| --- | --- |
| `cargo audit` | Ferramenta não instalada |
| `nginx -t` e rate limit real | Sem nginx na máquina; compilar o código oficial foi negado pelo modo de permissão |
| `docker build`, `docker compose up` e E2E pelo Docker | Docker desligado |
| Carga no Render | Exigiria publicar |
| Páginas da Amazon | Fora da coleta, pela decisão sobre a fonte |

### O que os testes novos realmente protegem

Foram 30 testes novos no backend e 11 no frontend. Para medir sua força, injetei 12 defeitos em uma cópia, um por vez:

| Defeito injetado | Resultado |
| --- | --- |
| Elegibilidade ignora oferta esgotada | Detectado (3 testes) |
| Elegibilidade ignora estoque desconhecido | Detectado (2) |
| Data futura deixa de contar como vencida | Detectado (1) |
| Preço zero volta a ser aceito | Detectado (1) |
| `/health` sem catálogo responde 200 | Detectado (2) |
| Vagas de busca sem limite | Detectado (2) |
| Preço vencido não degrada o `/health` | Detectado (2) |
| Busca rápida ignora esgotado | Detectado (4) |
| `Retry-After` removido | Detectado (1) |
| **Vaga liberada antes de a busca rodar** | **Não detectado.** `a_search_slot_stays_taken_until_the_search_ends` não prova o que o nome diz |
| **Aviso de vencimento muda de 7 para 6 dias** | **Não detectado** |
| **Corpo não é descartado antes da fila** | **Não detectado** |

**Sem teste automatizado:** estoque na bancada, oferta esgotada no E2E, rate limit do nginx e erros 503 e 429 de ponta a ponta.

### Carga medida

Binário release local, sem nginx. **Isso não prova o comportamento no Render,** onde a CPU é bem menor.

| Simultâneas | 8 núcleos: respostas | Pico | 1 núcleo: respostas | Pico |
| --- | --- | --- | --- | --- |
| 8 | 8 × 200 | 83 MB | 8 × 200 | 122 MB |
| 32 | 32 × 200 | 84 MB | 32 × 200 | 123 MB |
| 64 | 36 × 200, 28 × 503 | 84 MB | 36 × 200, 28 × 503 | 143 MB |
| 128 | 40 × 200, 88 × 503 | 85 MB | 36 × 200, 92 × 503 | 143 MB |
| 256 | 50 × 200, 206 × 503 | 106 MB | 36 × 200, 220 × 503 | 144 MB |

Antes do limite, a auditoria de backend mediu 510 MB com 32 pedidos e 1.550 MB com 128. O limite do plano gratuito do Render é de 512 MB, segundo a página de preços.

## 6. Resultado por critério de aceitação

### Critérios da Fase Zero

| Critério | Resultado | Evidência |
| --- | --- | --- |
| Nenhuma recomendação usa preço vencido | **Reprovado na regra de 7 dias** | Aprovado na janela de 30: com 31 dias e data futura, 0 recomendações contêm a peça. Com 8 dias, 72 contêm |
| Nenhuma oferta indisponível é apresentada como disponível | **Parcial** | API, catálogo e detalhe corretos. A bancada falha (F-02) |
| Ausência do catálogo não parece saudável | **Aprovado na API** | Ausente e vazio: 503 `unavailable`. Inválido: processo termina com código 1. Caminho pelo nginx não executado |
| Suporta a carga sem exceder a memória | **Aprovado localmente** | Até 256 simultâneas: pico de 144 MB em 1 núcleo. Render não medido |
| Endereço público continua funcionando | **Não verificável antes do deploy** | Hoje responde. Nada foi publicado |

### Decisões operacionais

| Decisão | Resultado | Evidência |
| --- | --- | --- |
| Lucas responde pelo catálogo e aprova publicações | **Falta documentar** | Runbook e backlog desatualizados |
| KaBuM! via Awin é a primeira integração | **Sem conflito** | Nenhum link de afiliado existe. Nada foi cadastrado |
| Amazon fora da monetização | **Cumprida só por ausência** | 0 `affiliate_url`, mas nenhuma regra impede. A Amazon está em 68% a 72% das recomendações |
| Esgotado, desconhecido ou vencido não recomendado como disponível | **Parcial** | Motor correto em esgotado e desconhecido. Vencido depende da janela |
| Validade máxima de 7 dias | **Reprovado** | F-01 |

### Pontos da investigação

| Ponto | Resultado |
| --- | --- |
| A API impede ofertas indisponíveis? | **Sim.** Conferi todas as recomendações de R$ 3.000, R$ 3.500, R$ 5.000 e R$ 50.000 contra o catálogo: 0 sem estoque. Em 1.700 candidatos em revisão, 0 inconsistências no motivo |
| A API impede ofertas vencidas? | **Só acima de 30 dias** |
| O cálculo de preços está certo? | **Sim.** 0 somas erradas e 0 acima do orçamento em toda a checagem, com ordem crescente. A soma exibida nos 8 slots dá R$ 2.989,98, igual ao total. O total usa preço regular e não inclui frete |
| O `/health` reflete os dados? | **Parcial.** Contagens conferem com um cálculo independente (37 ofertas, 5 esgotadas, data mais antiga). Mas ele responde `ok` com zero recomendações (F-04) |
| O frontend informa loja? | **Sim**, em todas as telas |
| O frontend informa data? | **Parcial.** Catálogo e detalhe mostram; na recomendação, só dentro de "Onde comprar"; na bancada, não |
| O frontend informa vendedor? | **Só no detalhe do componente**, em texto livre da nota |
| O frontend informa disponibilidade? | **Parcial.** Catálogo e detalhe mostram o selo. Critérios da recomendação mostram. Bancada e slots de candidatos não |
| O fluxo do Render continua correto? | **Por leitura e simulação, sim; não executado.** Arquivos de deploy intactos, `.dockerignore` permite os arquivos novos, `Cargo.lock` igual, build local aprovado, `render-start.sh` inicia o servidor sem argumentos |

## 7. Riscos de publicar agora

| Risco | Consequência |
| --- | --- |
| Violar a regra de 7 dias | Ofertas da Amazon recomendadas com mais de 7 dias a partir das 17:52 UTC de hoje. KaBuM! a partir de 08/11 |
| Bancada sem aviso de estoque | Quem usa "Levar para a bancada" vê uma peça esgotada como comprável |
| Falha do nginx no deploy | Publicação barrada, com o Render mantendo a versão anterior, se o health check reprovar |
| Limite global, se faltar `CF-Connecting-IP` | Todos os visitantes compartilham 2 pedidos/s |
| Site sem recomendação em poucos dias | Basta esgotar 1 de 4 ofertas. O `/health` segue `ok`, e ninguém é avisado |
| Menos resultados que hoje | De 15 para 2 a R$ 3.000. É o efeito correto de não recomendar peça esgotada, mas o usuário vai notar |
| Rollback sem as proteções | O backend Python não tem as regras novas. O caminho prático é reverter o deploy no Render |

**Risco de não publicar:** a produção segue recomendando montagem com 4 de 8 peças esgotadas. Todos os seus preços passam de 7 dias hoje, entre 16:47 e 20:00 UTC, e ela para de recomendar em 24/11. **Por isso, a correção deve ser rápida, mas não dispensa os bloqueadores.**

## 8. Arquivos de um futuro commit

Lista exata para o estado revisado. As correções dos bloqueadores vão acrescentar arquivos, como `frontend/src/features/build/BuildPanel.tsx`. **Não use `git add -A`.**

**Modificados (42):**

```text
Makefile
README.md
backend/Cargo.toml
backend/assets/openapi.json
backend/src/api/app.rs
backend/src/api/dto.rs
backend/src/api/errors.rs
backend/src/api/mod.rs
backend/src/api/recommend.rs
backend/src/catalog/mod.rs
backend/src/config.rs
backend/src/domain/price.rs
backend/src/lib.rs
backend/src/main.rs
backend/src/mounting/build.rs
backend/src/mounting/generator.rs
backend/tests/config.rs
backend/tests/http_api.rs
backend/tests/loader.rs
backend/tests/real_catalog.rs
backend/tests/search_equivalence.rs
compose.yaml
data/catalog.json
docs/API_CONTRACT.md
docs/BACKLOG.md
docs/DEPLOY_RENDER.md
docs/MIGRATION_RUST.md
frontend/e2e/visual-a11y.spec.ts
frontend/nginx.conf
frontend/playwright.config.ts
frontend/src/api/dto.ts
frontend/src/api/errors.test.ts
frontend/src/api/errors.ts
frontend/src/api/guards.test.ts
frontend/src/api/guards.ts
frontend/src/app/layouts/SiteFooter.tsx
frontend/src/features/recommend/ConfigCard.test.tsx
frontend/src/features/recommend/ConfigWhy.tsx
frontend/src/lib/labels.test.ts
frontend/src/lib/labels.ts
frontend/src/pages/Method.tsx
tools/compare_backends.py
```

**Novos (7):**

```text
backend/src/api/limits.rs
backend/src/check_prices.rs
backend/tests/operations.rs
docs/ROADMAP.md
docs/process/ATUALIZACAO_PRECOS.md
docs/qa/phase-zero-readiness.md
frontend/src/app/layouts/SiteFooter.test.tsx
```

**Fora deste commit (9), porque não fazem parte da Fase Zero:**

```text
.claude/skills/montae-backend-audit/SKILL.md
.claude/skills/montae-frontend-audit/SKILL.md
.claude/skills/montae-product-audit/SKILL.md
.claude/skills/montae-visual-qa/SKILL.md
README-INSTALL.md
docs/qa/backend-audit.md
docs/qa/product-audit.md
docs/qa/visual-audit.md
mcp.sample.json
```

As auditorias cabem em um commit separado de documentação, depois de resolver F-19.

## 9. Parecer: NÃO APTO PARA PUBLICAÇÃO

**O motor e a API melhoraram de forma comprovada, mas a versão local descumpre uma regra aprovada, tem uma falha no critério de estoque e contém uma configuração que nunca foi executada.**

| Evidência contra | Dado |
| --- | --- |
| Regra de 7 dias não implementada | Oferta com 8 dias segue em 72 de 360 recomendações. Código em 30 dias |
| Critério de estoque só parcialmente cumprido | Bancada mostra 3 peças esgotadas sem aviso, somadas ao subtotal |
| Deploy não validado | `nginx -t`, `docker build` e o rate limit nunca rodaram |

| Evidência a favor | Dado |
| --- | --- |
| Estoque no motor | 0 recomendações sem estoque em toda a checagem |
| Dados | 26 de 26 ofertas da KaBuM! iguais às páginas |
| Preços | 0 somas erradas |
| Saúde | 503 sem catálogo; processo encerra com catálogo inválido |
| Carga | 144 MB com 256 pedidos em 1 núcleo, contra 1.550 MB com 128 antes |
| Testes | 234 + 263 + 90 aprovados, 0 falhas |

**Para chegar a APTO COM RESSALVAS, nesta ordem:**

1. Aplicar a validade de 7 dias e reduzir o aviso de vencimento (F-01).
2. Decidir como a Amazon fica nas recomendações. Sem nova coleta, ela sai sozinha com a regra de 7 dias, o que deixa 1 opção a R$ 3.000 e 112 a R$ 5.000.
3. Mostrar o estado de estoque na bancada e nos slots (F-02).
4. Ajustar os testes de comparação e paginação para um orçamento com resultados suficientes (F-08).
5. Atualizar contrato, README, runbook e backlog (F-09 e responsável).
6. Iniciar o Docker e validar `docker compose up -d --build --wait` e a imagem de `Dockerfile.render`, incluindo o 429 (F-03).
7. Recoletar a KaBuM! logo antes de publicar e repetir esta revisão.

**Ressalvas que devem permanecer, mesmo depois disso:** a fragilidade de F-04 e F-05 só se resolve com as Fases Um e Dois, e o monitoramento externo precisa ser configurado.
