# Dossiê do Montaê para os especialistas (30/12/2026)

## O produto
Montaê (montae.site, hospedado no Render grátis): plataforma brasileira que monta PC barato a partir de um orçamento
ou a partir de peças que a pessoa já escolheu. Sem login, sem estoque, sem banco de dados. Backend Rust/axum
(`/home/claude/montae/backend`), frontend React 19 + Vite + React Router 7 (`/home/claude/montae/frontend`), páginas-guia
pré-renderizadas para SEO (`frontend/guides`). Monetização: só links de afiliado. Público: Brasil, hardware acessível,
kits Xeon/X99 e configs de ~R$ 1.000 a R$ 3.000. O dono é um dev solo, com pouco tempo por semana.
O objetivo dele: que o site funcione e GERE RENDA.

## Decisões do dono (não contrariar sem argumento forte; se discordar, diga e justifique)
- Priorizar lojas que pagam comissão pra ele (Mercado Livre, Shopee, Amazon, AliExpress). É a favor de tirar a KaBuM!.
- Dois modos já existem: Seguro (só o que a própria loja vende, sai mais caro) e Econômico (menor preço, aceita parceiros
  de marketplace e kits com risco, sempre com aviso visível; aviso de dual channel ao comprar dois pentes).
- Respeitar a identidade visual oficial (escura, laranja #FF6A1F do logo, orçamento em "folha" clara), os contratos de API
  (`docs/API_CONTRACT.md`), sem trocar stack e sem dependências novas sem necessidade concreta.
- Princípio escrito no repo (docs/ROADMAP.md): comissão de afiliado nunca muda compatibilidade, pontuação ou ordem das
  montagens. Note a tensão com "priorizar lojas que pagam": discutam onde é legítimo priorizar (ex.: qual loja exibir
  para a MESMA peça a preço parecido, quais lojas cadastrar) e onde vira manipulação.
- Não quer garimpar ofertas à mão; prefere investir em infra/automação e frontend.

## Fatos conferidos no código e na API local hoje (main 6cfe867, 24/12)
- Catálogo ativo: 69 peças, 72 preços. Lojas: KaBuM! (59 preços) e Terabyte (13). Todos digitados/coletados ("manual"),
  vistos entre 22 e 24/12. NENHUM preço tem `affiliate_url`.
- Situação dos afiliados: KaBuM! recusou (Awin, 23/12). Shopee aceita (22/12). AliExpress afiliado ativo (22/12) e
  AliExpress Open Platform (API) aprovada em 27/12; na Awin o AliExpress segue pendente e, no código, a busca no AliExpress
  está desligada (`frontend/src/lib/storeSearch.ts`, ALIEXPRESS_APPROVED=false). Amazon Associados inscrito (tag
  montae04-20, em revisão; a Amazon costuma exigir vendas qualificadas em 180 dias). Mercado Livre afiliado ok; o programa
  muda percentuais a partir de 11/01 e o link de busca não rende comissão (só link gerado no painel, `meli.la`).
- Logo: hoje quase toda a renda possível vem dos botões "buscar na Amazon/Shopee" com código de afiliado, que abrem uma
  BUSCA, não o produto. O preço exibido é de lojas que não pagam nada.
- Amazon: o site decidiu não mostrar preço da Amazon sem a API oficial (regra 2(b) do programa) — ver `docs/AFFILIATES.md`.
- Validade: preço vale 7 dias "fresco", depois "envelhecendo" (aviso); com 30 dias a peça sai das recomendações.
  Hoje (30/12) todos os preços já passaram de 7 dias.
- Atualização automática: o workflow "Atualizar preços" lê a KaBuM! e empurrou um branch em 28/12, mas o CI falhou num
  teste das ferramentas (`tools/test_precos.py`, `test_same_price_only_moves_the_date`, que depende do catálogo real) e
  nenhum PR foi aberto. Sem correção, por volta de 21/01 o site deixa de recomendar.
- Hospedagem: Render grátis dorme; um plano de SEO de 23/12 achou que, dormindo, ele serve robots.txt bloqueando robôs.
  Existe `docs/DEPLOY_ESTATICO.md` (site estático) ainda não aplicado. Domínio montae.site já existe.
- Medição: GoatCounter ligado (sem cookie). Cliques em oferta contados em log via `/r/{price_id}`.
- Nenhum Xeon é recomendado hoje (placas X99 sem lista de CPUs aceitas, backlog B19).
- GPUs do catálogo são poucas e fracas (Vinik RX 580 8 GB, PCYES RX 550 4 GB, uma RTX 3060).

Recomendações reais da API local agora (modo, orçamento -> opções):
R$1000 Econômico:
  cheapest: R$848.08 | Core i5-3470 + Placa H61 DDR3 + 8 GB DDR3 + SSD S3+ 120 GB + Squad Anchor 400 W + Cooler do kit + Squad Vault | KIT: Core i5-3470, placa H61, 8 GB DDR3 e cooler
  best: R$914.07 | Core i5-3470 + Placa H61 DDR3 + 8 GB DDR3 + SSD Spectrum Warp 240 GB + Squad Anchor 400 W + Cooler do kit + Squad Vault | KIT: Core i5-3470, placa H61, 8 GB DDR3 e cooler
R$1000 Seguro:
  (nada cabe) mais barato existente R$1877.80
R$1500 Econômico:
  cheapest: R$914.07 | Core i5-3470 + Placa H61 DDR3 + 8 GB DDR3 + SSD Spectrum Warp 240 GB + Squad Anchor 400 W + Cooler do kit + Squad Vault | KIT: Core i5-3470, placa H61, 8 GB DDR3 e cooler
  best: R$1184.95 | Core i5-3470 + Placa H61 DDR3 + 8 GB DDR3 + SSD Hawking 480 GB + Squad Anchor 400 W + Cooler do kit + Squad Vault | KIT: Core i5-3470, placa H61, 8 GB DDR3 e cooler
R$1500 Seguro:
  (nada cabe) mais barato existente R$1877.80
R$2000 Econômico:
  best: R$1970.32 | Core i5-3470 + Placa H61 DDR3 + 8 GB DDR3 + SSD Spectrum Warp 240 GB + Vinik RX 580 8 GB + Gamemax GS600 600 W + Cooler do kit + Squad Vault | KIT: Core i5-3470, placa H61, 8 GB DDR3 e cooler
R$2000 Seguro:
  cheapest: R$1877.80 | Ryzen 3 3200G + PCYes B450 + Spectrum Blitz 8 GB DDR4 3200 + SSD Spectrum Warp 240 GB + Squad Anchor 400 W + Squad Vault
R$3000 Econômico:
  cheapest: R$1970.32 | Core i5-3470 + Placa H61 DDR3 + 8 GB DDR3 + SSD Spectrum Warp 240 GB + Vinik RX 580 8 GB + Gamemax GS600 600 W + Cooler do kit + Squad Vault | KIT: Core i5-3470, placa H61, 8 GB DDR3 e cooler
  best: R$2859.65 | Ryzen 5 5500F + MSI A520M-A Pro + Kingston 8 GB DDR4 3200 + SSD Spectrum Warp 240 GB + Vinik RX 580 8 GB + Gamemax GS600 600 W + Brazil PC CL-823 + Squad Vault | KIT: Ryzen 5 5500F, placa MSI A520M-A Pro e cooler
R$3000 Seguro:
  cheapest: R$2289.56 | Ryzen 3 3200G + PCYes B450 + Synex Frame RGB 16 GB DDR4 3200 + SSD Spectrum Warp 240 GB + Squad Anchor 400 W + Squad Vault
  balanced: R$2560.15 | Ryzen 3 3200G + PCYes B450 + Synex Frame RGB 16 GB DDR4 3200 + SSD Hawking 480 GB + Squad Anchor 400 W + Squad Vault
  best: R$2906.13 | Core i3-12100 + Husky Nexus H610 + Synex Frame RGB 16 GB DDR4 3200 + SSD Hawking 480 GB + Squad Anchor 400 W + Squad Vault
R$5000 Econômico:
  cheapest: R$2859.65 | Ryzen 5 5500F + MSI A520M-A Pro + Kingston 8 GB DDR4 3200 + SSD Spectrum Warp 240 GB + Vinik RX 580 8 GB + Gamemax GS600 600 W + Brazil PC CL-823 + Squad Vault | KIT: Ryzen 5 5500F, placa MSI A520M-A Pro e cooler
  best: R$3496.31 | Ryzen 5 5500F + MSI A520M-A Pro + SGMAX 16 GB DDR4 2666 + SSD Hawking 480 GB + Vinik RX 580 8 GB + Gamemax GS600 600 W + Brazil PC CL-823 + Squad Vault | KIT: Ryzen 5 5500F, placa MSI A520M-A Pro e cooler
R$5000 Seguro:
  cheapest: R$3089.44 | Ryzen 3 3200G + PCYes B450 + Synex Frame RGB 16 GB DDR4 3200 + SSD Spectrum Warp 240 GB + PCYES RX 550 4 GB + Squad Anchor 400 W + Squad Vault
  best: R$3630.52 | Ryzen 5 5500 + PCYes B450 + Synex Frame RGB 16 GB DDR4 3200 + SSD Hawking 480 GB + PCYES RX 550 4 GB + Squad Anchor 400 W + Brazil PC CL-823 + Squad Vault

## Onde ler (caminhos absolutos; leia o que seu painel precisa, não tudo)
- Visão e regras: /home/claude/montae/AGENTS.md, docs/PRODUCT_SPEC.md, docs/ROADMAP.md, docs/BACKLOG.md, docs/AFFILIATES.md,
  docs/DESEMPENHO.md, docs/DEPLOY_ESTATICO.md, docs/design/DESIGN_BRIEF_MONTAE.md, docs/ux/UX_GUIDE_MONTAE.md
- Catálogo: data/catalog.json (peças, kits, preços), data/offer_searches.json, data/pc-pronto.json
- Frontend: frontend/src/pages/*.tsx (Home, Budget, Parts, Catalog, ComponentDetail, PartsList, Method...),
  frontend/src/features/recommend (BudgetForm, PickSheet, RecommendResults), frontend/src/features/build (bancada),
  frontend/src/features/catalog, frontend/src/lib/storeSearch.ts, frontend/guides (guias SEO)
- Ferramentas de preço/ofertas: tools/*.py; workflows: .github/workflows/*.yml
- Backend: backend/src, backend/crates
- A API local está rodando em http://127.0.0.1:8080 (GET /health, GET /api/v1/catalog/components,
  POST /api/v1/mount/recommend com {"budget_cents":300000,"store_sold_only":false,"pay_with_pix":false,"usage":"games"}).

## Regras para você, agente
- Somente leitura: não edite nada em /home/claude/montae, não rode git push, não instale nada, não chame ferramentas
  mcp__hearthbot__. Escreva só o seu arquivo de saída em /home/claude/consenso-work.
- Não acesse montae.site nem montae.onrender.com (bloqueados aqui). Pesquisa web é permitida para fatos de mercado
  (programas de afiliados, regras, tendências), sem colocar nome, e-mail ou dados do dono nas buscas.
- Separe fato (com fonte: arquivo:linha ou URL) de opinião. Não invente números de mercado; se estimar, diga que é estimativa.
- Ninguém promete "virar o maior site de PC do Brasil": digam o que é realista para um dev solo.
