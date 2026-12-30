## Painel 07 — Produto, growth e distribuição

### Especialistas
- Renata Okabe — growth de produto sem login; loops de compartilhamento por link e imagem (WhatsApp, Discord)
- Diego "Placa Mãe" Furtado — criador de TikTok/Shorts de PC barato, formato "montei com X reais"
- Caio Prestes — moderador de comunidades de hardware BR (Discord, Reddit, grupos de Facebook); odeia autopromoção
- Patrícia Lemos — anúncios pagos de baixo orçamento (Google Ads e Meta, R$ 2-10/dia)
- Marcelo Tavares — PM de comparador/marketplace; foco em confiança e receita por visita
- Joana Ribeiro — parcerias com montadores locais e técnicos de bairro
- Felipe Andrade — lançamento indie (TabNews, dev.to, Product Hunt, Hacker News)
- Sílvia Moraes — sazonalidade do varejo BR (volta às aulas, Black Friday, 13º, restituição do IR)
- Bruno Kenji — priorização para dev solo com ~5 h por noite: "o que paga a noite investida"
- Luana Freitas — métricas norte: visitas, montagens, cliques de saída, pedidos no painel do afiliado

### Achados (fatos)
- O botão "Compartilhar" só manda a URL (`frontend/src/features/recommend/PickSheet.tsx:197-200`). Quem recebe no WhatsApp vê a prévia genérica `og.png` (`frontend/index.html:14`), sem peças nem preço. Não existe imagem da montagem.
- "Copiar lista" já gera um texto bom pra colar no WhatsApp, com peça, preço, loja, riscos e link (`frontend/src/features/recommend/pickSummary.ts:225-237`). Não há botão que abra direto `wa.me`.
- A medição está pronta pra atribuir canal: o GoatCounter grava `utm_source/medium/campaign` na chegada (`frontend/src/lib/goatcounter.ts:11`) e conta os eventos `montagem`, `montagem-sem-resultado`, `ir-para-loja` e `procurar-na-loja` (`frontend/src/lib/analytics.ts:28-41`).
- O link da Shopee leva `sub_id` fixo `'montae'` (`frontend/src/lib/storeSearch.ts:29`). Hoje o painel da Shopee não diz de qual canal veio a venda. O próprio programa aceita sub_id personalizado ([Canaltech](https://canaltech.com.br/apps/como-gerar-link-de-afiliado-na-shopee-guia-pratico/)).
- Os guias SEO começam em R$ 2.000 (`frontend/scripts/capture-guides.mjs:7`, `BUDGETS_CENTS = [200_000 … 800_000]`). Só que o modo Econômico já monta PC de R$ 848 e R$ 914 (DOSSIE, API local). A faixa de R$ 1.000-1.500, que é o público declarado, não tem página.
- Os guias de R$ 6.000 e R$ 8.000 recomendam Ryzen 5 5500 com RX 7600 ou RTX 5060 (`frontend/guides/guides.json`). Nessa faixa o site concorre com lojas e portais grandes, e isso foge do público (opinião do painel).
- Toda a renda possível hoje vem de botões que abrem uma BUSCA na Amazon ou Shopee. Nenhum preço tem `affiliate_url` (`docs/AFFILIATES.md`, linhas 5-6; `grep affiliate_url data/catalog.json` dá 0). Sobre a busca, o AFFILIATES.md diz pra "conferir no painel se o clique em uma busca foi contado".
- Amazon Associados: a conta só é validada com pelo menos 3 vendas em 180 dias, senão é encerrada ([E-commerce na Prática](https://ecommercenapratica.com/blog/como-ser-afiliado-amazon/)). Contando da inscrição (dez/2026), o prazo vence por volta de jun/2027.
- Mercado Livre: a partir de 11/01/2027 o teto de tecnologia **continua em 5%** na janela de 24 h (3% na de 7 dias). Moda, casa e beleza sofrem corte, tecnologia não ([Investidor10](https://investidor10.com.br/noticias/afiliados-do-mercado-livre-vao-ganhar-menos-a-partir-de-janeiro-veja-as-novas-taxas-124682/), [InfoMoney](https://infomoney.com.br/mercados/mercado-livre-meli34-corta-comissao-de-afiliados-e-pode-economizar-us-113-mi)). Só o link gerado no painel (`meli.la`) rende comissão, e o código já aceita esse formato (`docs/AFFILIATES.md`, seção "Links do gerador do Mercado Livre").
- O workflow de preços falhou em `tools/test_precos.py:44` (`test_same_price_only_moves_the_date`). Sem PR de preço, o site para de recomendar por volta de 21/01 (DOSSIE). O Render grátis dorme e pode servir robots.txt bloqueando robôs (DOSSIE). O deploy estático está documentado e não foi aplicado (`docs/DEPLOY_ESTATICO.md`).
- O sitemap e o robots.txt já são gerados (`frontend/dist/robots.txt`, `sitemap.xml`), junto com 20+ páginas estáticas: comparações, placa-mãe por CPU, FPS e PC pronto ou montar.

### Debate (resumo)
1. **Divulgar agora ou primeiro consertar a base?** Diego e Patrícia queriam começar os vídeos e os anúncios esta semana, "tráfego ensina". Bruno e Luana foram contra. Um link de TikTok que cai num Render dormindo leva uns 30 s pra abrir e perde a visita, e em 21/01 o site para de recomendar. Divulgar antes disso queima o canal. **Fechamento:** nenhuma divulgação até 3 coisas estarem prontas: CI de preços consertado, site estático no ar e um teste de compra pela Shopee e pela Amazon conferido no painel. Estimativa: 2 a 3 noites.
2. **Anúncio pago agora?** Patrícia defendeu R$ 2-5/dia "pra aprender quais palavras convertem". Marcelo fez a conta (estimativa, não medição): 1 clique pago custa ~R$ 0,30-1,00. Uns 30% fazem montagem e uns 30% desses saem pra loja. Numa busca, talvez 2-3% compra, e a comissão fica entre 2% e 8% de um pedido de R$ 300-2.000. A receita por visita fica em centavos, abaixo do custo do clique. Caio lembrou que o C-11 do PRODUCT_SPEC já aponta esse risco. **Fechamento:** anúncio pago fica fora até existir link de produto com comissão e 30 dias de dados orgânicos. Patrícia votou contra.
3. **Comissão x neutralidade.** Marcelo e Renata: priorizar loja que paga é legítimo em 3 lugares. (a) Quais lojas cadastrar e coletar. (b) Qual loja aparece primeiro **para a mesma peça** quando o preço fica dentro de uma margem pequena, mostrando sempre o menor preço. (c) O destaque visual dos botões de afiliado, que o site já faz. Ninguém defendeu mexer no ranking das montagens. Caio: "comunidade BR descobre em uma semana e te bane dos grupos". **Fechamento:** consenso de seguir o `docs/AFFILIATES.md` como está e escrever a regra (b) na página /afiliados.
4. **Tirar a KaBuM! já?** O dono quer tirar. Bruno e Marcelo: a KaBuM! ainda dá 53 dos preços exibidos (API local). Tirar antes de ter preços de ML ou Shopee deixa o motor sem dados. **Fechamento:** concordar com o dono no destino, discordar no momento. A KaBuM! sai do preço exibido quando Mercado Livre e Shopee cobrirem as peças das montagens recomendadas. Até lá ela é só referência de preço, sem botão em destaque.
5. **TabNews, Product Hunt e dev.to.** Felipe queria lançar nos três. Luana: dev não é o comprador de PC de R$ 1.500, e Product Hunt em inglês não traz comprador BR. **Fechamento:** um post só no TabNews ("fiz um montador de PC em Rust, sem login"), numa noite, pra ganhar backlink e retorno técnico. Product Hunt e dev.to saem do plano (8 SIM, Felipe contra).
6. **Kit Xeon.** Diego: "kit Xeon X99" é um dos assuntos que mais rendem no TikTok de PC barato. Caio e Marcelo: o site não recomenda Xeon hoje (B19), e fazer hype de kit é o que mais queima a credibilidade. **Fechamento:** um guia honesto, "Kit Xeon X99: quando vale e quando não", sem recomendar kit, com os riscos e as buscas de afiliado. Foi aprovado com divisão (ver P07-11).

### Propostas

#### P07-01 — Base antes de tráfego: CI de preços e site estático
- Tipo: MUDAR
- O quê: corrigir `test_same_price_only_moves_the_date` para não depender do catálogo real (fixture própria), juntar o PR de preços e aplicar o `docs/DEPLOY_ESTATICO.md` no montae.site com `VITE_GOATCOUNTER` preenchido.
- Por quê: sem isso o site para de recomendar por volta de 21/01, e a primeira visita vinda de vídeo cai num servidor dormindo. Qualquer divulgação antes disso é desperdiçada.
- Esforço: M. Quem faz: ambos (código no teste e no build; dono cria o serviço estático e aponta o DNS).
- Risco/contra: o deploy estático pode quebrar alguma rota de API. O E2E `static-site.spec.ts` já cobre esse formato.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P07-02 — Teste de compra real e ritual semanal de 15 minutos
- Tipo: ADICIONAR
- O quê: o dono pede a um conhecido que compre algo barato pela busca da Shopee e da Amazon vinda do site e confere no painel, em 24-72 h, se o pedido apareceu. Depois disso, todo domingo, anota numa planilha: visitas por `utm_source`, eventos `montagem`, `procurar-na-loja` e `ir-para-loja`, e pedidos e comissão em cada painel.
- Por quê: o próprio AFFILIATES.md diz que não se sabe se o clique na busca da Shopee é contado. Sem esse teste, toda a estratégia de renda é palpite. A planilha dá a métrica norte: comissão por 100 visitas.
- Esforço: P. Quem faz: dono.
- Risco/contra: compra feita pelo próprio dono não conta na Amazon e pode violar os termos. Tem que ser outra pessoa, comprando o que ia comprar mesmo.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P07-03 — sub_id da Shopee (e tracking ID da Amazon) por canal de chegada
- Tipo: MUDAR
- O quê: guardar em memória (variável de módulo, sem cookie nem storage, igual ao `firstView` de `analytics.ts`) o `utm_source` da chegada e usá-lo como `sub_id` no link da Shopee (`storeSearch.ts:29`), com valor padrão `montae`. Na Amazon, o dono cria no painel IDs de rastreamento por canal (por exemplo um pra TikTok e outro pra guia) e o código escolhe a tag pelo mesmo `utm_source`, a partir de uma lista fixa.
- Por quê: o GoatCounter diz de onde vêm as visitas, mas só o painel do afiliado diz de onde vem o dinheiro. Isso transforma "o TikTok dá retorno?" numa resposta com número.
- Esforço: P. Quem faz: ambos.
- Risco/contra: `utm_source` é texto livre na URL. Precisa de uma lista fixa de valores aceitos, senão alguém injeta qualquer coisa no link. A política de privacidade continua valendo, porque nada é guardado.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Caio: "não é minha área").

#### P07-04 — "Salvar imagem da montagem" pra Status, Discord e grupo
- Tipo: ADICIONAR
- O quê: na folha (PickSheet), um botão que desenha num `<canvas>` (sem dependência nova) uma imagem 1080×1350 com o logo, as peças, o total, "preços vistos em DD/MM", o aviso de risco quando houver e `montae.site` em destaque. Usa `navigator.share({files})` quando o navegador suporta e, se não, baixa o PNG.
- Por quê: num site sem login, o loop de compartilhamento é o único crescimento que não custa noite do dono. Uma imagem com preço é o formato que circula em grupo de WhatsApp e em canal #montagens do Discord. O link puro mostra a prévia genérica (`index.html:14`).
- Esforço: M. Quem faz: código.
- Risco/contra: imagem com preço velho circulando por semanas. A data na imagem e "preço pode ter mudado" resolvem isso. Precisa seguir a identidade visual (folha clara, laranja #FF6A1F).
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 (Bruno: prefere fazer P07-05 e P07-06 antes; aceita como segunda onda).

#### P07-05 — Botão "Mandar no WhatsApp"
- Tipo: ADICIONAR
- O quê: ao lado de "Copiar lista", um link `https://wa.me/?text=` com o `listText` já existente, mais `?utm_source=whatsapp&utm_medium=share` na URL da montagem.
- Por quê: o texto já está pronto e é bom. É o caminho mais curto pro maior canal de compartilhamento do Brasil, e com UTM o painel mede o loop.
- Esforço: P. Quem faz: código.
- Risco/contra: o texto é longo e o WhatsApp corta prévias longas, mas aceita a mensagem inteira.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P07-06 — Guias de R$ 1.000 e R$ 1.500 (Econômico, com risco escrito)
- Tipo: ADICIONAR
- O quê: incluir `100_000` e `150_000` em `BUDGETS_CENTS` (`capture-guides.mjs:7`), pedindo `store_sold_only: false` de forma explícita. As páginas `/pc-ate-1000-reais` e `/pc-ate-1500-reais` mostram o kit i5-3470/H61 com o bloco "sai barato porque tem risco" e a alternativa Seguro (R$ 1.877).
- Por quê: é a faixa do público declarado e a do conteúdo que mais circula ("PC por mil reais"). Hoje nenhuma página indexável cobre essa faixa, embora o motor já monte PC de R$ 848-1.185.
- Esforço: P a M. Quem faz: código.
- Risco/contra: o R$ 1.000 não tem placa de vídeo (gráfico integrado do i5-3470). A página precisa dizer "estudo, escritório, jogos leves", senão vira promessa falsa e reclamação na comunidade.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 (Marcelo: teme indexar kit com risco; aceitou se o risco vier antes do preço).

#### P07-07 — Calendário de 3 janelas: volta às aulas, restituição do IR e Black Friday
- Tipo: ADICIONAR
- O quê: jan-fev, guia "PC pra estudar e home office até R$ 1.500" (uso `trabalho`) e vídeos com esse tema. Mai-jul, quando saem os lotes de restituição (conferir as datas da Receita em 2027), "PC com a restituição do IR". Nov, uma página "Black Friday: como saber se o preço caiu" que usa a data dos preços do próprio site. Nada de garimpar oferta à mão.
- Por quê: a procura por PC barato tem pico nessas épocas. Lançar páginas com 4-6 semanas de antecedência dá tempo de indexar (opinião, sem número de mercado medido).
- Esforço: P por janela. Quem faz: ambos.
- Risco/contra: virar blog de oferta, o que contraria a decisão do dono de não garimpar. Cada página precisa sair do motor, não de escolha manual.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 (Bruno NÃO: "só depois de P07-01 a 06"; Felipe ABST).

#### P07-08 — Um vídeo por semana gravado da tela do próprio site
- Tipo: ADICIONAR
- O quê: uma noite por semana, o dono grava a tela (sem rosto, como no canal faceless que já tem) com o formato "coloquei R$ X no Montaê e ele montou isso". Mostra a folha, os riscos e o total, e o link vai na bio com `utm_source=tiktok&utm_campaign=<orçamento>`. A mesma peça vai pra TikTok, Shorts e Reels. Começar por R$ 1.970 (com RX 580) e R$ 1.000.
- Por quê: o produto vira o roteiro, sem garimpo. O aviso de risco escrito diferencia o site do "PC gamer de 800 reais roda tudo". O sub_id (P07-03) mostra se isso vira comissão.
- Esforço: P por semana (uma noite). Quem faz: dono.
- Risco/contra: alcance orgânico imprevisível. Manter 8 semanas antes de julgar. FPS só onde `docs/DESEMPENHO.md` tiver dado.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Caio).

#### P07-09 — Comunidades: responder com link, nunca anunciar
- Tipo: ADICIONAR
- O quê: o dono responde 2-3 dúvidas por semana de "monta um PC com R$ X" em subreddits BR de hardware, servidores de Discord e grupos de Facebook. Cola a lista do "Copiar lista" com o link e diz que é o autor do site. Ler a regra de autopromoção de cada lugar antes. Posta pedindo crítica só uma vez por comunidade, e só depois de P07-01.
- Por quê: é o tráfego de maior intenção de compra que existe de graça. A pessoa está prestes a comprar. A crítica pública também acha erro de catálogo.
- Esforço: P (30-40 min por noite, 2 noites por semana). Quem faz: dono.
- Risco/contra: banimento por spam se virar copiar e colar. Recomendação errada fica pública e queima o nome.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P07-10 — Montaê como ferramenta de orçamento do próprio serviço de montagem do dono
- Tipo: ADICIONAR
- O quê: o dono também monta PCs para clientes. A ideia é entregar todo orçamento ao cliente como um link ou imagem do Montaê e oferecer o mesmo uso a 3-5 técnicos e lojinhas do bairro ("mande o orçamento pro cliente sem planilha").
- Por quê: são os primeiros usuários reais com compra garantida, o que pode gerar as 3 vendas da Amazon em 180 dias. Também traz retorno de quem monta PC todo dia e prova social local.
- Esforço: P. Quem faz: dono.
- Risco/contra: técnico prefere vender a peça ele mesmo. A oferta tem que ser "orçamento rápido e organizado", não "perca sua margem".
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Patrícia).

#### P07-11 — Guia honesto "Kit Xeon X99: quando vale e quando não"
- Tipo: ADICIONAR
- O quê: uma página estática que explica, com os dados de `cpu_support` e os riscos do B19 e do B30, por que o site não recomenda kit Xeon hoje e quando ele vale (o que conferir na placa, BIOS, fonte). Termina com as buscas de afiliado e liga o AliExpress quando o programa estiver confirmado (`ALIEXPRESS_APPROVED`).
- Por quê: "kit Xeon" é um dos assuntos que mais rendem no conteúdo de PC barato (opinião do criador, sem número medido). Uma página honesta pega a busca sem contrariar o motor.
- Esforço: M. Quem faz: código.
- Risco/contra: parecer que o site recomenda kit. Precisa de um aviso claro e da troca por recomendação quando o B19 for resolvido.
- Votos do painel: SIM 6 / NÃO 3 / ABST 1 (Caio, Marcelo e Bruno NÃO: risco de imagem e prioridade baixa; Felipe ABST).

#### P07-12 — Link de produto do Mercado Livre só pras peças que mais aparecem
- Tipo: ADICIONAR
- O quê: listar as ~15 peças que aparecem nas montagens recomendadas de R$ 1.000 a 3.000, achar o anúncio equivalente no ML e cadastrar preço, `url` e `affiliate_url` `meli.la` (o formato o código já aceita). Feito uma vez, renovado junto com os preços.
- Por quê: tecnologia manteve 5% no ML depois de 11/01. Um link de produto converte muito melhor que uma busca (opinião). É o caminho pra tirar a KaBuM! do preço exibido, como o dono quer.
- Esforço: M. Quem faz: dono (gerar os links no painel) e código (catálogo).
- Risco/contra: é trabalho manual, coisa que o dono não quer. O preço do ML muda rápido. Precisa entrar no ciclo de validade de 7 e 30 dias já existente.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1 (Bruno e Luana NÃO: esperar o resultado de P07-02 pra saber se a busca já paga; Caio ABST).

#### P07-13 — Sem anúncio pago até ter link de produto e 30 dias de dados
- Tipo: REMOVER (do plano atual)
- O quê: não gastar com Google ou Meta Ads no Montaê até existirem (a) links de produto com comissão (P07-12) e (b) 30 dias de comissão por 100 visitas medida (P07-02). Depois disso, teste máximo de R$ 5/dia por 7 dias, só pra página de R$ 1.500.
- Por quê: pela conta do debate (estimativa), a receita por visita fica abaixo do custo do clique. O C-11 também alerta pra cláusulas de programa que proíbem busca paga.
- Esforço: P. Quem faz: dono (decisão).
- Risco/contra: perde aprendizado de palavras-chave. O Search Console (grátis) mostra as buscas orgânicas que já acontecem.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 (Patrícia NÃO: queria R$ 2/dia já, pra aprender).

### O que o painel NÃO promete
- Estimativa, não medição: com 500 visitas por mês e só links de busca, a renda fica na casa de dezenas de reais por mês. Centenas de reais pedem milhares de visitas e links de produto. Nada disso foi medido ainda.
- A conta da Amazon pode ser encerrada se não sair 3 vendas até ~jun/2027. Nenhuma proposta garante isso.
- Alcance de TikTok e posição no Google não se controlam. O painel promete um processo de 8 semanas medido por canal, não um resultado.
- Nada aqui funciona se os preços vencerem em 21/01: P07-01 vem antes de tudo.
