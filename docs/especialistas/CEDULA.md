# Cédula da votação geral (67 itens, consolidados das 128 propostas dos 10 painéis)

Cada item junta propostas parecidas; as fontes estão entre colchetes (ver painel-NN.md para o argumento completo).

## Base (sem isso nada rende)
C01 Destravar a atualização automática de preços: testes de tools/ sem depender do catálogo real; o dono abre/junta o PR de 28/12; plano até 11/01 (conferir os 13 preços da Terabyte, aceitar a Vinik RX 580). [P08-01 P08-04 P09-07 P07-01]
C02 PR de preços com auto-merge por token próprio, diff das recomendações canônicas no corpo do PR (trava se um cenário ficar vazio), segunda leitura resolve alta grande, no máximo 1 deploy por dia. [P08-02 P08-03 P08-11 P08-14]
C03 Publicar o site estático (Render Static já documentado, ou Cloudflare Pages) e tirar as páginas do serviço que dorme. [P03-01 P09-03]
C04 montae.site como host único: canonical, og, sitemap, robots, scripts; 301 do onrender; Search Console, Bing e IndexNow no domínio certo. [P03-02 P03-03 P09-02]
C05 Monitor externo grátis do /health conferindo o texto "status":"ok" (mantém a API acordada e avisa preço vencido) + chamar /health ao abrir a Home. [P09-01 P03-11 P04-07]
C06 Medição de verdade sem dado pessoal: saída por loja, peça, posição e página; funil por faixa e modo; cliques nos guias estáticos. [P02-07 P04-01 P03-07 P10-11]
C07 sub_id da Shopee e tracking ID da Amazon por página e canal de chegada, para saber o que gera comissão. [P03-06 P07-03]
C08 Teste de compra real, feito por outra pessoa, pela busca da Shopee e da Amazon, para confirmar que a comissão aparece; depois um ritual semanal de 15 min. [P07-02]

## Afiliados e lojas
C09 Ligar as APIs da Shopee e do AliExpress (o dono cadastra os segredos) e publicar ofertas pagas por PR automático. [P02-01 P08-07]
C10 "Oferta fixada": aprovar cada anúncio uma vez (por ID) e um atualizador diário lê preço e link de afiliado pelas APIs. [P08-05 P08-06]
C11 AliExpress pelo afiliado direto (Portals/Open Platform) em vez de esperar a Awin; religar a busca no AliExpress. [P02-02]
C12 Link de produto afiliado (meli.la, Shopee, AliExpress) nas ~15 peças que mais aparecem nas montagens, gerado em lote uma vez. [P04-03 P02-03 P07-12 P08-08]
C13 Quando a peça tem oferta paga, o botão leva ao anúncio; a busca vira reserva. [P02-09]
C14 Desempate de loja só na exibição e só para a MESMA peça: mostra a loja que paga se custar no máximo max(2%, R$ 10) a mais, com a diferença escrita; regra publicada no ROADMAP e na página de afiliados antes de valer. Ranking das montagens continua neutro. [P02-05 P05-08 P08-10 P01-13]
C15 KaBuM! sai peça por peça, como referência de preço, até cada categoria ter 3+ peças em loja que paga (contraria a vontade do dono de tirar já). [P02-04 P08-09]
C16 Terabyte pela Lomadee (até 2%). [P02-06]
C17 Plano para as 3 vendas da Amazon em 180 dias (Amazon como primeiro botão nos acessórios). [P02-08]
C18 Textos honestos: corrigir "ele não sabe quais lojas pagam comissão"; "menor preço entre as lojas que acompanhamos"; divulgação de afiliado conforme CDC/CONAR. [P02-10]
C19 NÃO fazer agora: cashback, PC sob encomenda, anúncio pago (até ter link de produto e 30 dias de dados). [P02-12 P07-13]
C20 Apoio via PIX na página de método e no fim da lista. [P02-11]

## Catálogo e hardware
C21 Cadastrar as placas de vídeo que faltam, com a RX 6600 como âncora (e regra de Resizable BAR antes de Intel Arc). [P01-04]
C22 Tirar a RX 550 das montagens de jogos e rebaixar a RX 580 2048SP para classe 3, com isso no nome. [P01-06 P01-09]
C23 16 GB em dois pentes quando a GPU for classe 4 ou mais. [P01-08]
C24 Regra de PCIe (versão da placa x linhas da GPU) como aviso, sem bloquear. [P01-03]
C25 Trazer Xeon/X99 de volta: kits com memória pela API do AliExpress, imposto somado, mais um cooler LGA2011-3 barato e um gabinete ATX. [P01-01 P01-02 P08-12]
C26 Modo Seguro passa a aceitar o que a Amazon vende e entrega e as Lojas Oficiais do Mercado Livre. [P01-05]
C27 Kit i5-3470 só para estudo/escritório, fora de jogos. [P01-07]
C28 Arquivar peças que não servem ao público de R$ 1.000 a 3.000. [P01-11]
C29 Alerta de preço fora da curva. [P01-10]
C30 Gravar histórico de preço (sem alerta ao usuário ainda). [P08-13]

## Confiança e risco
C31 Risco antes do primeiro botão de compra: frase curta (risk_summary) logo abaixo do título e na aba. [P05-01 P04-04]
C32 Quando só sobram kits de risco, a alternativa sem risco aparece no topo. [P05-03]
C33 Bloco "Antes de pagar" acionável (checklist de kit chinês, vendedor parceiro e importado: pagar pelo site, gravar a abertura, 7 dias do CDC), recolhido para cortar texto. [P05-04 P06-05 P01-12 P04-05]
C34 Na linha do kit, nada de busca genérica em marketplace (ou rótulo honesto que some quando o risco é o vendedor). [P05-02 P04-11]
C35 Explicar "sem Windows 11" em língua de gente (Windows 10 com atualização até out/2027, Linux, Valorant exige TPM no 11). [P05-05 P10-04]
C36 Imposto: aviso também na Shopee, conta por item, CBS 2027. [P05-07]
C37 Página /termos sem cláusula exculpatória, e-mail no domínio e um "Quem faz" mínimo. [P05-09 P05-10]
C38 Segurança: limite de taxa no /r/, HSTS e Permissions-Policy. [P05-11 P05-12]
C39 "Achou um erro neste PC?" com página de correções. [P05-13]
C40 A nota do vendedor também envelhece, como o preço. [P05-06]

## Conversão e psicologia
C41 Próximo passo (upgrade): teto de 20% ou R$ 400 até R$ 3.000, um salto só, valor original sempre na tela, dizendo o que muda na prática e que tudo bem não ir. [P06-01 P06-02 P06-03]
C42 "Compre agora, adicione a placa de vídeo depois", com o motor conferindo a fonte (muda o contrato da API). [P06-04]
C43 Atalhos de valor do tamanho do público (R$ 1.000, 1.500, 2.000, 3.000) e exemplo da Home em R$ 3.000, honesto e menor no celular. [P04-06 P06-06 P10-02 P10-08]
C44 Uso (jogos/trabalho) e modo (Econômico/Seguro) visíveis no formulário da Home. [P10-01]
C45 Botões de compra com verbo visível ("Buscar na Amazon"), link do preço legível e com o mesmo peso, régua de preço de referência junto. [P04-02 P10-07 P06-08]
C46 Diferença em reais nas abas das opções. [P06-07]
C47 Cortar texto e jargão: tirar contagens gigantes (43.669 montagens), traduzir soquete/BIOS/dual channel, linguagem simples. [P04-12 P06-11 P06-12 P10-09]
C48 Compartilhar: botão "Mandar no WhatsApp" e "Salvar imagem da montagem". [P04-10 P07-05 P07-04]
C49 "Copiar lista" inclui o que fica fora da conta (monitor, teclado...). [P06-10]
C50 Caixa "já comprei" por peça, salva no aparelho. [P04-08]
C51 Mostrar parcelas "10x sem juros" quando houver, com uma linha honesta sobre juros do cartão. [P04-09 P06-09]
C52 Bloco "Roda o quê?" com jogos e só testes publicados. [P10-03]
C53 "Já tenho placa de vídeo" com placas comuns sem preço e "Já tenho" em um toque no catálogo. [P10-05 P10-06]
C54 Aviso de RAM e dica de Linux para quem usa para trabalho/programação. [P10-10]

## Conteúdo, SEO e distribuição
C55 Guias "PC até R$ 1.000" e "até R$ 1.500" no Econômico, risco antes da lista. [P03-04 P07-06]
C56 Título/description da Home com o que se pesquisa; data "Atualizado em", autoria e Article/ItemList (sem Offer). [P03-05 P03-08]
C57 Priorizar páginas de compatibilidade e de faixa baixa em vez de fichas de peça. [P03-09]
C58 Guia honesto "Kit Xeon X99: quando vale e quando não". [P03-10 P07-11]
C59 llms.txt gerado no build com o domínio certo. [P03-12]
C60 Distribuição pelo dono: responder em comunidades com link certo, um vídeo/Short por semana gravado do site, usar o Montaê nos orçamentos do próprio serviço de montagem, calendário de volta às aulas/IR/Black Friday. [P03-13 P07-09 P03-14 P07-08 P07-10 P07-07]
C61 Checklist dos 7 dias depois que as peças chegam. [P06-13]
C62 Cinco testes remotos pelo celular com pessoas reais, antes e depois das mudanças. [P10-12]

## Engenharia
C63 Home e catálogo sem chamar a API (capturados no build, como os guias). [P09-04]
C64 Cache em memória das recomendações e lista de revisão só quando a pessoa abrir. [P09-05 P09-06]
C65 Medir o Render de verdade, conferir os minutos de build e escrever a regra de quando pagar os US$ 7. [P09-08 P09-10]
C66 Fixar as Actions por SHA, Dependabot só para Actions, corrigir o comentário de custo do CI e proteger as rotinas agendadas (60 dias). [P09-09 P09-11]
C67 Tirar do plano Discover e páginas de promoção. [P03-15]
