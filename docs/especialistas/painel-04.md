## Painel 04 — Conversão e jornada de compra

### Especialistas
- Renata Okamoto — CRO de comparadores de preço e sites de afiliados (Zoom/Buscapé-like), mede tudo em "clique de saída por sessão".
- Diego Valadares — pesquisador de jornada de compra de eletrônicos no Brasil: pesquisa no celular, pede opinião no WhatsApp, paga no PIX ou em 10x.
- Larissa Pimentel — fricção de formulário e primeira tela (above the fold), testes de usabilidade com público de entrada.
- Tiago Moura — microcopy de botões de compra e rótulos de link em e-commerce.
- Camila Arruda — analista de funil (visita → montagem → clique na loja → compra), GoatCounter/GA sem cookie.
- Fernando Sá — percepção de preço: PIX x parcelado, âncora de preço, "à vista" no varejo brasileiro.
- Júlia Teixeira — "lista de compras" multi-loja: quem compra 8 peças em 3 lojas em dias diferentes.
- Marcos Lins — retenção sem login: localStorage, link compartilhável, WhatsApp, PDF.
- Priscila Rocha — testes A/B e decisões com pouco tráfego (centenas de visitas/mês, não milhares).
- André Bezerra — abandono e objeções: medo de errar a peça, frete, garantia, vendedor de marketplace.

### Achados (fatos)
- Na folha da montagem, cada linha tem dois botões contornados de 38 px ("Amazon", "Shopee") que abrem uma BUSCA; o link da loja que tem o preço ("visto na KaBuM!") é texto `--text-xs` cinza. `features/recommend/PickSheet.tsx:114-141`, `PickSheet.module.css:137-145` e `:227-244`. O verbo "Procurar na" só existe em `sr-only` (`PickSheet.tsx:134`).
- O preço exibido nunca é da loja do botão: 59 preços KaBuM! e 13 Terabyte, zero `affiliate_url` (DOSSIE; `data/catalog.json`). O próprio site admite isso numa nota de rodapé por folha (`lib/storeSearch.ts:69-71`).
- Medição de saída tem só dois nomes de evento: `ir-para-loja` e `procurar-na-loja` (`lib/analytics.ts:28`, `:35-41`). Não registra QUAL loja, QUAL peça nem QUAL posição; só ouve `click`, então clique do meio / "abrir em nova aba" pelo menu não conta (`app/layouts/RootLayout.tsx:25`).
- Fluxo padrão é Econômico + cartão (`lib/url.ts:36`). Com R$ 2.000 (atalho da Home), a ÚNICA opção em destaque é um kit i5-3470 de R$ 1.970 com 3 riscos: vendedor com nota 2,7/5 "que não responde", peças de 2012 com 3 meses de garantia, Windows 11 não aceita (API local, POST /mount/recommend 200000). O PC sem risco custa R$ 2.858 (+R$ 888), fora do orçamento (`without_risk` na mesma resposta).
- Com R$ 3.000, a aba aberta por padrão ("best", R$ 2.860) é um kit em que "o PC pode não ligar se a placa vier desatualizada" (`risk_summary` na API). O sem-risco sai R$ 3.129, 4% acima do valor.
- A aba só diz "Tem risco" (`Picks.tsx:387-390`); o texto do risco vem depois de todas as linhas e antes do total (`PickSheet.tsx:223-243`). A API já entrega uma frase curta, `kit.risk_summary`, que o front não usa.
- Depois das linhas, a folha empilha até 13 blocos de texto: barra "De cada R$ 100", nota dos botões, riscos, "O que conferir", totais, PIX, "Sobram", acessórios (4×2 botões), "O que não entra nesta conta" (4-5 itens), compatibilidade/fonte, FPS, vendedores, 4 ações, "Em dúvida?", rodapé com divulgação (`PickSheet.tsx:213-335`). Abaixo ainda vêm "Por que essas peças?", PixUpgrade, "Quer só o mais barato?" e NextUpgrade (`RecommendResults.tsx:145-153`).
- O resumo de "todas" mostra números de máquina: "Ver todas as 3.923 montagens que cabem" e "Com ressalva 43.669" (R$ 3.000; `RecommendResults.tsx:168`, `:227`).
- Atalhos de valor: R$ 2.000, 3.000, 4.000, 8.000 (`BudgetForm.tsx:19`, linha `PRESETS`). O público é R$ 1.000-3.000 (DOSSIE). A amostra da Home é R$ 5.000 no modo Seguro, que dá R$ 3.630 com RX 550 4 GB (`pages/Home.tsx:20-22`; recs.txt).
- Botão de kit busca "Kit Core i5-3470 Placa H61 DDR3 8 GB DDR3" na Amazon/Shopee (`pickSummary.ts:56-57`): manda a pessoa para OUTROS kits, com riscos que o Montaê não conferiu.
- Compartilhar usa `navigator.share` (no celular abre WhatsApp); no desktop só copia o link (`PickSheet.tsx:197-204`). Não há botão WhatsApp em lugar nenhum (`grep wa.me` vazio). "Copiar lista" não leva link de loja, só o do Montaê (`pickSummary.ts:225-237`).
- Nenhuma marcação de "já comprei" por peça; a bancada já persiste em localStorage (`features/build/persistence.ts`), a lista `/montar/lista` não.
- Parcelamento não existe no dado: 72/72 preços têm `pix_price_cents`, 0 têm parcelas (`data/catalog.json`), embora a `source` de kits diga "10x sem juros e valor no PIX" (API, offer do kit Ryzen 5 5500F).
- Servidor dorme: o aviso diz "Na primeira visita isso leva até um minuto" (`components/WakingNotice.tsx:5`, aparece após 3 s). A Home não acorda o servidor antes de a pessoa enviar o valor.
- Mercado: o PIX responde por cerca de 40% das compras online no Brasil ([abcdoabc](https://abcdoabc.com.br/pix-corresponde-40-compras-online-brasil/); [E-Commerce Brasil](https://www.ecommercebrasil.com.br/noticias/pix-ou-cartao-dados-mostram-como-o-brasileiro-paga-no-comercio-eletronico)); cartão parcelado continua o outro grande meio.

### Debate (resumo)
1. **Botão de busca: esconder ou destacar?** André e Tiago acham que um botão "Amazon" ao lado de "R$ 289,90" faz a pessoa esperar aquele preço na Amazon, e a frustração derruba a confiança. Renata respondeu que é o ÚNICO clique que paga e que tirar destaque zera a renda. Fecharam: manter o destaque e trocar o rótulo para um verbo visível ("Buscar na Amazon"). O preço ganha link legível. Em paralelo, trocar busca por link de produto nas peças que mais aparecem (P04-03). Isso é legítimo pelo princípio do ROADMAP porque não mexe em peça, nota nem ordem.
2. **Risco no topo afasta clique?** Renata temia que a frase de risco no início da folha reduzisse saídas. André e Diego: hoje, com R$ 2.000, quem compra o kit de vendedor 2,7 e recebe peça ruim não volta e não indica. E a comissão de um produto devolvido costuma ser estornada (opinião, varia por programa). Fecharam por 8 a 2: `risk_summary` sobe para baixo do título.
3. **PIX como total principal?** Fernando queria o total no PIX como número grande por padrão, já que é a âncora mais baixa e 72/72 preços têm PIX. Priscila e Larissa: mudar o padrão mexe na comparação com o orçamento digitado e já existe a linha "Pagando no PIX". Fecharam sem mudar o padrão. Proposta: registrar parcelas para mostrar "10x sem juros" quando houver (P04-09).
4. **Teste A/B.** Priscila vetou A/B clássico: com centenas de montagens por mês, um teste de 50/50 leva meses para separar diferenças menores que 30% (estimativa). Fecharam: antes e depois, janelas de 14 dias, uma mudança por vez, métrica "saídas por montagem". Exige primeiro a medição detalhada (P04-01).
5. **Cortar texto x transparência.** Camila e Larissa queriam um terço dos blocos. André defendeu frete e vendedores à vista, porque "frete separado" é a objeção nº 1 de compra multi-loja. Fecharam: frete, riscos e total ficam visíveis, o resto vai para um "Antes de pagar" recolhido.

### Propostas

#### P04-01 — Medir saída por loja, peça e posição
- Tipo: MUDAR
- O quê: em `countStoreClicks`, gerar caminhos como `procurar-na-loja/amazon/gpu` e `ir-para-loja/kabum/cpu`, usando um `data-slot` no `<a>` da linha (`PickSheet.tsx:115`, `:133`). Ouvir também `auxclick`. Registrar em `docs/` a métrica "saídas por montagem" e a regra antes/depois de 14 dias.
- Por quê: hoje não se sabe se a Shopee rende mais que a Amazon, se clicam na GPU ou no gabinete, nem se uma mudança de texto ajudou. Sem isso, toda proposta abaixo é palpite.
- Esforço: P. Quem faz: código.
- Risco/contra: GoatCounter guarda caminho e não propriedade, e a lista de eventos cresce. Aceitável: são 3 lojas × 8 slots.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P04-02 — Verbo visível nos botões e preço clicável legível
- Tipo: MUDAR
- O quê: o rótulo visível passa a "Buscar na Amazon" / "Buscar na Shopee". No celular, ícone de lupa + nome da loja. "visto na KaBuM!" vira "R$ 289,90 na KaBuM! ›" no tamanho `--text-sm`, como link real. Com isso, `buttonsNote` (`PickSheet.tsx:215`) pode sair.
- Por quê: tira a promessa implícita de "este preço na Amazon" (achados 1-2) e apaga uma nota que existe só para explicar a ambiguidade. O link do preço passa por `/r/` e conta.
- Esforço: P. Quem faz: código.
- Risco/contra: pode reduzir os cliques curiosos nos botões. Com P04-01, dá para ver em 14 dias.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0. NÃO: Renata, que teme menos clique pago antes de existir link de produto.

#### P04-03 — Link de produto afiliado (não busca) nas ~12 peças mais recomendadas
- Tipo: ADICIONAR
- O quê: preencher `affiliate_url` só onde o anúncio afiliado é EXATAMENTE o mesmo modelo, nas peças presentes em quase todas as montagens de R$ 1.500 a 5.000: Squad Vault, Spectrum Warp 240, Hawking 480, Vinik RX 580, Gamemax GS600, Squad Anchor 400, Kingston 8 GB, Synex 16 GB, PCYes B450, Ryzen 3 3200G, Ryzen 5 5500 e i3-12100. Fontes: `meli.la` do painel do ML, link curto de produto da Shopee e, quando a Awin aprovar, link do AliExpress pela Open Platform (aprovada 27/12), que é automatizável e combina com a preferência do dono. Na Amazon, só link de produto sem preço (regra 2(b), `docs/AFFILIATES.md`).
- Por quê: o clique hoje cai numa página de resultados e a pessoa precisa achar o modelo certo sozinha. É o maior vazamento entre clique e compra. O ML nem paga por busca (DOSSIE). São 12 links, não garimpo diário.
- Esforço: M. Quem faz: ambos (dono gera os links; código mostra o botão de produto no lugar da busca quando houver).
- Risco/contra: link morre quando o anúncio some. Precisa entrar na mesma checagem de 30 dias dos preços. Exibir a loja que paga para a MESMA peça é legítimo; trocar a peça por causa disso não é.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P04-04 — Frase do risco logo abaixo do título e na aba
- Tipo: MUDAR
- O quê: quando `kit.risks` não está vazio, mostrar `kit.risk_summary` numa linha de alerta logo abaixo do título da folha, com "Ver o sem risco: +R$ 888". Na aba, trocar "Tem risco" (`Picks.tsx:389`) pela frase curta truncada. A caixa completa continua onde está.
- Por quê: com R$ 2.000 e R$ 3.000, a primeira coisa que a pessoa vê no modo padrão é um kit com vendedor nota 2,7 ou que "pode não ligar" (achados 4-5). Descobrir isso depois de clicar é o que gera arrependimento, devolução e boca a boca ruim.
- Esforço: P. Quem faz: código.
- Risco/contra: menos clique imediato no kit. É o preço de não enganar.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0. NÃO: Renata e Fernando, que preferem a caixa onde está para não "assustar" antes do preço.

#### P04-05 — "Antes de pagar" recolhido: metade do texto da folha
- Tipo: MUDAR
- O quê: ficam visíveis título, linhas, riscos, total e PIX, e uma linha só de frete (`shippingText`). Vão para um `Disclosure` "Antes de pagar": "O que conferir" quando não for crítico, "O que não entra nesta conta" (menos frete), compatibilidade/fonte, FPS, vendedores, "Em dúvida?" e "Falta para usar o PC". A barra "De cada R$ 100" sai da folha. Rodapé de divulgação fica.
- Por quê: são até 13 blocos depois das linhas (achado 7). No celular, as ações "Copiar/Compartilhar" ficam a várias telas do total.
- Esforço: P-M. Quem faz: código.
- Risco/contra: acessórios (4×2 botões afiliados) perdem visibilidade. Mitigação: um link "Monitor, teclado e mouse ›" fora do recolhido.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1. NÃO: André (quer "O que não entra" sempre aberto). ABST: Renata.

#### P04-06 — Atalhos e amostra no preço do público
- Tipo: MUDAR
- O quê: `PRESETS` passa a 1.500 / 2.000 / 2.500 / 3.000 / 5.000. A amostra da Home passa a R$ 3.000 Seguro (i3-12100, R$ 2.906, "sem placa de vídeo" escrito). Hoje é R$ 5.000 com RX 550 4 GB por R$ 3.630.
- Por quê: o público é R$ 1.000-3.000. Um atalho de R$ 8.000 e uma amostra de R$ 3.630 dizem "isso não é para mim" a quem tem R$ 1.500. R$ 1.500 no Econômico devolve PC (recs.txt).
- Esforço: P. Quem faz: código.
- Risco/contra: amostra sem placa de vídeo pode decepcionar quem quer jogo. Alternativa a medir: R$ 3.000 em Jogos com aviso.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. ABST: Priscila (sem dado de valores digitados; pedir ao P04-01 que conte faixas).

#### P04-07 — Acordar o servidor quando a Home abre
- Tipo: ADICIONAR
- O quê: na montagem da Home e de `/montar/orcamento` sem valor, disparar um `GET /health` silencioso. Enquanto a pessoa lê e digita, o Render acorda.
- Por quê: "até um minuto" de espera depois do clique (`WakingNotice.tsx:5`) é o pior ponto de abandono do funil. Digitar um valor leva de 5 a 20 s (estimativa), o que tira parte da espera. Não substitui o deploy estático (outro painel).
- Esforço: P. Quem faz: código.
- Risco/contra: uma requisição a mais por visita no plano grátis; irrelevante.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P04-08 — Lista "comprei" por peça, salva no aparelho
- Tipo: ADICIONAR
- O quê: em `/montar/lista` e na folha, uma caixa por linha, "Já comprei". Fica em localStorage, chaveado pelo `config.id`, como `persistence.ts` faz com a bancada. No topo: "3 de 8 compradas, faltam R$ 1.240". Sem login.
- Por quê: oito peças em lojas diferentes raramente se compram numa sentada (Júlia). Quem volta no dia seguinte precisa achar o que falta e clicar de novo, o que gera um segundo clique afiliado. Hoje não há memória nenhuma da lista.
- Esforço: M. Quem faz: código.
- Risco/contra: se o preço mudar, o total "falta" muda. Mostrar a data do preço junto.
- Votos do painel: SIM 8 / NÃO 0 / ABST 2. ABST: Priscila e Camila (sem dado de retorno; medir com evento `lista-voltou`).

#### P04-09 — Registrar parcelas e mostrar "10x sem juros" quando houver
- Tipo: ADICIONAR
- O quê: o coletor (`tools/`) grava `installments_max` e `installments_interest_free` quando a página mostra. A API expõe isso como campo opcional, com atualização em `docs/API_CONTRACT.md`. A folha mostra "ou 10x de R$ 197 sem juros" só se TODAS as linhas tiverem o dado.
- Por quê: no Brasil, quem não paga no PIX decide por parcela, não por total (Fernando; PIX ~40% das compras online, achado de mercado). O dado já aparece na `source` do kit e se perde.
- Esforço: M. Quem faz: código.
- Risco/contra: muda o contrato da API e o parcelamento varia por cartão e por loja; tem que ter data como o preço. Afiliado na Amazon/Shopee pode parcelar diferente.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1. NÃO: Priscila e Larissa (mais um número na folha antes de cortar texto). ABST: Tiago.

#### P04-10 — Botão "Mandar no WhatsApp"
- Tipo: ADICIONAR
- O quê: ao lado de "Compartilhar", um link `https://wa.me/?text=` com `listText` (já tem itens, total e link do Montaê). No desktop vira WhatsApp Web.
- Por quê: o comprador de entrada pede aval ao "amigo que entende" antes de pagar (Diego). O amigo abre o link e cai na mesma lista com os botões afiliados. Hoje o desktop só copia a URL (`PickSheet.tsx:198`).
- Esforço: P. Quem faz: código.
- Risco/contra: `wa.me` é domínio externo, mas sem script e sem rastreio extra. Citar isso em `Privacy.tsx`.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. ABST: Marcos (prefere medir antes se `navigator.share` já cobre o celular).

#### P04-11 — Busca de kit com rótulo honesto
- Tipo: MUDAR
- O quê: na linha do kit, os botões passam a "Kits parecidos na Amazon/Shopee", com uma linha: "Outro anúncio: confira as peças e o vendedor". Quando o kit tem risco de vendedor (nota baixa), a busca de kit sai e ficam só as buscas por peça avulsa.
- Por quê: hoje "Kit Core i5-3470 Placa H61…" leva a kits não conferidos (achado 10). Se der errado, a culpa recai sobre o Montaê.
- Esforço: P. Quem faz: código.
- Risco/contra: perde algum clique pago em kit; o kit é justamente o caso de maior risco.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1. NÃO: Renata e Fernando (kit barato é o que o público procura). ABST: Camila.

#### P04-12 — Tirar as contagens gigantes do resumo
- Tipo: REMOVER
- O quê: "Ver todas as 3.923 montagens que cabem" vira "Ver outras montagens que cabem". "Com ressalva 43.669" perde o número no título; mostrar só a página.
- Por quê: o número não ajuda a decidir, convida a garimpar em vez de comprar e parece saída de banco de dados (achado 8). É excesso de escolha logo abaixo da decisão.
- Esforço: P. Quem faz: código.
- Risco/contra: perde a sensação de "procuramos em tudo". Pode virar uma frase em "Por que essas peças?".
- Votos do painel: SIM 8 / NÃO 1 / ABST 1. NÃO: Camila (o número é prova de método). ABST: Priscila.

### O que o painel NÃO promete
- Sem link de produto (P04-03) e com Amazon ainda em revisão, a renda depende de buscas. Nenhuma mudança de botão transforma busca em venda garantida.
- Com o tráfego atual, nenhuma das mudanças terá prova estatística em semanas. O antes/depois é indicativo, não conclusivo.
- Nada aqui compensa o catálogo parar de recomendar por volta de 21/01 nem o servidor dormindo. Sem preços frescos não há funil.
- Números de tempo de digitação e de sensibilidade de teste são estimativas do painel, não medição.
