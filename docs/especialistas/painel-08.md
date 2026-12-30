## Painel 08 — Dados, catálogo e preços automáticos

### Especialistas
- Rafael Kuroda — engenheiro de coleta de preços; scraping ético, robots.txt, respeito a recusas (403/429).
- Bianca Teixeira — APIs de afiliados como fonte de preço (Shopee Open API, AliExpress Open Platform, ML, Amazon Creators API).
- Otávio Ramalho — qualidade de dados: validação, duplicatas, IDs estáveis, lote "tudo ou nada".
- Larissa Mendonça — GitHub Actions como cron grátis, permissões de token, auto-merge.
- Caio Brandão — cobertura de catálogo: peças por categoria e faixa de preço, buracos por modo.
- Helena Saraiva — freshness e regras de validade (7/30 dias, 24 h da Amazon), datas de vencimento.
- Diego Furtado — matching de produto entre lojas (mesmo modelo/part number, variação, kit).
- Patrícia Okafor — testes de pipeline: testes que não dependem do dado real.
- Juliano Prates — operação "zero toque" para dono sem tempo: o que ainda exige humano, e com quantos toques.
- Marina Kobayashi — histórico de preço, alertas e sinais de queda.

### Achados (fatos)
1. **Por que o 28/12 não virou PR: são dois motivos, e o teste é o menor deles.** O workflow não abre PR: o repo bloqueia o Actions de criar PR, então ele cai no fallback e edita a **issue #76** ("Abra o PR por aqui"), aberta em 24/12 e atualizada em 28/12 19:30 (API pública do GitHub, `issues/76`; `.github/workflows/atualizar-precos.yml:78-90`). A execução de **24/12 teve CI verde** (run 51620051277, `success`) e mesmo assim ninguém abriu o PR. O gargalo é humano.
2. **Teste-bomba confirmado.** Clonei `precos/automatico` (19eab19) e rodei os testes de `tools/`: 41 testes, 1 falha, `test_same_price_only_moves_the_date`, com `in_stock: True != False`. Causa: a leitura de 28/12 marcou `gpu-pcyes-rx7600-8gb-edge-kabum` como esgotada (o corpo da issue #76 mostra "... -> R$ 3.498,75, esgotado"). O teste copia o catálogo real (`tools/test_precos.py:26-29`) e "Enter = igual" grava `in_stock=True` (`precos.py:105-120`, `renew` em `:73-81`). O código está certo, o teste é que é frágil. Na main, os 41 passam.
3. **Há mais bombas no mesmo arquivo.** `test_new_price_rewrites_the_note_and_keeps_the_seller` exige o vendedor real "Net Alfa Computadores" (`test_precos.py:54-55`). `test_mistakes_are_asked_again` depende do preço real ficar perto de R$ 3.400 (limite de 30%). `queue()` lê o `guides.json` real, sem mock (`precos.py:41`). `test_afiliados.py:23` e `test_ofertas.py:50` também copiam o catálogo real.
4. **O que vence em ~21/01:** 13 preços da Terabyte (vistos entre 22/12 07:36 e 23/12 05:16) e 3 da KaBuM! que o robô não renovou. O primeiro é a RTX 5060 da Terabyte, em 21/01 07:36. Às 19:20 do mesmo dia caem **Synex Frame 16 GB, SSD Hawking 480 GB e Spectrum Blitz 8 GB, que só existem na Terabyte** e estão nas montagens **Seguro** de R$ 2.000 a R$ 5.000 (DOSSIE, recomendações). Mesmo juntando o branch, essas três somem: o robô não lê a Terabyte, que bloqueia robôs (`tools/kabum.py:9-10`).
5. **A Vinik RX 580 (GPU de todo Econômico de R$ 2.000+) ficou presa:** subiu 32% (R$ 999,99 para R$ 1.321,24) e o lote a segurou "para uma pessoa olhar" (issue #76). Cada execução parte da main de novo, então essa trava se repete para sempre até alguém rodar `--aceitar` (`kabum.py:83-86`). Vence em 23/01.
6. A leitura de 28/12 renovou **56 de 59** preços da KaBuM! em cerca de 4 minutos, sem recusa. O robô funciona; quem falta é quem junta o PR.
7. **"Buscar ofertas" não faz nada:** no run 52383658894 (28/12), o passo "Buscar" saiu `skipped`. Não há nenhum segredo cadastrado (`ofertas.yml:184-191`), embora a API do AliExpress esteja aprovada desde 27/12.
8. O fluxo de ofertas por API é **busca por palavra + aprovação manual a cada vez** (`ofertas.py:303-327`, `docs/process/OFERTAS.md`). Pelo próprio documento, "nenhuma das três integrações foi testada com credencial real".
9. Cobertura atual (`data/catalog.json`): 9 CPUs, 12 placas, 11 RAMs, 12 SSDs, 9 GPUs, 6 fontes, 4 coolers, 4 gabinetes. São 72 preços, 0 com `affiliate_url`, 12 esgotados. **Só 6 CPUs têm preço**, e Xeon com preço é só o E5-2650 v4 avulso. O `catalog-archive.json` guarda 135 fichas sem preço (104 CPUs, `docs/CATALOG_TODO.md:55`).
10. O backend já aceita link de afiliado no domínio da loja (`s.shopee.com.br`, `s.click.aliexpress.com`), `meli.la` só para o ML e Awin só para a KaBuM! (`backend/crates/core/src/domain/price.rs:229-302`). Não precisa mexer no contrato para entrar Shopee, AliExpress ou ML.
11. O alarme existe: `check-prices` avisa 10 dias antes de vencer (`catalog/mod.rs:24`), ou seja, abre issue por volta de 11/01. Os crons do GitHub rodam com 7 a 11 h de atraso (os de 24/12 e 28/12 marcados para 08:40 começaram às 15:55 e às 19:26).
12. O repo é público: os minutos do Actions são grátis. Agendamentos são desligados após 60 dias sem atividade no repo ([docs GitHub](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/disable-and-enable-workflows)).
13. O Render está com `autoDeployTrigger: checksPass` (`render.yaml:13`). Um merge ou push feito com o `GITHUB_TOKEN` não dispara outros workflows (comentário em `atualizar-precos.yml:15-16`), então o commit na main pode ficar sem checks.
14. Mercado. ML: a partir de 11/01/2027 o teto de tecnologia **segue em 5%** (janela de 24 h), cai para 3% na janela opcional de 7 dias, e venda indireta paga metade ([Investidor10](https://investidor10.com.br/noticias/afiliados-do-mercado-livre-vao-ganhar-menos-a-partir-de-janeiro-veja-as-novas-taxas-124682/)). Amazon: a PA-API 5 foi descontinuada (403) e a substituta é a Creators API ([Amazon](https://affiliate-program.amazon.com/creatorsapi/docs/en-us/paapiv5-deprecation)). Hoje o site só usa busca da Amazon com tag, o que é correto.
15. O User-Agent do robô ainda aponta para `montae-site.onrender.com/contato` (`kabum.py:28`), e não para o domínio montae.site.

### Debate (resumo)
1. **Tirar a KaBuM! já?** Bianca e Juliano defenderam a decisão do dono: a KaBuM! não paga nada. Caio e Helena se opuseram, com números: o modo **Seguro** é "só o que a própria loja vende", e hoje nenhuma loja que paga cobre isso sem a API da Amazon. Shopee, AliExpress e ML são marketplace (`sold_by: partner`, `ofertas.py:271`). Tirar a KaBuM! agora zera o Seguro e reduz o Econômico a quase nada. **Fecharam assim:** a KaBuM! sai como *destino de clique preferido*, mas fica como *dado de preço* até cada categoria ter cobertura em loja que paga (P08-09). O robô dela custa zero de manutenção.
2. **Aprovar match automaticamente?** Juliano queria aprovação automática por regex + faixa de preço + nota do vendedor. Otávio e Diego lembraram o princípio do repo ("título de anúncio não prova o modelo", `ofertas.yml:2`) e o risco de variação: `priceMin` da Shopee é o da variação mais barata. **Fecharam assim:** a aprovação humana acontece **uma vez por anúncio** (fixar o ID), com um toque num PR. Depois disso o preço é atualizado pelo ID, sem humano. Só um part number exato no título (ex.: `SA400S37/480G`) entra sem toque, e mesmo assim no Econômico.
3. **PR com auto-merge ou commit direto na main?** Larissa propôs commit direto, que é mais simples. Patrícia vetou: sem PR, o CI não roda e o Render (`checksPass`) fica sem checks. **Fecharam assim:** PR com auto-merge, feito por um token próprio (PAT fino ou GitHub App), para que os workflows disparem normalmente. A permissão `actions: write` + `gh workflow run` deixa de ser necessária.
4. **Priorizar loja que paga: onde é manipulação?** Consenso: a comissão não pode mudar *qual peça* entra nem o *total usado na nota* (ROADMAP). É legítimo, para a **mesma peça**, mostrar primeiro o botão da loja que paga quando o preço dela está dentro de uma tolerância pequena e visível. Marina queria 5%; Helena e Otávio queriam 2% ou R$ 10. **Fecharam em max(2%, R$ 10)**, com a diferença sempre escrita no botão.
5. **Histórico de preço agora?** Marina queria alertas de queda já. Juliano achou cedo. **Fecharam assim:** só gravar o histórico agora (custa uma linha no robô); alertas e selos ficam para depois.

### Propostas

#### P08-01 — Desarmar os testes que leem o catálogo real
- Tipo: MUDAR
- O quê: `test_precos.py`, `test_afiliados.py` e `test_ofertas.py` passam a montar no `setUp` um catálogo mínimo próprio (1 peça, 1 preço com `in_stock: true`, vendedor fixo) e um `guides.json` falso (mock de `precos.GUIDES`). A checagem do dado real fica só nos testes de invariantes (`backend/tests/real_catalog.rs` e `check-prices`). Junto: trocar o User-Agent para montae.site.
- Por quê: é o que reprovou o PR de 28/12 (achado 2), e há pelo menos mais 3 bombas iguais (achado 3). Qualquer peça que esgote ou mude de vendedor quebra o robô.
- Esforço: P. Quem faz: código.
- Risco/contra: catálogo falso que se afasta do formato real. Mitigação: gerar o falso a partir do schema do loader.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P08-02 — PR de preços com auto-merge por token próprio
- Tipo: MUDAR
- O quê: o dono cria um PAT fino (só este repo: contents + pull requests) ou um GitHub App e guarda como segredo `PRECOS_TOKEN`; liga "Allow auto-merge" e uma regra na main exigindo o CI. O workflow passa a usar esse token, abre o PR e roda `gh pr merge --auto --squash`. O fallback por issue fica só para erro.
- Por quê: a execução de 24/12 passou no CI e mesmo assim morreu na issue #76 (achado 1). Sem isso, toda a automação depende do dono lembrar de clicar.
- Esforço: P (cerca de 15 min no painel + 10 linhas de YAML). Quem faz: ambos.
- Risco/contra: dado errado vai ao ar sozinho. Mitigação: as guardas que já existem (30%, produto trocado, lote tudo-ou-nada) mais a P08-03.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0. Otávio votou NÃO: quer 2 semanas de PR manual antes de ligar o auto-merge.

#### P08-03 — Guarda de cobertura: diff das recomendações no corpo do PR
- Tipo: ADICIONAR
- O quê: depois de gravar o lote, o workflow roda `POST /mount/recommend` para os 10 cenários canônicos (5 orçamentos × 2 modos, os mesmos do DOSSIÊ) antes e depois, e escreve no PR algo como "R$ 2000 Seguro: R$ 1.877,80 → R$ 1.890,10". Se algum cenário que tinha opção ficar vazio, o auto-merge é bloqueado (falha um check).
- Por quê: com zero toque, o risco é o site esvaziar sem ninguém ver. É exatamente o que acontece em 21/01 no Seguro (achado 4).
- Esforço: M. Quem faz: código.
- Risco/contra: mais minutos de CI (o repo é público, então grátis) e um check a mais para manter.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P08-04 — Plano de emergência até 11/01 (antes do alarme)
- Tipo: MUDAR
- O quê: (a) aplicar a P08-01, rodar "Atualizar preços" à mão e juntar o PR (56 preços renovados); (b) aceitar a Vinik com `--aceitar gpu-vinik-rx580-8gb-kabum` depois de conferir a página; (c) conferir à mão, uma vez, os 13 da Terabyte com `precos.py conferir --peca ...` (cerca de 20 min) ou trocá-los pela mesma peça na KaBuM! ou numa API.
- Por quê: sem isso, em 21–23/01 o Seguro perde RAM e SSD e o Econômico perde a GPU (achados 4 e 5).
- Esforço: P. Quem faz: ambos (o dono confere a Vinik e a Terabyte).
- Risco/contra: conferência manual é exatamente o que o dono não quer. Por isso é uma vez só, como ponte até a P08-05.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P08-05 — "Oferta fixada": aprovar o anúncio uma vez, atualizar pelo ID para sempre
- Tipo: ADICIONAR
- O quê: novo `data/offer_pins.json` com `{component_id, store, listing_id}`: Shopee `shopId/itemId`, AliExpress `product_id`, ML `MLB…` (id de produto do catálogo). O "Buscar ofertas" deixa de gerar artefato para baixar e passa a abrir um PR que *adiciona candidatos* a esse arquivo, um por linha com título, preço e link. Juntar o PR (ou apagar linhas antes) é a aprovação.
- Por quê: o fluxo atual pede aprovação a cada preço (achado 8), o que é incompatível com "não quero garimpar". Validar o modelo é inevitável, mas precisa acontecer só uma vez por anúncio.
- Esforço: M. Quem faz: código (o dono revisa o PR no celular).
- Risco/contra: o vendedor troca o produto mantendo o ID. Mitigação: hash do título; se o título mudar, a oferta fica retida, como a KaBuM! faz com o slug (`kabum.py:81-82`).
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Rafael se absteve até ver a API da Shopee aceitar `itemId` com credencial real.

#### P08-06 — Atualizador diário por ID nas APIs que pagam
- Tipo: ADICIONAR
- O quê: novo passo no workflow de preços que lê cada oferta fixada pelo ID: Shopee `productOfferV2(shopId, itemId)`, AliExpress `aliexpress.affiliate.productdetail.get`, ML `/products/{id}/items`, que já está implementado em `ofertas.py:177-205`. Gera o mesmo lote de `precos.py aplicar` (esgotado, 30%, título mudado), grava `affiliate_url` com o `offerLink`/`promotion_link` da API e vai no mesmo PR com auto-merge. Roda 1×/dia.
- Por quê: é o que troca KaBuM!/Terabyte por lojas que pagam **sem trabalho manual**, e com o link de afiliado direto no produto em vez de busca.
- Esforço: M. Quem faz: código.
- Risco/contra: os nomes exatos dos parâmetros por ID (Shopee) não foram confirmados com credencial real (achado 8). O link do ML precisa vir do painel (`meli.la`): uma vez por produto, à mão (ver P08-08).
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P08-07 — Cadastrar os segredos hoje (AliExpress primeiro)
- Tipo: MUDAR
- O quê: o dono cadastra `ALIEXPRESS_APP_KEY/SECRET/TRACKING_ID` (API aprovada em 27/12), pede o Open API no painel da Shopee e cria o app do ML com Client Credentials. Depois roda "Buscar ofertas" à mão uma vez, para ver se as integrações respondem.
- Por quê: o job existe e roda toda segunda sem fazer nada (achado 7). É o primeiro teste real das três integrações.
- Esforço: P. Quem faz: dono.
- Risco/contra: o resumo e o artefato de repo público ficam visíveis, sem as chaves (`OFERTAS.md`). Aceitável.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P08-08 — Links do ML em lote, uma vez
- Tipo: ADICIONAR
- O quê: o robô lista os produtos fixados no ML sem `affiliate_url`, e o dono gera os `meli.la` de uma vez no painel do ML (cerca de 30 links em 15 min) e cola num arquivo que `afiliados.py preencher --loja ml` aplica.
- Por quê: link de busca do ML não rende comissão (DOSSIÊ). O teto de tecnologia segue em 5% depois de 11/01 (achado 14), o que é melhor que zero da KaBuM!. Fiquem na janela padrão de 24 h: a de 7 dias paga 3%.
- Esforço: P (código) + P (dono, só quando entra produto novo). Quem faz: ambos.
- Risco/contra: não achamos API pública de links de afiliado do ML. Se aparecer, isso vira automático.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0. Juliano e Larissa votaram NÃO: é toque manual recorrente.

#### P08-09 — KaBuM! vira referência de preço, não some
- Tipo: MUDAR
- O quê: a KaBuM! deixa de ser o botão destacado sempre que houver loja que paga com a mesma peça na tolerância (P08-10), mas continua no catálogo enquanto a categoria não tiver **≥3 peças em estoque por faixa** em loja que paga. A regra é escrita em `docs/AFFILIATES.md` e conferida por um script que imprime a cobertura por categoria.
- Por quê: o Seguro só existe hoje por causa da KaBuM! (debate 1), e o robô dela não custa nada (achado 6). Tirar agora zera recomendações.
- Esforço: P. Quem faz: ambos (o dono decide, o código mede).
- Risco/contra: contraria a vontade declarada do dono. A justificativa é cobertura, não preferência.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0. Bianca e Juliano votaram NÃO: tirariam a KaBuM! do Econômico já, assim que AliExpress e Shopee cobrirem as peças.

#### P08-10 — Regra de "empate técnico" para escolher a loja exibida
- Tipo: ADICIONAR
- O quê: para a **mesma** `component_id` e a mesma classe de vendedor, se a oferta com `affiliate_url` custar até max(2%, R$ 10) a mais que a mais barata, ela vira o botão principal, com a diferença escrita ("R$ 8 a mais que na KaBuM!"). A montagem e a nota continuam usando o menor preço.
- Por quê: é onde priorizar quem paga é legítimo pelo princípio do ROADMAP, porque não muda peça, ordem nem total.
- Esforço: P–M. Quem faz: código.
- Risco/contra: parecer manipulação. A diferença sempre visível resolve.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0. Otávio votou NÃO: prefere sempre mostrar o mais barato primeiro.

#### P08-11 — Mudança grande se resolve sozinha na segunda leitura
- Tipo: MUDAR
- O quê: `data/precos_pendentes.json` guarda a leitura retida (id, preço, data). Se a leitura seguinte, ≥3 dias depois, confirmar o mesmo valor (±2%), o lote aceita sozinho com `mudou_muito: true` e cita isso no PR.
- Por quê: a Vinik ficaria presa para sempre (achado 5). Duas leituras iguais separadas por dias quase descartam vírgula errada.
- Esforço: P. Quem faz: código.
- Risco/contra: troca de produto com o mesmo preço duas vezes. Coberto pela checagem de slug ou título.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0. Otávio votou NÃO: quer o humano em altas acima de 30%.

#### P08-12 — AliExpress para trazer kits Xeon/X99 de volta
- Tipo: ADICIONAR
- O quê: com a P08-05 no ar, a primeira leva de fixação são os kits X99 e os Xeons do `catalog-archive.json`, só no Econômico, com o imposto estimado de `import_total`. Antes de ligar, confirmar que a regra de imposto em `ofertas.py:40-56` (ICMS 20%, isenção federal até US$ 50) é a vigente.
- Por quê: é o público-alvo declarado, hoje nenhum Xeon é recomendado (DOSSIÊ), e o AliExpress paga comissão.
- Esforço: M. Quem faz: ambos (o dono aprova os anúncios no PR).
- Risco/contra: kit chinês com variação e prazo longo. Os avisos do modo Econômico já existem. O backlog B19 (lista de CPUs aceitas pela placa X99) precisa andar junto.
- Votos do painel: SIM 8 / NÃO 0 / ABST 2. Diego e Rafael se abstiveram: depende do B19.

#### P08-13 — Gravar histórico de preço (sem alerta ainda)
- Tipo: ADICIONAR
- O quê: cada lote aplicado acrescenta linhas em `data/historico/precos.csv` (data, price_id, preço, PIX, em estoque). Nada no site por enquanto.
- Por quê: em 2–3 meses dá para mostrar "menor preço em 60 dias" e gerar posts de queda. Sem gravar agora, esse dado se perde (o git guarda, mas é caro de minerar).
- Esforço: P. Quem faz: código.
- Risco/contra: o arquivo cresce cerca de 70 linhas por leitura, o que é desprezível.
- Votos do painel: SIM 7 / NÃO 1 / ABST 2. Juliano votou NÃO: não vê uso antes de ter tráfego.

#### P08-14 — Um deploy por dia, no máximo
- Tipo: MUDAR
- O quê: os jobs de preço (KaBuM! e APIs) escrevem no mesmo branch `precos/automatico` e o auto-merge sai uma vez por dia. As frequências ficam assim: KaBuM! 2×/semana, APIs 1×/dia.
- Por quê: cada merge redeploya o Render grátis. Concentrar evita gastar a cota de build (verificar o limite atual no painel do Render) e deixa um PR só para ler.
- Esforço: P. Quem faz: código.
- Risco/contra: a P08-10 só fica "ao vivo" no dia seguinte, o que é aceitável com validade de 7 dias.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

### O que o painel NÃO promete
- Preço da Amazon no site: só com a Creators API, que pede conta aprovada e vendas. Até lá, ficam os botões de busca com tag.
- Zero toque absoluto: sobram (a) aprovar o anúncio uma vez por peça e (b) os links `meli.la` do ML. O alvo realista é **~15 min por semana**.
- As integrações Shopee, AliExpress e ML nunca rodaram com chave real. O primeiro teste pode mostrar parâmetros diferentes dos documentados.
- Renda: trocar a fonte de preço não traz tráfego. Só faz o clique que já existe pagar comissão.
