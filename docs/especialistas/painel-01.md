## Painel 01 — Hardware de PC no Brasil

### Especialistas
- Edson Takeda — montador de PC gamer de entrada na Santa Ifigênia (SP) há 10 anos; monta 30 a 40 máquinas de R$ 1.500 a 3.500 por mês.
- Rafael "Rafa BIOS" Cordeiro — técnico de kits X99 chineses (Huananzhi, Machinist, Jieshu); regrava BIOS, faz desbloqueio de turbo e diagnostica VRM.
- Juliana Prates — revende peças usadas e seminovas no OLX e no Marketplace do Facebook, em Curitiba; vê o preço real de RX 580, i5 de 4ª geração e Xeon.
- Thiago Okamura — importa pelo AliExpress toda semana há 6 anos; acompanha o Remessa Conforme, os impostos, os prazos e os golpes de "kit".
- Marina Lobo — analista de preço de GPU no Brasil; mantém uma planilha diária de RX 580, RX 6600, RTX 3060, 4060 e Intel Arc.
- Carlos Eduardo Brandão — engenheiro de compatibilidade (fonte, VRM, linhas PCIe, dual channel, folgas de gabinete).
- Bruno "PC de Pobre" Nascimento — YouTuber de PC barato (cerca de 400 mil inscritos); sabe o que o público pesquisa e do que reclama nos comentários.
- Patrícia Siqueira — especialista em Mercado Livre e lojas BR (Pichau, Terabyte, KaBuM!, lojas oficiais no ML) e em programas de afiliado.
- Leandro Moura — TI de escola e escritório; reaproveita mini PCs e desktops corporativos (Optiplex, ThinkCentre).
- Aline Ferraz — consultora de compra: notebook ou desktop, PC pronto ou montado, para quem gasta até R$ 3.000.

### Achados (fatos)
- O catálogo tem 69 peças e 72 preços + 3 kits, todos da KaBuM! ou da Terabyte, coletados à mão entre 22 e 24/12. Dos 72 preços, 12 estão sem estoque e 32 são de vendedor parceiro do marketplace da KaBuM! (`data/catalog.json`, contagem por `sold_by`/`in_stock`).
- O Xeon não sumiu do motor, mas sempre perde. Na API local, a R$ 3.000 Econômico, há 49 montagens Xeon entre 3.923 confirmadas. A mais barata custa R$ 2.595,90 e leva uma RX 550 (classe 1), o cooler Redragon Rind a R$ 263 e o gabinete QG200 (`POST /api/v1/mount/recommend`, varredura das 40 páginas).
- O único cooler LGA2011-3 do catálogo é o Redragon Rind (R$ 263, vendedor parceiro). O Hyper 212 Spectrum V3 não lista 2011-3 (`specs.socket` dos dois coolers). Na prática, isso põe R$ 200 a mais em toda montagem X99.
- Os quatro gabinetes são Micro-ATX/Mini-ITX. A Oracyn Vortex Plus X99 é ATX, e a Machinist PR9 está com o formato em conflito (o título diz Micro-ATX, a ficha diz ATX). Nenhuma das duas cabe em um gabinete da lista (`specs.form_factor`, nota da `mb-machinist-pr9-x99`).
- O kit Jieshu X99 + E5-2680 v4 da KaBuM! custa R$ 656,90 sem memória (vendedor J&J, nota 3,4). A memória DDR4 do catálogo custa R$ 454 (8 GB) e R$ 847 (16 GB). No AliExpress, um kit Jieshuo 2680 v4 + X99 + 16 GB saiu por R$ 767 em agosto/2026, já expirado ([Pelando](https://www.pelando.com.br/d/kit-xeon-placa-mae-x99-cpu-e5-2680-v4-16gb-de-ram-30d4)). Com a memória junto, o kit importado custa cerca de metade.
- Há uma crise de DRAM: a DDR4 subiu 172% no mercado spot no 1º trimestre de 2026 ([Hardware.com.br, 28/01/2026](https://www.hardware.com.br/noticias/preco-memoria-ddr4-dispara-172-escassez-dram-crise/)). Por isso a memória pesa tanto no total (o pente de 16 GB DDR5 sai a R$ 2.660 no catálogo).
- O motor não confere a versão PCIe da placa nem quantas linhas a GPU usa. A regra só olha se a interface contém "pcie" (`backend/crates/core/src/compatibility/rules.rs:408-431`). A RX 7600, a RTX 4060, a RTX 5060 e a PCYES RX 550 do catálogo são x8, e as placas H61/X99 não têm `pcie_version`.
- Nenhuma placa de vídeo vendida pela própria loja custa entre R$ 800 e R$ 3.294. Por isso o modo Seguro a R$ 5.000 recomenda RX 550 e gasta só R$ 3.630,52, deixando R$ 1.370 parados (DOSSIÊ, API local).
- Faltam as GPUs de melhor custo da faixa: RX 6600 (cerca de R$ 1.605 a 1.615 em 29/12/2026, segundo o [gpuprix](https://gpuprix.com/pt/brazil/gpus/radeon-rx-6600)), Intel Arc e RTX 3050. O mesmo agregador mostra a RX 7600 a R$ 1.830 e a RTX 3060 a R$ 2.851, em um retrato sem data ([gpuprix](https://gpuprix.com/brazil/gpus)), contra R$ 3.294 e R$ 3.647 no catálogo. Os preços do catálogo podem estar inflados ou ser de anúncios ruins. Precisa conferir.
- A Vinik RX 580 é a versão 2048SP (está na nota da peça), mas tem a mesma classe 4 de uma RX 580 completa (`gpu-vinik-rx580-8gb`).
- A melhor montagem Econômica de R$ 2.859,65 junta RX 580 com um único pente de 8 GB, ou seja, sem dual channel (DOSSIÊ).
- No Seguro, de R$ 1.000 a 1.500 nada cabe: o mais barato custa R$ 1.877,80 (DOSSIÊ). Isso cobre metade do público-alvo.
- O kit i5-3470 + H61 (R$ 429,10, vendedor NINJA PLACE, nota 2,7, peças de 2012, sem Windows 11) é a base de todas as recomendações Econômicas de R$ 1.000 a R$ 2.000 (`kits[0].risks`).
- O "PC pronto" do comparativo tem só 2 montagens, as duas da KaBuM! (`data/pc-pronto.json`), loja que recusou o afiliado (DOSSIÊ).
- Lojas e comissão: a Terabyte paga até 2% pela Lomadee, com cookie de 1 dia ([Lomadee](https://www.lomadee.com.br/en/brands/terabyte)). O Mercado Livre paga até 5% em Tecnologia nas vendas diretas e 3% na janela de 7 dias a partir de 11/01/2027 ([Investidor10, 25/12/2026](https://investidor10.com.br/noticias/afiliados-do-mercado-livre-vao-ganhar-menos-a-partir-de-janeiro-veja-as-novas-taxas-124682/)). Na Shopee, Eletrônicos costuma ficar entre 1% e 4%, faixa histórica ([DivulgaNinja](https://www.divulganinja.com.br/blog/quanto-a-shopee-paga-para-afiliados)). Não achamos programa de afiliado público da Pichau.
- Importação: desde 12/05/2026, compras de até US$ 50 em plataforma do Remessa Conforme não pagam imposto federal, mas pagam ICMS de 17% a 20%. Acima de US$ 50, o imposto é de 60% com desconto de US$ 30, mais ICMS. Fora do programa, são 60% sem desconto ([Forbes](https://forbes.com.br/forbes-money/2026/09/taxa-das-blusinhas-veja-como-ficam-as-compras-internacionais/); [InfoMoney](https://www.infomoney.com.br/minhas-financas/fim-da-taxa-das-blusinhas-veja-o-que-muda-nas-compras-internacionais/)).

### Debate (resumo)
1. **O X99 vale para jogos em 2026?** Carlos e Edson disseram que não: o Ryzen 5 5500 ganha por núcleo, e o 2680 v4 não tem turbo destravável. Rafa e Bruno rebateram: "kit xeon" é das buscas que mais trazem gente para canal de PC barato, e o kit importado já vem com 16 GB, o que pesa na crise de DRAM. Rafa acrescentou que, para jogos, o certo é E5-2666 v3/2678 v3 com BIOS de turbo destravado, e o 2680 v4 é para multitarefa. **Fechamento:** o X99 fica, só no Econômico. O rótulo diz honestamente "multitarefa e jogos leves a médios", o preço tem que trazer a memória junto, e quando vier sem memória o kit não compete.
2. **Tirar a KaBuM! já (decisão do dono)?** Patrícia apoiou, porque a loja não paga nada. Marina e Edson foram contra tirar agora: hoje ela é a única fonte de preço com coleta automática (workflow "Atualizar preços"), e sem ela o catálogo some em cerca de 21/01. **Fechamento:** a KaBuM! deixa de ser cadastrada como loja nova, mas fica como referência de preço até outra fonte automática existir. A primeira candidata é a API do AliExpress, aprovada em 27/12. O painel discorda do dono só no prazo, não no rumo.
3. **Priorizar loja que paga sem manipular.** Todos concordaram que é legítimo escolher qual loja aparece no botão para a MESMA peça quando a diferença de preço é de até 3% a 5%, e quais lojas cadastrar. Aline insistiu que mudar a ordem das montagens é manipulação, e a regra de `docs/ROADMAP.md:41` já proíbe. **Fechamento:** a preferência vale só entre ofertas da mesma peça e é escrita na página Método.
4. **Kit i5-3470.** Juliana e Leandro defendem para estudo e escritório até R$ 1.000. Carlos e Edson atacam o uso dele como base para jogos com RX 580: são 4 threads, o H61 limita a GPU a PCIe 2.0 pelo que se sabe da plataforma (confirmar placa a placa) e o vendedor tem nota 2,7. **Fechamento:** fica, rebaixado (ver P01-07).
5. **Memória: 8 GB ou 16 GB?** Bruno: "com RAM cara, 8 GB é o que o povo consegue". Carlos: jogo de 2026 com 8 GB em um pente só trava, e quem gasta R$ 2.800 não deve receber isso. **Fechamento:** em uso "jogos" com GPU de classe 4 ou mais, o motor exige 16 GB em dois pentes. Abaixo disso, 8 GB com aviso.

### Propostas

#### P01-01 — Kits X99 com memória junto, pela API do AliExpress
- Tipo: ADICIONAR
- O quê: puxar pela AliExpress Open Platform (aprovada em 27/12) kits X99 com memória junto (2666 v3/2678 v3 para jogos, 2680/2690 v4 para multitarefa), com link de afiliado, só no modo Econômico. O preço exibido soma o imposto: 60% menos US$ 30, mais o ICMS médio, acima de US$ 50. Só vendedor do Remessa Conforme.
- Por quê: o Xeon volta a competir (cerca de R$ 770 com 16 GB contra cerca de R$ 1.500 do kit da KaBuM! mais memória) e passa a ser a primeira peça do site com preço E comissão ao mesmo tempo. Hoje nenhum preço tem `affiliate_url`.
- Esforço: M. Quem faz: ambos (o dono gera as credenciais; o código faz o coletor em `tools/`).
- Risco/contra: anúncio de kit muda de CPU sem avisar (2680 vira 2682) e o prazo é de 15 a 40 dias. Exige filtros `require`/`reject` como os de `data/offer_searches.json`.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Carlos se absteve (acha X99 ruim para jogos).

#### P01-02 — Cooler LGA2011-3 barato e um gabinete ATX
- Tipo: ADICIONAR
- O quê: cadastrar 1 ou 2 coolers de torre com suporte a 2011-3 declarado pelo fabricante, na faixa de R$ 60 a 100 (estimativa), e 1 gabinete ATX de entrada. Resolver o formato da Machinist PR9 pela página do fabricante.
- Por quê: tira cerca de R$ 160 a 200 de toda montagem X99 (hoje presa ao Rind de R$ 263) e libera as placas ATX que já estão no catálogo.
- Esforço: P. Quem faz: dono ou código (catálogo).
- Risco/contra: cooler sem a lista de soquetes na ficha cai em "não confirmado", então é preciso escolher modelo com ficha clara.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P01-03 — Regra de PCIe (versão da placa × linhas da GPU)
- Tipo: ADICIONAR
- O quê: novo campo `pcie_version` nas placas e um aviso (não bloqueio) quando uma GPU x8 vai em placa PCIe 3.0 ou anterior, com perda estimada citada de fonte. A RX 580 (x16) segue sem aviso em H61/X99.
- Por quê: o motor hoje só confere "é pcie" (`rules.rs:408-431`). Uma RX 6600/7600 x8 em placa X99/H61 perde desempenho sem ninguém avisar, e o público de kit antigo é exatamente quem cai nisso.
- Esforço: M. Quem faz: código.
- Risco/contra: falta dado de PCIe nas placas chinesas. Sem o dado, o certo é "não confirmado", não inventar.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Juliana se absteve ("público não lê aviso técnico").

#### P01-04 — Placas de vídeo que faltam: RX 6600 como âncora
- Tipo: ADICIONAR
- O quê: cadastrar a RX 6600 (cerca de R$ 1.600) em loja que venda direto e reconferir os preços de RX 7600/RTX 3060, que estão de R$ 800 a R$ 1.450 acima do agregador. Intel Arc só depois que existir a regra de Resizable BAR: nunca recomendar com H61/X99, que não têm ReBAR (fato de plataforma, confirmar por placa).
- Por quê: fecha o buraco de R$ 800 a R$ 3.294 que faz o modo Seguro de R$ 5.000 escolher a RX 550 e deixar R$ 1.370 parados.
- Esforço: P (cadastro) + M (regra ReBAR). Quem faz: ambos.
- Risco/contra: a RX 6600 está saindo de linha e o estoque oscila. O preço envelhece rápido sem coleta automática.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P01-05 — Modo Seguro com lojas oficiais dos marketplaces
- Tipo: MUDAR
- O quê: contar como "Seguro" o item vendido e entregue pela Amazon e as Lojas Oficiais do Mercado Livre (o fabricante vendendo), não só a loja própria KaBuM!/Terabyte. Quando nada cabe (R$ 1.000 a 1.500), mostrar uma tela honesta: "PC novo e seguro não cabe nesse valor hoje por causa da memória; veja o Econômico ou suba para R$ X".
- Por quê: metade do público-alvo hoje recebe "nada cabe". Além disso, as lojas que pagam comissão (ML 5% em Tecnologia, Amazon) entram no modo que passa mais confiança.
- Esforço: M. Quem faz: código (campo `sold_by: official_store`) + dono (cadastro).
- Risco/contra: preço da Amazon não pode ser exibido sem a API (`docs/AFFILIATES.md`), e o link do ML tem que ser gerado no painel. A automação depende das duas contas.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Aline votou NÃO: "Loja Oficial no ML ainda é marketplace; dilui o significado de Seguro".

#### P01-06 — Tirar a RX 550 das montagens de jogos
- Tipo: REMOVER
- O quê: em uso "jogos", não recomendar GPU de classe 1 com CPU que já tem vídeo integrado. Fica só como saída de vídeo para Xeon em uso escritório/trabalho.
- Por quê: R$ 730 a 800 por uma placa de 2017 (classe 1) ao lado de um 3200G é dinheiro jogado fora. É a recomendação mais constrangedora do dossiê (Seguro R$ 5.000).
- Esforço: P. Quem faz: código (regra de uso) ou catálogo.
- Risco/contra: em alguns orçamentos o Seguro passa a não ter GPU nenhuma. Tudo bem, desde que diga por quê.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 — Juliana votou NÃO: "para Xeon sem vídeo é a única saída nova barata".

#### P01-07 — Kit i5-3470 só para estudo/escritório
- Tipo: MUDAR
- O quê: em uso "jogos", o kit i5-3470/H61 não recebe GPU acima de classe 2. Ele vira a resposta de "estudo/escritório até R$ 1.000", com o aviso de vendedor nota 2,7 e sem Windows 11 em destaque.
- Por quê: hoje ele é a base de todo o Econômico de R$ 1.000 a 2.000, inclusive com RX 580 de 185 W em fonte de R$ 234. Gargalo e plataforma de 2012 viram reclamação e perda de confiança.
- Esforço: P. Quem faz: código.
- Risco/contra: o Econômico de R$ 2.000 pode ficar sem opção de jogo até entrar o X99 importado (P01-01).
- Votos do painel: SIM 7 / NÃO 2 / ABST 1 — Bruno e Juliana votaram NÃO: "i5-3470 + RX 580 roda e-sports e é o PC real de quem tem R$ 2 mil".

#### P01-08 — 16 GB em dois pentes para jogos com GPU de verdade
- Tipo: MUDAR
- O quê: em uso "jogos" com GPU de classe 4 ou mais, exigir 16 GB em dois pentes (dual channel). Com 8 GB, mostrar a montagem como "por confirmar", com aviso de travamento.
- Por quê: a montagem de R$ 2.859,65 junta RX 580 com um único pente de 8 GB. É erro de montador, não de orçamento.
- Esforço: P. Quem faz: código.
- Risco/contra: com a DRAM 172% mais cara, algumas faixas perdem a GPU. O kit X99 com 16 GB junto ameniza.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0 — Bruno e Leandro votaram NÃO: "na crise, 8 GB com upgrade depois é aceitável".

#### P01-09 — Corrigir a classe da RX 580 2048SP e marcar no nome
- Tipo: MUDAR
- O quê: dar classe 3 à Vinik RX 580 2048SP (classe 4 só para a 2304SP), pôr "2048SP" no `short_name` e explicar no `performance_basis`.
- Por quê: a 2048SP tem menos unidades de processamento que a RX 580 completa, e o público reclama nos comentários quando descobre depois da compra.
- Esforço: P. Quem faz: catálogo.
- Risco/contra: precisa de fonte para a diferença de desempenho. Sem ela, só o nome e o aviso.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P01-10 — Alerta de preço fora da curva
- Tipo: ADICIONAR
- O quê: na coleta, marcar "preço acima do comum" quando o preço de uma loja BR passar de 2× a mediana das outras fontes da mesma peça (ex.: E5-2650 v4 a R$ 700 na KaBuM! de parceiro; RX 7600 a R$ 3.294). Peça marcada não entra no ranking até ser reconferida.
- Por quê: os preços inflados de vendedor parceiro distorcem o motor (o Xeon perde por preço, não por desempenho) e minam a confiança.
- Esforço: M. Quem faz: código (`tools/precos.py`).
- Risco/contra: com uma fonte só não há mediana. Só funciona depois de P01-01/P01-05.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Patrícia se absteve (teme tirar peças demais).

#### P01-11 — Arquivar o que não serve ao público de R$ 1.000 a 3.000
- Tipo: REMOVER
- O quê: mandar para `catalog-archive.json` a Kingston Fury 16 GB DDR5 (R$ 2.660), a Atermiter 16 GB ECC 2400 (R$ 1.100), o Ryzen 5 7600 + MSI B650M (plataforma AM5/DDR5 fora da faixa na crise) e a RTX 5060 a R$ 4.282.
- Por quê: nunca cabem até R$ 3.000, poluem catálogo e bancada e envelhecem sem coleta. Menos peças = menos preço para manter vivo.
- Esforço: P. Quem faz: catálogo.
- Risco/contra: quem testa R$ 5.000 perde opções. Dá para reativar quando houver fonte automática.
- Votos do painel: SIM 7 / NÃO 3 / ABST 0 — Marina, Aline e Edson votaram NÃO só para o AM5: "é o caminho de upgrade e aparece em busca".

#### P01-12 — Checklist de kit chinês no lugar do aviso genérico
- Tipo: ADICIONAR
- O quê: em todo kit X99, uma lista curta com perguntas para o vendedor antes de comprar: CPU exata (2680 vs 2682), versão de BIOS, formato da placa, número de fases do VRM para CPU de 120 W, memória ECC ou não, garantia. Mais um guia SEO "kit xeon X99 vale a pena em 2026".
- Por quê: os riscos reais do X99 são CPU trocada, VRM fraco e BIOS. Isso é o que vira reembolso e reclamação, e "kit xeon" é busca de alto volume (opinião do Bruno, sem número).
- Esforço: P. Quem faz: código (texto em `kits[].risks` + página em `frontend/guides`).
- Risco/contra: texto longo ninguém lê. Máximo de 5 itens.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P01-13 — Preferência de loja só entre ofertas da mesma peça
- Tipo: MUDAR
- O quê: quando a mesma peça tem preço até 3% maior em loja que paga comissão (ML, Amazon, AliExpress, Shopee, Terabyte via Lomadee), mostrar essa loja no botão principal e a mais barata ao lado. A ordem das montagens segue neutra, e a regra fica escrita na página Método.
- Por quê: atende a decisão do dono sem violar `docs/ROADMAP.md:41`, e transparência é ativo de confiança.
- Esforço: P. Quem faz: código.
- Risco/contra: o limite de 3% é arbitrário (decisão do dono). O cookie de 1 dia da Terabyte rende pouco.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0 — Aline e Leandro votaram NÃO: "mostre sempre a mais barata primeiro; comissão no segundo botão".

### O que o painel NÃO promete
- Não sabemos quanto isso rende: as comissões de hardware são baixas (1% a 5%) e o volume do site é desconhecido. Um PC de R$ 2.500 vendido rende algo entre R$ 25 e R$ 125 (estimativa).
- Os preços de GPU e de memória em dez/2026 estão voláteis. Os números do gpuprix são de agregador e precisam ser reconferidos antes de entrar no catálogo.
- Kit importado continua sendo risco real (CPU trocada, prazo, imposto). Aviso honesto reduz reclamação, não zera.
- Sem fonte automática além da KaBuM!, qualquer catálogo maior morre em semanas. P01-01 e P01-05 vêm antes de cadastrar mais peças.
