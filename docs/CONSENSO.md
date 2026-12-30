# Consenso dos 100 especialistas sobre o Montaê

Rodada de 30/12/2026, em cima da `main` de 24/12 (`6cfe867`). Dez painéis de dez especialistas (hardware no Brasil;
afiliados; SEO; conversão; confiança e jurídico; psicologia do consumidor; growth; dados e preços; engenharia; usuários
e celular) leram o código, o catálogo e a API rodando localmente, e pesquisaram fatos de mercado na web. Cada painel
discutiu e fez propostas (128 no total); as parecidas foram juntadas em 67 itens, e os 100 votaram em todos.

São personas de IA, não pessoas. Nenhum usuário real testou o site, e o site no ar (montae.site) não pôde ser aberto
desta máquina: tudo saiu do repositório e da API local. O material bruto está em `docs/especialistas/`.

**Regra de classificação:** Consenso = 70 ou mais SIM em 100. Maioria = 44 ou mais SIM e pelo menos 4 vezes mais SIM que
NÃO (muita abstenção é de quem estava fora da área). Rejeitado = menos de 50 SIM com 20 ou mais NÃO. Dividido = o resto.
Prioridade 1 = agora (2 semanas), 2 = depois disso, 3 = quando sobrar tempo.

## O que já foi feito (30/12/2026, PRs 77 e 78)

**Correção:** o texto abaixo trata `montae.site` como o endereço do site. Esse domínio não está registrado. O site estático
está no ar em `https://montae-site.onrender.com`, com canonical, sitemap e robots certos (C03 feito). O `robots.txt` que
bloqueia tudo é o da API, `montae.onrender.com`, e é de propósito. C04 só existe se o dono comprar um domínio.

| Estado | Itens |
| --- | --- |
| Feito | C01, C02 (publica pelo próprio Actions, sem token extra), C03, C06, C18, C22, C31 a C33, C35, C36 (aviso na Shopee), C38, C39, C41, C43 a C47, C49, C55, C56, C61, C66 |
| Feito em parte | C05 (a Home acorda a API; falta o monitor externo), C07 (Shopee sim, Amazon depende de criar IDs no painel), C21 (entrou a RTX 3050 6 GB; a RX 6600 não está à venda na KaBuM!), C23 (16 GB pedidos, sem exigir dois pentes), C37 (falta e-mail no domínio), C48 (WhatsApp sim, imagem não), C54 (só em Estudo e trabalho) |
| Espera chave ou painel do dono | C08 a C16, C26, C60, C62 |
| Não vale agora | C64: a recomendação responde em cerca de 1 s em produção. C28: as peças caras sustentam as páginas de comparação. C30: o histórico do `data/catalog.json` no Git já guarda os preços |
| Aberto | C17, C24, C25, C29, C34, C40, C42, C50, C52, C53, C57, C58, C63, C65 |

## A conclusão em cinco linhas
1. **Hoje o site não ganha nada por clique em preço.** Os 72 preços do catálogo são da KaBuM! (59) e da Terabyte (13),
   que não pagam comissão ao Montaê, e nenhum tem `affiliate_url`. A renda possível vem só dos botões de busca na Amazon e
   na Shopee, que abrem uma busca, não o produto.
2. **Por volta de 21/01/2027 o site para de recomendar** se ninguém mexer: o robô de preços de 28/12 ficou travado num
   teste que lê o catálogo real (`tools/test_precos.py`), o PR nunca foi aberto (o Actions não pode abrir PR neste repo),
   e os 13 preços da Terabyte não são lidos pelo robô.
3. **O Google quase não consegue ler o site:** o Render grátis dormindo responde `robots.txt` bloqueando tudo, e o
   canonical, o sitemap e o og apontam para `montae.onrender.com`, não para `montae.site`.
4. **De R$ 1.000 a R$ 1.800, a única opção em destaque é um kit de risco** (i5-3470 de 2012, vendedor nota 2,7), e o
   risco aparecia depois dos botões de compra. O modo Seguro só começa em R$ 1.877,80.
5. **Nenhum especialista promete renda alta.** A estimativa do painel de afiliados (só estimativa, nada medido): R$ 16 a 42
   por mês com 1.000 visitas, R$ 160 a 420 com 10.000. Para o próximo mês, perto de R$ 0 a 30. O tráfego pesa mais que
   a escolha da loja.

## Plano por ondas (itens aprovados, na ordem que os votos pedem)

**Onda 0, base (sem isso nada rende):** C01 destravar os preços automáticos; C03 site estático; C04 `montae.site` como
único endereço, com Search Console; C05 monitor do `/health`; C06 e C07 medir de onde vem cada clique e cada comissão;
C08 uma compra de teste real por outra pessoa, para confirmar que a comissão da busca aparece no painel.

**Onda 1, transformar clique em comissão:** C09 e C10 ligar as APIs da Shopee e do AliExpress e fixar anúncios por ID, com
revisão humana nas primeiras semanas (era a objeção de quem votou NÃO); C12 link de produto nas ~15 peças que mais aparecem;
C13 botão vai ao anúncio quando há oferta paga; C14 desempate de loja só para a mesma peça; C15 KaBuM! sai peça por peça;
C18 textos honestos sobre comissão; C21 e C22 placas de vídeo certas (RX 6600, sem RX 550 em jogos).

**Onda 2, confiança e conversão (feita neste PR, na parte de interface):** C31, C32, C33, C35, C43, C44, C45, C46, C47,
C48, C49 e a parte de UI de C41. Ver `docs/UI-SUGESTOES.md`.

**Onda 3, conteúdo e distribuição:** C55 guias "PC até R$ 1.000" e "até R$ 1.500"; C56 título e data nas páginas; C60
divulgação feita pelo dono (comunidades, um vídeo por semana, o próprio serviço de montagem); C62 cinco testes reais pelo
celular.

## Onde os especialistas discordam do dono
- **Tirar a KaBuM! já (C15, 82 SIM):** a maioria concorda em tirar, mas peça por peça. Hoje ela dá 59 dos 72 preços e é a
  única loja lida automaticamente; sem ela, o modo Seguro deixa de existir. Sai de cada categoria quando houver 3 ou mais
  peças em loja que paga.
- **Priorizar quem paga comissão (C14, 75 SIM):** vale só na exibição e só para a MESMA peça, nunca na ordem das montagens.
  A cédula foi escrita por engano com "o maior entre 2% e R$ 10"; os painéis tinham proposto o **menor** dos dois, e os 14
  NÃO vieram disso. Fica valendo a versão mais estrita: a loja que paga aparece primeiro se custar no máximo o menor entre
  2% e R$ 10 a mais, com a diferença escrita, e a regra publicada na página de afiliados antes de valer.

## O que só o dono pode fazer
- Juntar o PR de preços depois do conserto do teste, conferir a Vinik RX 580 (subiu 32% e ficou retida) e conferir uma vez
  os 13 preços da Terabyte antes de 11/01.
- Cadastrar os segredos da API do AliExpress e da Shopee no repositório; gerar os links `meli.la` no painel do Mercado Livre.
- Criar o site estático no painel do Render (ou Cloudflare Pages), apontar `montae.site` e verificar no Search Console.
- Fazer a compra de teste com outra pessoa e ver se ela aparece nos painéis da Shopee e da Amazon.
- Lembrar do prazo da Amazon: 3 vendas em 180 dias desde a inscrição (vence por volta de junho de 2027).

## O que nenhum especialista promete
Que o Montaê vire o maior site de PC do Brasil, um número de visitas ou de vendas, ou que o Google indexe em um prazo
certo. Ninguém mediu volume de busca, conversão ou receita por clique: os números acima são estimativas com premissas
escritas em `docs/especialistas/painel-02.md`. As taxas de comissão vieram de blogs e precisam ser conferidas nos painéis.

## Todos os itens e votos

### Consenso (37)

| Item | O quê | SIM/NÃO/ABST | Prioridade | Fontes |
| --- | --- | --- | --- | --- |
| C01 | Destravar a atualização automática de preços: testes de tools/ sem depender do catálogo real; o dono abre/junta o PR de 28/12; plano até 11/01 (conferir os 13 preços da Terabyte, aceitar a Vinik RX 580). | 97/0/3 | 1 | P08-01 P08-04 P09-07 P07-01 |
| C18 | Textos honestos: corrigir "ele não sabe quais lojas pagam comissão"; "menor preço entre as lojas que acompanhamos"; divulgação de afiliado conforme CDC/CONAR. | 95/0/5 | 1 | P02-10 |
| C03 | Publicar o site estático (Render Static já documentado, ou Cloudflare Pages) e tirar as páginas do serviço que dorme. | 90/0/10 | 1 | P03-01 P09-03 |
| C19 | NÃO fazer agora: cashback, PC sob encomenda, anúncio pago (até ter link de produto e 30 dias de dados). | 88/3/9 | 1 | P02-12 P07-13 |
| C31 | Risco antes do primeiro botão de compra: frase curta (risk_summary) logo abaixo do título e na aba. | 86/3/11 | 1 | P05-01 P04-04 |
| C43 | Atalhos de valor do tamanho do público (R$ 1.000, 1.500, 2.000, 3.000) e exemplo da Home em R$ 3.000, honesto e menor no celular. | 85/2/13 | 1 | P04-06 P06-06 P10-02 P10-08 |
| C04 | montae.site como host único: canonical, og, sitemap, robots, scripts; 301 do onrender; Search Console, Bing e IndexNow no domínio certo. | 81/0/19 | 1 | P03-02 P03-03 P09-02 |
| C08 | Teste de compra real, feito por outra pessoa, pela busca da Shopee e da Amazon, para confirmar que a comissão aparece; depois um ritual semanal de 15 min. | 84/0/16 | 1 | P07-02 |
| C06 | Medição de verdade sem dado pessoal: saída por loja, peça, posição e página; funil por faixa e modo; cliques nos guias estáticos. | 92/0/8 | 1 | P02-07 P04-01 P03-07 P10-11 |
| C67 | Tirar do plano Discover e páginas de promoção. | 70/5/25 | 1 | P03-15 |
| C05 | Monitor externo grátis do /health conferindo o texto "status":"ok" (mantém a API acordada e avisa preço vencido) + chamar /health ao abrir a Home. | 78/4/18 | 1 | P09-01 P03-11 P04-07 |
| C35 | Explicar "sem Windows 11" em língua de gente (Windows 10 com atualização até out/2027, Linux, Valorant exige TPM no 11). | 82/0/18 | 1 | P05-05 P10-04 |
| C48 | Compartilhar: botão "Mandar no WhatsApp" e "Salvar imagem da montagem". | 82/2/16 | 1 | P04-10 P07-05 P07-04 |
| C55 | Guias "PC até R$ 1.000" e "até R$ 1.500" no Econômico, risco antes da lista. | 84/2/14 | 1 | P03-04 P07-06 |
| C07 | sub_id da Shopee e tracking ID da Amazon por página e canal de chegada, para saber o que gera comissão. | 82/0/18 | 1 | P03-06 P07-03 |
| C22 | Tirar a RX 550 das montagens de jogos e rebaixar a RX 580 2048SP para classe 3, com isso no nome. | 70/3/27 | 1 | P01-06 P01-09 |
| C12 | Link de produto afiliado (meli.la, Shopee, AliExpress) nas ~15 peças que mais aparecem nas montagens, gerado em lote uma vez. | 86/4/10 | 1 | P04-03 P02-03 P07-12 P08-08 |
| C15 | KaBuM! sai peça por peça, como referência de preço, até cada categoria ter 3+ peças em loja que paga (contraria a vontade do dono de tirar já). | 82/5/13 | 1 | P02-04 P08-09 |
| C62 | Cinco testes remotos pelo celular com pessoas reais, antes e depois das mudanças. | 76/0/24 | 1 | P10-12 |
| C45 | Botões de compra com verbo visível ("Buscar na Amazon"), link do preço legível e com o mesmo peso, régua de preço de referência junto. | 72/12/16 | 2 | P04-02 P10-07 P06-08 |
| C33 | Bloco "Antes de pagar" acionável (checklist de kit chinês, vendedor parceiro e importado: pagar pelo site, gravar a abertura, 7 dias do CDC), recolhido para cortar texto. | 84/0/16 | 2 | P05-04 P06-05 P01-12 P04-05 |
| C32 | Quando só sobram kits de risco, a alternativa sem risco aparece no topo. | 78/3/19 | 2 | P05-03 |
| C09 | Ligar as APIs da Shopee e do AliExpress (o dono cadastra os segredos) e publicar ofertas pagas por PR automático. | 74/8/18 | 2 | P02-01 P08-07 |
| C10 | "Oferta fixada": aprovar cada anúncio uma vez (por ID) e um atualizador diário lê preço e link de afiliado pelas APIs. | 75/1/24 | 2 | P08-05 P08-06 |
| C44 | Uso (jogos/trabalho) e modo (Econômico/Seguro) visíveis no formulário da Home. | 72/1/27 | 2 | P10-01 |
| C47 | Cortar texto e jargão: tirar contagens gigantes (43.669 montagens), traduzir soquete/BIOS/dual channel, linguagem simples. | 79/3/18 | 2 | P04-12 P06-11 P06-12 P10-09 |
| C60 | Distribuição pelo dono: responder em comunidades com link certo, um vídeo/Short por semana gravado do site, usar o Montaê nos orçamentos do próprio serviço de montagem, calendário de volta às aulas/IR/Black Friday. | 79/1/20 | 2 | P03-13 P07-09 P03-14 P07-08 P07-10 P07-07 |
| C02 | PR de preços com auto-merge por token próprio, diff das recomendações canônicas no corpo do PR (trava se um cenário ficar vazio), segunda leitura resolve alta grande, no máximo 1 deploy por dia. | 77/5/18 | 2 | P08-02 P08-03 P08-11 P08-14 |
| C21 | Cadastrar as placas de vídeo que faltam, com a RX 6600 como âncora (e regra de Resizable BAR antes de Intel Arc). | 71/0/29 | 2 | P01-04 |
| C37 | Página /termos sem cláusula exculpatória, e-mail no domínio e um "Quem faz" mínimo. | 74/0/26 | 2 | P05-09 P05-10 |
| C13 | Quando a peça tem oferta paga, o botão leva ao anúncio; a busca vira reserva. | 89/0/11 | 2 | P02-09 |
| C36 | Imposto: aviso também na Shopee, conta por item, CBS 2027. | 70/0/30 | 2 | P05-07 |
| C26 | Modo Seguro passa a aceitar o que a Amazon vende e entrega e as Lojas Oficiais do Mercado Livre. | 73/2/25 | 2 | P01-05 |
| C49 | "Copiar lista" inclui o que fica fora da conta (monitor, teclado...). | 80/0/20 | 1 | P06-10 |
| C14 | Desempate de loja só na exibição e só para a MESMA peça: mostra a loja que paga se custar no máximo max(2%, R$ 10) a mais, com a diferença escrita; regra publicada no ROADMAP e na página de afiliados antes de valer. Ranking das montagens continua neutro. | 75/14/11 | 2 | P02-05 P05-08 P08-10 P01-13 |
| C39 | "Achou um erro neste PC?" com página de correções. | 81/0/19 | 2 | P05-13 |
| C61 | Checklist dos 7 dias depois que as peças chegam. | 70/0/30 | 3 | P06-13 |

### Maioria (25)

| Item | O quê | SIM/NÃO/ABST | Prioridade | Fontes |
| --- | --- | --- | --- | --- |
| C17 | Plano para as 3 vendas da Amazon em 180 dias (Amazon como primeiro botão nos acessórios). | 67/1/32 | 2 | P02-08 |
| C34 | Na linha do kit, nada de busca genérica em marketplace (ou rótulo honesto que some quando o risco é o vendedor). | 66/13/21 | 2 | P05-02 P04-11 |
| C41 | Próximo passo (upgrade): teto de 20% ou R$ 400 até R$ 3.000, um salto só, valor original sempre na tela, dizendo o que muda na prática e que tudo bem não ir. | 69/4/27 | 2 | P06-01 P06-02 P06-03 |
| C56 | Título/description da Home com o que se pesquisa; data "Atualizado em", autoria e Article/ItemList (sem Offer). | 69/0/31 | 2 | P03-05 P03-08 |
| C11 | AliExpress pelo afiliado direto (Portals/Open Platform) em vez de esperar a Awin; religar a busca no AliExpress. | 66/3/31 | 2 | P02-02 |
| C38 | Segurança: limite de taxa no /r/, HSTS e Permissions-Policy. | 63/0/37 | 2 | P05-11 P05-12 |
| C65 | Medir o Render de verdade, conferir os minutos de build e escrever a regra de quando pagar os US$ 7. | 60/0/40 | 2 | P09-08 P09-10 |
| C23 | 16 GB em dois pentes quando a GPU for classe 4 ou mais. | 54/10/36 | 2 | P01-08 |
| C63 | Home e catálogo sem chamar a API (capturados no build, como os guias). | 66/1/33 | 2 | P09-04 |
| C52 | Bloco "Roda o quê?" com jogos e só testes publicados. | 68/5/27 | 2 | P10-03 |
| C46 | Diferença em reais nas abas das opções. | 67/0/33 | 2 | P06-07 |
| C16 | Terabyte pela Lomadee (até 2%). | 64/4/32 | 3 | P02-06 |
| C66 | Fixar as Actions por SHA, Dependabot só para Actions, corrigir o comentário de custo do CI e proteger as rotinas agendadas (60 dias). | 45/1/54 | 3 | P09-09 P09-11 |
| C57 | Priorizar páginas de compatibilidade e de faixa baixa em vez de fichas de peça. | 56/1/43 | 2 | P03-09 |
| C53 | "Já tenho placa de vídeo" com placas comuns sem preço e "Já tenho" em um toque no catálogo. | 59/1/40 | 3 | P10-05 P10-06 |
| C29 | Alerta de preço fora da curva. | 64/0/36 | 2 | P01-10 |
| C58 | Guia honesto "Kit Xeon X99: quando vale e quando não". | 60/13/27 | 3 | P03-10 P07-11 |
| C40 | A nota do vendedor também envelhece, como o preço. | 62/10/28 | 2 | P05-06 |
| C30 | Gravar histórico de preço (sem alerta ao usuário ainda). | 62/3/35 | 3 | P08-13 |
| C64 | Cache em memória das recomendações e lista de revisão só quando a pessoa abrir. | 46/1/53 | 3 | P09-05 P09-06 |
| C42 | "Compre agora, adicione a placa de vídeo depois", com o motor conferindo a fonte (muda o contrato da API). | 58/7/35 | 3 | P06-04 |
| C28 | Arquivar peças que não servem ao público de R$ 1.000 a 3.000. | 56/9/35 | 3 | P01-11 |
| C24 | Regra de PCIe (versão da placa x linhas da GPU) como aviso, sem bloquear. | 44/8/48 | 3 | P01-03 |
| C54 | Aviso de RAM e dica de Linux para quem usa para trabalho/programação. | 45/5/50 | 3 | P10-10 |
| C50 | Caixa "já comprei" por peça, salva no aparelho. | 58/2/40 | 3 | P04-08 |

### Dividido (1)

| Item | O quê | SIM/NÃO/ABST | Prioridade | Fontes |
| --- | --- | --- | --- | --- |
| C25 | Trazer Xeon/X99 de volta: kits com memória pela API do AliExpress, imposto somado, mais um cooler LGA2011-3 barato e um gabinete ATX. | 55/17/28 | 2 | P01-01 P01-02 P08-12 |

- **C25, quem votou NÃO:** Dr. Henrique: kit importado que troca de CPU sem aviso é o maior risco de reclamação; só depois do B19 e com aprovação humana do anúncio. Sem a lista de CPUs aceitas pela placa (B19) o site passaria a recomendar kit sem confirmação, o que fere a confiança das páginas.

### Rejeitado (4)

| Item | O quê | SIM/NÃO/ABST | Prioridade | Fontes |
| --- | --- | --- | --- | --- |
| C27 | Kit i5-3470 só para estudo/escritório, fora de jogos. | 42/24/34 | 2 | P01-07 |
| C51 | Mostrar parcelas "10x sem juros" quando houver, com uma linha honesta sobre juros do cartão. | 49/23/28 | 3 | P04-09 P06-09 |
| C20 | Apoio via PIX na página de método e no fim da lista. | 45/26/29 | 3 | P02-11 |
| C59 | llms.txt gerado no build com o domínio certo. | 29/19/52 | 3 | P03-12 |

- **C27, quem votou NÃO:** Bruno e Juliana: i5-3470 com RX 580 roda e-sports e é o PC real de quem tem R$ 2 mil. Diego e Camila: tirar o kit das montagens de jogos deixa a faixa de R$ 2.000 sem opção (e sem clique) até o X99 voltar.
- **C51, quem votou NÃO:** Carlos: mais um número na folha, e a parcela encolhe o preço na percepção de quem já está apertado. Marcos: o parcelamento muda por loja e cartão; mostrar 10x de uma loja e mandar a pessoa para outra engana.
- **C20, quem votou NÃO:** Patrícia e Edson: distrai do botão de compra e rende pouco com tráfego baixo. Diego e Marcos acham que o bloco de apoio distrai do botão de compra, que é a receita principal.
- **C59, quem votou NÃO:** Marina e Carlos: efeito provavelmente nulo; a noite rende mais em catálogo e preço. Diego e Thiago: efeito provavelmente nulo; a noite rende mais em links pagos.
