## Painel 02 — Afiliados e monetização

### Especialistas
- Renata Albuquerque — ex-gestora de parcerias do Programa de Afiliados do Mercado Livre; conhece o gerador `meli.la` e a tabela que muda em 11/01/2027.
- Thiago Nakamura — publisher de tecnologia no Amazon Associados Brasil desde 2019; vive a regra das 3 vendas em 180 dias e o acesso à PA-API/Creators API.
- Camila Sato — afiliada top em eletrônicos na Shopee; usa Open API (GraphQL `productOfferV2`), `sub_id` e links curtos.
- Wei Lin Costa — integrador da AliExpress Open Platform; trabalha com Portals direto e com a AliExpress via Awin.
- Marcos Ferraz — fundou um comparador de preços regional (estilo Zoom/Promobit); sabe onde comparador ganha e onde perde dinheiro.
- Juliana Prado — gerente de canal de uma rede de afiliados no Brasil; conhece Awin, Lomadee e Rakuten no varejo de hardware.
- Diego Ramalho — analista de receita por clique (EPC, CTR de botão de compra, mix de lojas) em sites de review.
- Patrícia Menezes — especialista em cupons e cashback (Méliuz, cupons oficiais de loja) e em conflito de atribuição.
- Dr. Henrique Lacerda — advogado de publicidade digital (CDC, CONAR, guia de influenciadores, divulgação de afiliado).
- Beatriz Couto — estrategista de receita complementar para sites pequenos (patrocínio de review, PIX/apoio, venda de serviço).

### Achados (fatos)
- Nenhum dos 72 preços tem `affiliate_url`; são 59 da KaBuM! e 13 da Terabyte, todos `origin: manual` (contagem em `data/catalog.json`). O botão "Ver na loja" (`/r/{id}`) hoje leva sempre a uma loja que não paga.
- 50 das 63 peças com preço só têm preço da KaBuM!. No modo Seguro (só o que a própria loja vende), 27 dos 40 preços vendidos pela loja são da KaBuM! (contagem em `data/catalog.json`). Tirar a KaBuM! hoje quebra o catálogo, e o modo Seguro quase todo.
- O motor escolhe a oferta mais barata utilizável de cada peça, sem olhar se é de afiliado (`backend/crates/core/src/catalog/mod.rs:281`). Uma oferta paga só aparece quando é a mais barata.
- A ferramenta de ofertas já traz o link de afiliado pronto pelas APIs: AliExpress `promotion_link` (`tools/ofertas.py:115`) e Shopee `offerLink` (`tools/ofertas.py:146`). Mercado Livre volta `affiliate_url: None` (`tools/ofertas.py:189`). O doc admite: "Nenhuma das três integrações foi testada com credencial real ainda" (`docs/process/OFERTAS.md:17`).
- Tudo o que vem dessas APIs entra como `sold_by: "partner"` (`tools/ofertas.py:251`), então nunca aparece no modo Seguro. O workflow roda só às segundas (`.github/workflows/ofertas.yml:7`), não grava nada e depende de aprovação manual de cada oferta.
- A busca no AliExpress está desligada porque espera a Awin (`frontend/src/lib/storeSearch.ts:12`). O DOSSIÊ diz que o afiliado direto (Portals) está ativo desde 22/12 e a Open Platform foi aprovada em 27/12. A trava está presa na rede errada.
- O link de busca da Shopee usa `an_redir` com uma página de busca como destino e um `sub_id` fixo `montae` (`storeSearch.ts:29`). O próprio `docs/AFFILIATES.md` avisa que o guia oficial só mostra página de produto como destino.
- A medição não separa as lojas: todo clique de busca vira um único evento `procurar-na-loja` (`frontend/src/lib/analytics.ts:40`). Não dá para calcular o EPC por loja.
- O validador só aceita link de afiliado no domínio do anúncio, com duas exceções: Awin só para a KaBuM! e `meli.la` só para o Mercado Livre (`backend/crates/core/src/domain/price.rs:6-10, 207, 281`). Um link Lomadee da Terabyte seria recusado.
- Mercado Livre: a partir de 11/01/2027, tecnologia mantém o teto de 5% na janela de 24 h. Na janela opcional de 7 dias cai para 3%, e venda indireta paga cerca de metade ([Investidor10](https://investidor10.com.br/noticias/afiliados-do-mercado-livre-vao-ganhar-menos-a-partir-de-janeiro-veja-as-novas-taxas-124682/), [InfoMoney](https://infomoney.com.br/mercados/mercado-livre-meli34-corta-comissao-de-afiliados-e-pode-economizar-us-113-mi)).
- Amazon: é preciso ter 3 vendas qualificadas em 180 dias, senão a conta é encerrada ([Plusdin](https://plusdin.com.br/como-ser-afiliado-da-amazon/)). O cookie dura 24 h e vai até cerca de 89 dias se o item for para o carrinho. A Creators API exige vendas qualificadas em 30 dias consecutivos para manter o acesso ([doc oficial de limites](https://programma-affiliazione.amazon.it/creatorsapi/docs/en-us/concepts/api-rates)). Para a taxa de informática, um blog cita "até 7%" ([DivulgaNinja](https://www.divulganinja.com.br/blog/quanto-ganha-um-afiliado-amazon-no-brasil-2026/)). Não conferimos a tabela oficial.
- Shopee paga de 1% a 4% em eletrônicos, como referência histórica de terceiros ([DivulgaNinja](https://www.divulganinja.com.br/blog/quanto-a-shopee-paga-para-afiliados)). AliExpress paga de 3% a 5% em "Computadores e Escritório", mais em "Hot Products", com cookie de cerca de 3 dias ([DivulgaNinja](https://www.divulganinja.com.br/blog/quanto-ganha-um-afiliado-aliexpress-2026/)). Os dois números são de blog e precisam ser conferidos no painel.
- A Terabyte tem programa na Lomadee: até 2% de CPA, cookie de 1 dia, saque via PIX ([Lomadee](https://www.lomadee.com.br/en/brands/terabyte)).
- No formulário, o modo Econômico promete "Menor preço" (`frontend/src/features/recommend/BudgetForm.tsx:15`). Se o catálogo deixar de fora lojas mais baratas que não pagam, a frase precisa dizer "entre as lojas que acompanhamos".

### Debate (resumo)
1. **Tirar a KaBuM! já?** Marcos e Juliana disseram que não: com 50 de 63 peças só na KaBuM!, tirar agora zera o catálogo e o modo Seguro, e zero recomendação dá zero clique. Renata e Camila lembraram que o clique na KaBuM! também rende zero e que o dono decidiu tirar. **Fechamento:** a decisão do dono vale como destino, não como passo um. O preço da KaBuM! de cada peça sai quando essa peça tiver uma oferta paga, em estoque e na validade (P02-04). Na interface, o botão da KaBuM! perde o destaque desde já.
2. **"Priorizar quem paga" x ROADMAP:41-43.** Diego propôs desempatar a favor da loja que paga quando a diferença é pequena. O Dr. Henrique e Marcos alertaram que, se isso mexe no total, pode mexer na ordem das montagens e quebrar a promessa escrita no rodapé (`affiliate.ts`). **Fechamento (8 a 2):** o motor continua igual, com o menor preço. Depois do ranking, só na exibição, a peça pode mostrar a oferta paga da mesma peça se ela custar no máximo 2% ou R$ 10 a mais (vale o menor dos dois). A diferença aparece escrita, e a regra entra no ROADMAP e na página de afiliados (P02-05). Escolher quais lojas cadastrar é curadoria legítima, desde que o texto diga quais lojas o site acompanha. Comissão nunca entra em nota, compatibilidade ou ordem.
3. **Aprovar ofertas da API à mão ou no automático?** Wei Lin e Camila querem automático, porque o dono não quer garimpar. O Dr. Henrique e Marcos temem anúncio de outra variação ou peça usada vinda do AliExpress. **Fechamento:** o filtro `require/reject` de `data/offer_searches.json` passa a ser o portão. Entra só a candidata que passa no filtro, fica a no máximo 35% abaixo do preço de referência atual e tem vendedor com nota. O workflow abre um PR com a tabela e o dono só junta (P02-01). Uma candidata fora dessas faixas não entra sozinha.
4. **Busca com afiliado ou link de produto?** Diego disse que link de busca converte bem menos que link de produto (estimativa do painel, não medida) e que, na Shopee, nem é garantido que conte. Thiago defendeu manter a busca da Amazon, porque é o único caminho permitido sem a API (`docs/AFFILIATES.md`) e é dela que saem as 3 vendas de que a conta precisa. **Fechamento:** onde houver oferta paga da peça, o botão leva ao anúncio. A busca fica de reserva, e na Amazon continua (P02-08, P02-09).
5. **Receita complementar.** Beatriz propôs PC montado sob encomenda. Todos menos ela votaram contra por agora: garantia, CDC, capital, logística e o pouco tempo de um dev solo. Ficaram o apoio via PIX, que é barato e honesto, e o patrocínio de review só depois de ter tráfego medido. Patrícia foi contra puxar cashback do Méliuz: ele disputa a atribuição de último clique e pode tirar a comissão do próprio Montaê.

### Propostas

#### P02-01 — Ligar as APIs da Shopee e do AliExpress e publicar ofertas pagas por PR automático
- Tipo: ADICIONAR
- O quê: o dono cadastra nos segredos do repositório `ALIEXPRESS_APP_KEY/SECRET/TRACKING_ID` (Open Platform aprovada em 27/12) e `SHOPEE_APP_ID/SECRET` (se a Open API estiver liberada no painel). O código faz o `ofertas.yml` rodar todo dia, aprovar sozinho as candidatas que passam nos portões do debate 3 e abrir um PR com a tabela. O dono só junta.
- Por quê: é o caminho mais curto de "0 preços com comissão" para dezenas, sem trabalho manual. O código de busca e o campo de link de afiliado já existem (`tools/ofertas.py:115, 146`). Com rodada diária, a oferta não passa dos 7 dias da validade (hoje só roda às segundas).
- Esforço: M. Quem faz: ambos (o dono põe as chaves, o código faz a autoaprovação e o PR).
- Risco/contra: nunca foi testado com credencial real (`OFERTAS.md:17`); variação errada de anúncio; imposto de importação mal estimado. Mitigação: portões estritos e a frase de aviso que já existe.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0. Não: Dr. Henrique, que quer revisão humana nas primeiras duas semanas antes do automático.

#### P02-02 — Destravar o AliExpress pelo Portals, não pela Awin
- Tipo: MUDAR
- O quê: trocar a busca do AliExpress, hoje presa à Awin (`storeSearch.ts:12-14`), por links gerados com o tracking ID do Portals pela Open Platform. Os links de busca de cada peça são gerados uma vez, no build ou num JSON gerado. `ALIEXPRESS_APPROVED` passa a depender do Portals.
- Por quê: o afiliado direto já está ativo. Esperar a Awin deixa de lado uma loja que paga de 3% a 5% em computadores (número de blog, a conferir).
- Esforço: P. Quem faz: código, e o dono confere nos termos do Portals se link para página de busca conta comissão.
- Risco/contra: o Portals pode só creditar link de produto; o cookie dura uns 3 dias; frete e imposto afastam o comprador. O aviso de imposto já existe (`storeSearch.ts`, `importNote`).
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Abstenção: Juliana, que prefere esperar a resposta da Awin para comparar as taxas.

#### P02-03 — Mercado Livre: `meli.la` só para as ~23 peças que aparecem nas montagens
- Tipo: ADICIONAR
- O quê: um script lista as peças que de fato saem nas recomendações de R$ 1.000 a R$ 5.000 (hoje cerca de 23, pelo DOSSIÊ) e a URL do anúncio no ML de cada uma, achada pela API `/products/search` já escrita. O dono gera os `meli.la` no painel numa noite e cadastra com `ofertas.py adicionar --afiliado`.
- Por quê: o ML é a loja em que o brasileiro mais confia para comprar peça e paga até 5% em tecnologia na janela de 24 h ([Investidor10](https://investidor10.com.br/noticias/afiliados-do-mercado-livre-vao-ganhar-menos-a-partir-de-janeiro-veja-as-novas-taxas-124682/)). O validador já aceita `meli.la` (`price.rs:10, 281`). São 23 links, não 69.
- Esforço: M. Quem faz: ambos (o código faz o script e a lista, o dono gera os links).
- Risco/contra: é trabalho manual, que o dono não quer. Por isso a lista é curta e feita uma vez só. O preço do ML vence em 7 dias e precisa da rotina da API. Escolher a janela de 7 dias derruba o teto para 3%: fiquem na de 24 h.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0. Não: Wei Lin e Diego. Para eles a noite rende mais em P02-01.

#### P02-04 — Tirar a KaBuM! peça por peça, não de uma vez
- Tipo: MUDAR
- O quê: uma regra no `tools/precos.py` remove o preço KaBuM! de uma peça quando ela já tem uma oferta paga, em estoque e na validade, e reporta quantas peças ainda dependem só da KaBuM! (hoje 50). Até lá, o link da KaBuM! fica como "onde vimos o preço", sem destaque.
- Por quê: tirar tudo agora derruba 50 de 63 peças e quase todo o modo Seguro (27 de 40). Sem montagem não há clique em nenhuma loja.
- Esforço: P. Quem faz: código, e o dono decide se mantém a regra.
- Risco/contra: contraria o desejo do dono de sair já. Enquanto a KaBuM! for a mais barata, o clique nela continua rendendo zero.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0. Não: Renata e Camila, que querem cortar a KaBuM! do modo Econômico já.

#### P02-05 — Desempate de loja só na exibição, escrito no ROADMAP
- Tipo: MUDAR
- O quê: depois do ranking, o frontend ou o DTO pode exibir, para a mesma peça, a oferta com `affiliate_url` se ela custar no máximo 2% ou R$ 10 a mais (vale o menor dos dois), com a frase "R$ X a mais que na Loja Y, que também aparece abaixo". O total da montagem e a ordem continuam calculados com o menor preço. A regra entra em `docs/ROADMAP.md` e na página de afiliados.
- Por quê: é o ponto legítimo de "priorizar quem paga". A peça é a mesma, a diferença é mínima e está declarada, e a pontuação não muda.
- Esforço: P a M. Quem faz: código, e o dono aprova o texto do ROADMAP.
- Risco/contra: o total exibido pode diferir alguns reais da soma das ofertas mostradas. Por isso é obrigatório mostrar a diferença. O Procon pode questionar se não houver transparência.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0. Não: Marcos e o Dr. Henrique, que querem tolerância zero (só empate exato).

#### P02-06 — Terabyte pela Lomadee
- Tipo: ADICIONAR
- O quê: o dono se inscreve na Lomadee (Terabyte com até 2% e cookie de 1 dia) e confere se o cadastro aceita CPF. O código acrescenta no `validate_affiliate_url` uma exceção estrita para o domínio de redirecionamento da Lomadee, só para a loja `Terabyte`, nos moldes da exceção Awin/KaBuM!. `afiliados.py preencher --loja terabyte` fecha os 13 preços.
- Por quê: são 13 preços já no catálogo, 13 dos 40 do modo Seguro, que viram comissão sem nova coleta.
- Esforço: P. Quem faz: ambos.
- Risco/contra: comissão baixa e cookie de 24 h; a Terabyte bloqueia robôs, então o preço continua manual (BACKLOG B5).
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P02-07 — Medir por loja e por superfície
- Tipo: MUDAR
- O quê: trocar o evento único `procurar-na-loja` (`analytics.ts:40`) por `procurar-amazon`, `procurar-shopee` e `procurar-aliexpress`, e o `ir-para-loja` por `ir-para-<loja>`. Usar `sub_id` por superfície na Shopee (lista, acessórios, guia) em vez de `montae` fixo (`storeSearch.ts:29`), e tracking IDs extras da Amazon (o painel permite criar vários).
- Por quê: sem isso não se calcula o EPC por loja nem se decide onde vale gastar as noites. O painel de cada programa só mostra comissão, e o GoatCounter só mostra cliques.
- Esforço: P. Quem faz: código, e o dono cria os tracking IDs na Amazon.
- Risco/contra: quase nenhum. Atualizar `/privacidade` se o texto mudar.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P02-08 — Plano para as 3 vendas da Amazon em 180 dias
- Tipo: ADICIONAR
- O quê: pôr a Amazon como primeiro botão nos acessórios (monitor, teclado e mouse, headset, Wi-Fi: `ACCESSORIES` em `storeSearch.ts`) e nos guias pré-renderizados. Não pedir a PA-API/Creators API agora, porque ela exige vendas em 30 dias consecutivos.
- Por quê: sem 3 vendas qualificadas a conta `montae04-20` é encerrada. Acessório é compra de impulso e sem dúvida de compatibilidade, e é o melhor candidato a converter pelo link de busca.
- Esforço: P. Quem faz: código.
- Risco/contra: nada de compra própria ou de amigos para forçar as vendas (proibido; arrisca a conta). Se não vierem as 3, dá para se inscrever de novo com outro ID.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Abstenção: Patrícia.

#### P02-09 — Botão de busca vira botão de anúncio quando há oferta paga
- Tipo: MUDAR
- O quê: na lista de compra e na página da peça, se a peça tem oferta com `affiliate_url` de Shopee, AliExpress ou ML, o botão principal leva ao anúncio por `/r/{id}`. A busca da loja fica como link secundário. Sem oferta paga, o comportamento atual continua.
- Por quê: o clique numa busca não fixa o produto e, na Shopee, pode nem contar. O clique num anúncio passa pelo `/r/`, que já registra `destination: affiliate` (`docs/AFFILIATES.md`).
- Esforço: M. Quem faz: código.
- Risco/contra: exige P02-01 ou P02-03 antes. Fica uma tela com dois tipos de botão, que precisam de texto claro.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P02-10 — Texto honesto sobre lojas e comissão (CDC art. 31/37, CONAR)
- Tipo: MUDAR
- O quê: trocar "Menor preço" (`BudgetForm.tsx:15`) por "Menor preço entre as lojas que acompanhamos". A página de afiliados ganha a lista de quais lojas pagam comissão e quais não, e a regra de P02-05. O rodapé (`affiliate.ts`) não pode dizer nada que P02-05 contradiga.
- Por quê: ao cadastrar só lojas que pagam, "menor preço" sem ressalva vira omissão enganosa (CDC art. 37 §3º). O guia do CONAR pede que a relação comercial fique identificável. Confiança é o ativo do comparador.
- Esforço: P. Quem faz: código, e o dono revisa o texto.
- Risco/contra: nenhum relevante. Não é parecer jurídico formal: o ROADMAP 6.3 já pede revisão profissional.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P02-11 — Apoio via PIX na página de método e no fim da lista
- Tipo: ADICIONAR
- O quê: um bloco discreto "Gostou? Apoie o Montaê" com chave PIX aleatória (não CPF) e QR estático, só na página de método e no fim da lista de compra.
- Por quê: é a receita que não depende de cookie nem de aprovação de programa. Costuma ser pequena (estimativa: poucas dezenas de reais por mês com tráfego baixo).
- Esforço: P. Quem faz: ambos (o dono cria a chave aleatória).
- Risco/contra: pode parecer pedinte se aparecer em toda tela; a renda é imprevisível.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1. Não: Diego e Marcos, que acham que distrai do botão de compra. Abstenção: Patrícia.

#### P02-12 — Não integrar cashback nem PC sob encomenda agora
- Tipo: REMOVER (das ideias de curto prazo)
- O quê: registrar no BACKLOG que extensões e links de cashback (Méliuz e similares) e a venda de PC montado ficam fora até haver tráfego medido (P02-07) e um CNPJ.
- Por quê: o cashback disputa a atribuição de último clique e pode zerar a comissão do próprio Montaê. PC sob encomenda traz garantia, CDC, capital e logística, incompatíveis com um dev solo de noite.
- Esforço: P. Quem faz: dono (decisão).
- Risco/contra: deixa de testar uma renda alternativa.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0. Não: Beatriz, que quer uma lista de espera de "PC montado" como teste de demanda.

### Estimativa honesta de receita (premissas declaradas, nada medido)
- Premissas do painel: 40% das visitas geram montagem; 25% das montagens têm clique para loja; ticket médio por clique de R$ 300 (uma peça, não o PC); comissão média de 3,5% no mix ML 5%, Amazon ~4-7%, AliExpress 3-5%, Shopee 1-4%, Terabyte 2%; conversão do clique em compra no cookie de 1,5% em link de busca e 4% em link de anúncio. São conversões típicas de mercado estimadas pelo painel, não dados do site.
- EPC de busca é cerca de R$ 0,16; EPC de anúncio é cerca de R$ 0,42.
- 1.000 visitas por mês dão uns 100 cliques: R$ 16 a 42 por mês. 10.000 visitas dão R$ 160 a 420. 30.000 visitas dão R$ 480 a 1.260.
- Hoje, com 0 ofertas pagas e Render dormindo, a receita realista do próximo mês é perto de R$ 0 a 30. O tráfego decide mais que a loja: uma dobra de visitas vale mais que trocar 3% por 5%.

### O que o painel NÃO promete
- Não sabemos o tráfego atual. Sem P02-07 rodando por 30 dias, qualquer número acima é chute educado.
- As taxas de Shopee, AliExpress e Amazon vieram de blogs e mudam sem aviso. O que vale é o painel de cada programa.
- Nada disso funciona se o site parar de recomendar por volta de 21/01 (teste quebrado em `tools/test_precos.py`) ou continuar dormindo no Render. Isso é pré-requisito de todos os outros painéis.
- Não é parecer jurídico. A revisão profissional pedida no ROADMAP 6.3 continua necessária.
