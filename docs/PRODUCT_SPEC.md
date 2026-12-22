# Montaê — Especificação de produto

**Versão:** 1.1 · **Data:** 02/11/2026 · **Situação:** aprovada pelo proprietário em 02/11/2026 como fonte oficial (C-13). As decisões respondidas estão na seção 5.1.
**Fonte:** `docs/spec-fonte.md`. O texto das decisões abaixo foi copiado dela sem reescrita; o script de geração conferiu cada item.
**Documento relacionado:** `docs/ARCHITECTURE.md` (como é hoje e o que foi proposto).
**Quanto disto existe:** quase nada da coleta automática, do histórico, das contas e da administração foi construído. O site lê um arquivo de catálogo atualizado à mão.

## Como ler

| Prefixo | Significado |
| --- | --- |
| **RF-nn** | Decisão do proprietário. **Obrigatória.** Só o proprietário muda |
| **DA** | Diretriz de autonomia. Obrigatória |
| **PT-nn** | Ponto técnico que a arquitetura precisa tratar. Não é nova regra de produto |
| **CA-nn** | Critério de conclusão do produto |
| **C-nn** | Contradição ou lacuna. **A decisão é do proprietário;** a recomendação é só uma sugestão |
| **P-nn** | Precedência ou escolha que a própria fonte delega à arquitetura. Vale como padrão, salvo objeção |
| **M-n** | Fase do plano de novembro de 2026: M1 base e continuidade, M2 banco, M3 publicação incremental, M4 worker, M5 estados de oferta e loja, M6 histórico, M7 deduplicação, M8 primeira integração oficial, M9 observabilidade, M10 administração, M11 motor, M12 contas e notificações, M13 experiência, M14 comercial, M15 prova de autonomia |
| **A-nn** | Defeito achado na auditoria de 01/11/2026, que está no histórico do Git |

**Numeração:** a fonte tem **89 decisões numeradas**, mais a diretriz de autonomia. O pedido fala em 90 decisões. A própria fonte avisa que não é uma transcrição literal das perguntas e respostas (ver C-13).

## 1. Decisões obrigatórias

### 1. Coleta, atualização e validade das ofertas

| Id | Decisão do proprietário (texto de origem) | Ver |
| --- | --- | --- |
| RF-01 | O catálogo deve ser coletado/atualizado a cada **1 hora**. | C-01 |
| RF-02 | Quando uma coleta falhar, o último dado válido pode ser mantido por até **6 horas**. Depois disso, deve ser marcado como desatualizado e removido das recomendações. | C-03, P-01 |
| RF-03 | Quando não houver confirmação de estoque, a disponibilidade deve ser representada como **desconhecida**, e não presumida como disponível ou indisponível. |  |
| RF-04 | Ofertas com estoque desconhecido só podem ser usadas em recomendações quando não houver alternativas com estoque confirmado. | C-04 |
| RF-05 | Entre lojas, a prioridade é o **menor preço válido**, respeitando as regras de validade e disponibilidade. | P-05 |
| RF-06 | Para o mesmo componente anunciado em várias lojas, utilizar a oferta válida mais barata como principal e manter outras ofertas válidas como alternativas. | P-05 |
| RF-07 | O frete não entra no cálculo do orçamento ou custo total da montagem. O site deve informar que o frete é calculado pela loja conforme endereço e condições da compra. |  |
| RF-08 | Exibir o estado de atualização dos dados e a data/hora da última verificação. |  |
| RF-09 | Se uma fonte/loja estiver indisponível, manter a loja cadastrada, suspender suas ofertas enquanto a fonte estiver indisponível e preservar o histórico. A loja poderá voltar após uma coleta bem-sucedida e validação das ofertas. |  |
| RF-10 | Se uma mudança de preço fizer a montagem ultrapassar o orçamento, atualizar o catálogo imediatamente e avisar o usuário conforme suas preferências de notificação. |  |
| RF-11 | O usuário configura individualmente quais eventos de mudança de preço deseja acompanhar. | C-08 |
| RF-12 | Os canais previstos são central interna de notificações, Web Push opcional e e-mail opcional. | C-08 |
| RF-13 | O usuário escolhe individualmente quais tipos de evento deseja receber. | C-08 |
| RF-14 | O acompanhamento deve permitir tanto listas de desejos de componentes individuais quanto montagens salvas. | C-08 |
| RF-15 | O usuário escolhe entre notificações imediatas e resumos periódicos, com opções diária e semanal. | C-08 |
| RF-16 | Se uma oferta desaparecer ou a página apresentar erro, manter o último dado por até 6 horas e avisar o usuário conforme suas preferências. Depois, suspender a oferta das recomendações até nova coleta confirmar sua validade. | C-06 |
| RF-17 | Preços considerados suspeitos devem causar suspensão da oferta e nova verificação. O usuário deve ser avisado sobre a suspeita conforme suas preferências. | C-05 |
| RF-18 | Se a segunda verificação também indicar suspeita, manter a oferta suspensa e tentar novamente após 1 hora. | C-05, C-15 |
| RF-19 | Quando uma oferta voltar a ser válida, reativá-la automaticamente e avisar o usuário conforme suas preferências. | C-05 |
| RF-20 | O histórico exibido inicialmente deve ser resumido: menor preço, maior preço e evolução recente. | P-03 |
| RF-21 | Manter o histórico indefinidamente enquanto o produto permanecer no catálogo. | C-10 |
| RF-22 | Quando um produto for removido/descontinuado, preservar seu histórico e permitir consultar o produto como descontinuado. | C-06 |
| RF-23 | A consulta ao histórico deve ser pública, sem exigir conta. | C-08 |
| RF-24 | A visualização do histórico deve usar gráfico de preços e apresentar menor/maior preço. Não é necessária uma tabela de registros individuais nesta etapa. | P-03 |
| RF-25 | O período inicial do gráfico é de **30 dias**. |  |
| RF-26 | Disponibilizar filtros de **7, 30, 90 dias e todo o histórico**. | P-03 |
| RF-27 | Registrar um novo ponto de preço somente quando o preço mudar. |  |
| RF-28 | Se houver várias mudanças no mesmo dia, registrar o primeiro e o último preço do dia. |  |
| RF-29 | Quando uma oferta ficar indisponível, registrar a indisponibilidade no histórico e interromper a linha do gráfico. | P-03 |
| RF-30 | Quando a oferta voltar, registrar o novo preço normalmente e retomar a linha do gráfico. |  |
| RF-31 | Se o preço de retorno for diferente, a notificação deve respeitar as preferências de eventos configuradas pelo usuário. |  |
| RF-32 | Não cadastrar lojas sem API ou feed oficial disponível. Não recorrer a scraping não autorizado para preencher essa lacuna. | C-02 |
| RF-33 | Se uma API oficial não fornecer todos os campos necessários, integrar os dados disponíveis e representar os campos ausentes como desconhecidos. | C-07 |
| RF-34 | Exibir a confiabilidade da fonte como alta, média ou baixa, identificar a origem (API/feed oficial) e indicar quais dados a fonte fornece e quais estão ausentes. |  |
| RF-35 | A classificação de confiabilidade deve ser híbrida: calculada pelo sistema, com possibilidade de revisão/ajuste administrativo. | P-06 |
| RF-36 | Recalcular a classificação de confiabilidade a cada coleta horária. | P-06 |
| RF-37 | Após **3 falhas consecutivas** de uma loja, suspender todas as ofertas daquela loja. | C-14, P-01 |
| RF-38 | A reativação da loja suspensa deve ocorrer automaticamente quando a coleta voltar a funcionar. | C-15 |
| RF-39 | Ao retornar, validar preço e disponibilidade de cada oferta individualmente antes de reativá-la. |  |
| RF-40 | Se somente algumas ofertas forem validadas, reativar as aprovadas e continuar tentando validar as pendentes a cada hora. | C-15 |
| RF-41 | Se uma oferta individual falhar **3 vezes**, suspendê-la e encaminhá-la para revisão administrativa. | C-05, C-06 |
| RF-42 | Durante a revisão de uma oferta, o administrador pode reativar, manter suspensa ou remover a oferta do catálogo. O administrador não deve corrigir manualmente preço ou estoque. | C-02, C-05 |
| RF-43 | Registrar cada ação administrativa e sua data. |  |
| RF-44 | Manter registros administrativos por 90 dias; depois, arquivar por mais 90 dias e então excluir definitivamente. |  |
| RF-45 | O acesso aos registros administrativos é restrito a administradores. |  |

### 2. Segurança administrativa

| Id | Decisão do proprietário (texto de origem) | Ver |
| --- | --- | --- |
| RF-46 | A autenticação administrativa deve usar login e senha, com 2FA obrigatório. |  |
| RF-47 | A recuperação do 2FA deve usar códigos de recuperação gerados durante a configuração. |  |
| RF-48 | Gerar **5 códigos** de recuperação, cada um de uso único. |  |
| RF-49 | Quando restar apenas 1 código, gerar um novo conjunto e invalidar os códigos antigos. | C-09 |
| RF-50 | Se o administrador não renovar os códigos, o painel continua funcionando, mas deve exibir um alerta visível. | C-09 |
| RF-51 | Bloquear o login administrativo após **5 tentativas malsucedidas**. |  |
| RF-52 | O primeiro bloqueio deve durar **15 minutos**. |  |
| RF-53 | Bloqueios posteriores devem aumentar progressivamente. | C-09 |
| RF-54 | O segundo bloqueio deve durar 30 minutos e cada novo bloqueio deve dobrar o anterior. | C-09 |
| RF-55 | O limite máximo de bloqueio é **24 horas**. |  |
| RF-56 | Um login bem-sucedido zera imediatamente a contagem de falhas. | C-09 |
| RF-57 | Alertar sobre tentativas de login na primeira falha, em login bem-sucedido e depois a cada 3 falhas adicionais. |  |
| RF-58 | Os alertas de segurança devem usar e-mail e Push, se habilitado. |  |
| RF-59 | O administrador pode escolher canais alternativos de segurança. |  |
| RF-60 | Deve ser possível cadastrar um contato adicional de segurança. |  |
| RF-61 | O contato adicional deve ser validado por código enviado a e-mail ou telefone. | C-09 |
| RF-62 | Cada administrador pode cadastrar até **2 contatos** de segurança. |  |
| RF-63 | O administrador escolhe quais eventos cada contato recebe; pode compartilhar todos os eventos, selecionar eventos específicos ou dividir os tipos de evento entre contatos. |  |
| RF-64 | O contato de segurança pode solicitar bloqueio e iniciar processo de recuperação, mas não pode acessar o painel nem assumir diretamente a conta. |  |
| RF-65 | A recuperação iniciada pelo contato deve usar código enviado ao próprio contato de segurança. |  |
| RF-66 | Depois da validação do código, o contato pode solicitar a redefinição, mas o administrador deve confirmar por outro meio. |  |
| RF-67 | A confirmação do administrador deve usar um dos códigos de recuperação do 2FA. |  |
| RF-68 | Depois de confirmar a recuperação, encerrar todas as sessões administrativas, inclusive a sessão que iniciou o processo. O administrador deverá autenticar-se novamente. |  |
| RF-69 | Reconfigurar o 2FA somente quando houver suspeita de comprometimento da conta. | C-09 |
| RF-70 | A identificação de possível invasão deve ser automática e combinar tentativas excessivas, dispositivos/locais desconhecidos e alterações suspeitas. | C-09 |

> **Observação do proprietário:** O proprietário pediu que o foco permaneça no necessário para o produto e que a segurança não se torne o centro do projeto. As regras acima registram as escolhas feitas, mas a implementação deve evitar complexidade adicional não solicitada.

### 3. Prioridade de desenvolvimento e infraestrutura

| Id | Decisão do proprietário (texto de origem) | Ver |
| --- | --- | --- |
| RF-71 | A prioridade de desenvolvimento é sequencial: **infraestrutura de dados primeiro, motor de montagem depois e experiência do usuário por último**. | C-12 |
| RF-72 | Utilizar **PostgreSQL** como banco de dados. |  |
| RF-73 | Hospedar inicialmente o banco em serviço externo gratuito. A escolha concreta entre Neon e Supabase deve ser feita durante a implementação, comparando limites gratuitos, performance, conexões e integração com Render. | C-10 |
| RF-74 | A coleta horária deve ser executada por um **worker independente**, separado do servidor HTTP. |  |
| RF-75 | O worker deve processar as lojas **uma por vez, em sequência**. | C-01 |
| RF-76 | Se uma coleta ultrapassar aproximadamente 1 hora, interromper/encerrar aquela tentativa, colocar a loja no final da fila e seguir para a próxima. | C-01 |
| RF-77 | Se restarem apenas uma ou duas lojas problemáticas, o worker pode insistir na tentativa por até aproximadamente **2 horas**. Ao atingir o limite, deve desistir daquela tentativa e avançar. | C-01 |
| RF-78 | Após atingir o limite de tentativas demoradas, a nova tentativa deve ser definida dinamicamente pelo worker conforme a quantidade/histórico de falhas. | C-15 |
| RF-79 | O worker deve registrar, por execução, sucesso ou falha, duração e quantidade de ofertas atualizadas. |  |
| RF-80 | Quando uma loja falhar, colocá-la no final da fila e continuar com a próxima. Se ela estiver sozinha na fila, aguardar aproximadamente **2 horas** antes de tentar novamente. Depois de **3 tentativas** sem sucesso, deixar para tentar novamente somente no próximo dia. | C-14, C-15 |
| RF-81 | Após 3 falhas consecutivas da loja, suspender imediatamente suas ofertas, mas mantê-las visíveis no catálogo com aviso de suspensão. | C-14, P-01 |
| RF-82 | Enquanto a loja estiver suspensa, manter o último preço registrado, identificado claramente como desatualizado. |  |
| RF-83 | Quando a loja voltar a funcionar, atualizar todos os preços e disponibilidades, inclusive os que permaneceram iguais. |  |
| RF-84 | Identificar automaticamente anúncios do mesmo componente entre lojas quando houver alta confiança de correspondência. | C-07, P-05 |
| RF-85 | Quando não houver confiança suficiente para identificar dois anúncios como o mesmo componente, mantê-los separados até que surjam informações suficientes. |  |
| RF-86 | Detectar duplicatas dentro da mesma loja, selecionar o anúncio mais confiável e preservar os demais como alternativas. |  |
| RF-87 | A pontuação para escolher o anúncio mais confiável deve combinar completude das informações técnicas, confiabilidade da fonte, preço e disponibilidade. | P-05 |
| RF-88 | Se duas duplicatas tiverem pontuações muito próximas, desempatar favorecendo o anúncio mais barato, desde que o preço seja válido. | P-05 |
| RF-89 | Publicar cada alteração válida assim que for coletada e validada, sem aguardar o término da coleta das demais lojas. | P-02 |


## 2. Diretriz de autonomia (DA)

Além das decisões específicas acima, o proprietário estabeleceu a
seguinte diretriz de produto:

O Montaê deve funcionar sozinho depois de publicado. O proprietário
pretende investir em marketing pago para atrair usuários e espera que o
produto gere renda sem exigir manutenção recorrente ou decisões
administrativas cotidianas.

O sistema deve tomar decisões operacionais automaticamente sempre que
houver regras e evidências suficientes. A intervenção humana deve ficar
reservada a situações extremamente críticas, decisões excepcionais ou
casos em que a automação não possa agir com segurança.

A autonomia não autoriza inventar preços, estoque, especificações,
correspondências de produtos ou disponibilidade de integrações. Quando
não houver evidência suficiente, o sistema deve preservar o estado
desconhecido, manter os itens separados ou suspender a oferta, conforme
as regras acima.

## 3. Pontos técnicos a tratar na arquitetura

| Id | Ponto |
| --- | --- |
| PT-01 | **Capacidade da coleta horária:** a fila sequencial, o tempo de até 2 horas para lojas problemáticas e o número de lojas podem tornar impossível concluir uma rodada a cada hora. O plano deve quantificar a capacidade e definir como priorizar o trabalho sem alterar silenciosamente a frequência desejada. |
| PT-02 | **Persistência da fila:** tentativas, estado das lojas, horários, falhas consecutivas e próxima tentativa devem sobreviver a reinicializações do worker. |
| PT-03 | **Publicação incremental:** publicar cada alteração imediatamente sem expor estados parcialmente gravados ou inconsistentes. Usar transações e uma estratégia de atualização por oferta/produto. |
| PT-04 | **Conflito entre retenção de 6 horas e suspensão após 3 falhas:** aplicar as regras conforme o tipo de falha e o estado da loja, deixando explícita a precedência entre suspensão imediata da loja e validade temporal dos dados. |
| PT-05 | **Dados desconhecidos:** preço, estoque, frete, especificações e campos ausentes não podem ser convertidos em valores fictícios ou presumidos. |
| PT-06 | **Deduplicação:** correspondência automática somente com alta confiança; casos incertos permanecem separados. A pontuação e o limiar precisam ser definidos e testados. |
| PT-07 | **Histórico:** preservar eventos de preço e indisponibilidade, inclusive para produtos descontinuados, sem confundir preço antigo com oferta atual. |
| PT-08 | **Hospedagem:** não presumir execução contínua gratuita. Avaliar limites reais do banco, worker, agendador, Render e serviços externos. |
| PT-09 | **Integrações:** nenhuma loja deve ser considerada integrada até que uma API/feed oficial e seus termos de uso tenham sido verificados. |
| PT-10 | **Observabilidade:** alertar sobre worker parado, fila atrasada, fontes suspensas e falhas que excedam a capacidade de recuperação automática. |


## 4. Critérios de conclusão do produto

| Id | O Montaê é operacionalmente autônomo quando |
| --- | --- |
| CA-01 | O catálogo for atualizado sem intervenção humana rotineira. |
| CA-02 | Uma loja indisponível não bloquear as demais. |
| CA-03 | Falhas transitórias forem recuperadas automaticamente. |
| CA-04 | Ofertas inválidas, esgotadas ou desatualizadas não contaminarem recomendações. |
| CA-05 | Preços e histórico forem preservados corretamente. |
| CA-06 | Duplicatas forem tratadas com cautela. |
| CA-07 | Alterações válidas forem publicadas incrementalmente. |
| CA-08 | O worker recuperar seu estado após reinicialização. |
| CA-09 | Usuários puderem acompanhar produtos e montagens e configurar notificações. |
| CA-10 | Problemas críticos forem detectados e comunicados ao responsável. |
| CA-11 | O proprietário não precisar atuar como operador diário do sistema. |


## 5. Contradições e decisões pendentes do proprietário

**C-02, C-10, C-12 e C-13 foram respondidas em 02/11/2026** (seção 5.1). As demais seguem pendentes. Onde a arquitetura precisa de um ponto de partida para elas, usa a recomendação **marcada como provisória**.

| Id | Decisões | Problema | Recomendação | Trava |
| --- | --- | --- | --- | --- |
| **C-01** | RF-01, 75, 76, 77 | **Coleta horária é impossível sempre que uma loja travar.** Com uma loja por vez, uma tentativa de 1 h atrasa todas as seguintes. Quantificado em `ARCHITECTURE.md`, seção 6 | Tratar "1 hora" como frequência-alvo, com atraso medido e alertado. Lojas saudáveis primeiro. RF-77 (2 h) só quando nenhuma loja saudável estiver vencida | M4 |
| **C-02** | RF-32, 42 | **Nenhuma oferta atual cumpre RF-32.** As 37 ofertas foram observadas em páginas da KaBuM! e da Amazon, sem API ou feed. Cumprir à risca deixa o site **sem nenhum preço válido** até a primeira integração aprovada. RF-42 também impede o administrador de corrigir preço, o que veta a importação manual que propus na auditoria (F5) | Exceção temporária e explícita: manter a coleta manual atual, marcada na tela, até a primeira integração. A alternativa é tirar as recomendações do ar | M1 · **respondida em 02/11/2026 (seção 5.1)** |
| **C-03** | RF-01, 02, 08 | **Fonte com atualização lenta.** Segundo fonte secundária, feeds mudam cerca de 1 vez ao dia. Ler com sucesso a cada hora conta como "verificado", mesmo com o dado de 23 h atrás? | Sim, se a própria fonte estiver saudável, mostrando as duas datas: verificação e atualização da fonte. Definir uma idade máxima do dado da fonte | M5, M8 |
| **C-04** | RF-03, 04, 33 | **"Alternativa" não está definida.** Vale outra oferta do mesmo componente, outro componente da categoria ou outra montagem? O motor hoje nunca recomenda estoque desconhecido (`build.rs:90`), e o roadmap exige "disponível". Se os feeds não trouxerem estoque, RF-04 decide se haverá recomendação | Por categoria dentro da mesma busca: só usar desconhecido se nenhuma peça compatível da categoria tiver estoque confirmado, sempre com aviso | M11 |
| **C-05** | RF-17, 18, 19, 41, 42 | **Preço suspeito não tem definição nem saída.** Uma queda real e duradoura fica suspensa para sempre, tentando a cada hora. A revisão pode reativar, mas o administrador não pode corrigir o preço | Limiar calculado pelo sistema. Se a mesma fonte confirmar o mesmo preço por N verificações em horas diferentes, ele vira o novo normal. Sem revisão humana no caso comum | M5 |
| **C-06** | RF-16, 22, 41, DA | **Oferta sumir manda tudo para revisão humana.** Com verificação horária, RF-41 dispara em cerca de 3 h, antes das 6 h de RF-16. Como produtos saem de catálogo o tempo todo, a fila de revisão viraria trabalho diário. RF-22 não define quando um produto é descontinuado | Ausência segue RF-16, sem revisão e sem contar para RF-41. RF-41 fica para dado inválido. Descontinuar automaticamente após um prazo a definir | M5 |
| **C-07** | RF-33, 84, DA | **Quem preenche as especificações de produtos novos?** Feeds tendem a trazer preço e título, não socket ou TDP. Sem especificação, compatibilidade é desconhecida, e o produto nunca é recomendado. Nenhuma fonte oficial de especificações foi verificada | Produto entra navegável e fora das recomendações. Definir um processo em lotes, com uma fonte verificada e proveniência por campo. **Esta é a maior limitação de autonomia** | M7, M11 |
| **C-08** | RF-11 a 15, 23 × `ROADMAP.md:360-363` | **O roadmap exclui contas, histórico visual e alertas por e-mail.** A especificação exige acompanhamento individual, mas não define como o usuário se identifica. Haverá dado pessoal e, portanto, LGPD | A especificação prevalece. Login por link enviado ao e-mail, com o mínimo de dados. Atualizar o roadmap | M12 |
| **C-09** | RF-49/50, 53, 54, 56, 61, 69, 70 | Seis lacunas de segurança: (a) RF-49 "gera" novos códigos, mas RF-50 prevê não renovar: gerar sem o administrador ver pode trancá-lo fora; (b) **perder o aparelho do 2FA** não é "suspeita", e RF-69 impede reconfigurar; (c) RF-56 zera as falhas, mas não diz se zera o nível do bloqueio; (d) quem conhece o usuário pode manter o administrador bloqueado por até 24 h; (e) SMS em RF-61 tem custo; (f) RF-70 não diz o que fazer ao detectar invasão | (a) Só gerar com o administrador logado; (b) permitir reconfigurar ao usar código de recuperação; (c) sim, zera; (d) aceitar, por ser projeto de um administrador, mas alertar; (e) começar por e-mail; (f) encerrar sessões e alertar | M10 |
| **C-10** | RF-21, 73, DA | **Tráfego pago em infraestrutura gratuita.** Render Free demora cerca de 1 min para acordar, e o clique pago pode desistir antes disso. No Neon, tráfego contínuo mais worker chega a 182 CU-h contra a cota de 100, e esgotar a cota suspende o banco. **Qualquer queda acima de 6 h zera as recomendações** (RF-02). O worker não tem opção grátis confiável em repositório privado | Definir um teto mensal. Worker pago de baixo custo já. Web e banco pagos **antes** do primeiro anúncio | M2, M4 · **respondida em 02/11/2026 (seção 5.1)** |
| **C-11** | DA × termos de afiliado | **Marketing pago pode violar os programas.** O perfil da KaBuM! na Awin proíbe "search direto e indireto", e o significado exato não foi confirmado. Comissão de 1,15% a 2,30%, só na mesma sessão. A receita pode não pagar o anúncio | Perguntar ao programa **por escrito** antes de investir, e medir com orçamento pequeno | M14 |
| **C-12** | RF-71 | **A ordem atrasa correções urgentes.** O motor vem depois da infraestrutura, mas hoje uma oferta esgotada pode zerar o site (`generator.rs:305`). O painel de revisão e o login são interface, mas RF-41 precisa deles cedo | Manter a ordem, com 2 exceções: correção mínima de GPU e de teto em M1; painel administrativo mínimo como parte da infraestrutura | M1 · **respondida em 02/11/2026 (seção 5.1)** |
| **C-13** | Fonte × pedido | **89 decisões numeradas, não 90.** Além disso, a especificação contradiz `ROADMAP.md` em validade (7 dias) e escopo | Confirmar que nada se perdeu. A especificação prevalece onde colidir; o restante do roadmap (motor dinâmico, neutralidade, afiliados) continua valendo | M0 · **respondida em 02/11/2026 (seção 5.1)** |
| **C-14** | RF-37, 80, 81 | **Três falhas rápidas suspendem uma loja inteira.** Com a fila curta, um erro de minutos pode gerar 3 falhas em poucos minutos | Só contar uma falha por rodada e com intervalo mínimo de 15 min | M4 |
| **C-15** | RF-18, 38, 40, 78, 80 | **Cinco cadências de nova tentativa.** Pela RF-80, uma loja que voltou pode esperar até o dia seguinte para ser notada, atrasando a RF-38 | RF-80 para erro de loja; RF-78 só para tentativa longa, dentro do teto de 24 h; RF-18 e RF-40 para oferta individual | M4 |

### 5.1 Decisões do proprietário (02/11/2026)

O texto de cada decisão foi copiado da mensagem do proprietário sem reescrita. "Como se aplica" registra a leitura usada na implementação. Quando a leitura não está escrita na decisão, ela vem marcada como **interpretação** e pode ser corrigida pelo proprietário.

**C-02 — Preços existentes**

> Manter temporariamente os preços existentes, identificados como dados de coleta manual.
>
> Exibir origem e data da última verificação. Dados expirados não podem participar das recomendações.
>
> Essa é uma exceção de transição. Não autoriza a manutenção indefinida de coleta manual.

Como se aplica:

- Cada oferta do catálogo registra a origem (`origin: "manual"`). A API e a tela mostram a origem e a data da última verificação.
- **Interpretação:** "expirado", para dado de coleta manual, é ter mais de **7 dias** desde a verificação. É a validade decidida na revisão da Fase Zero e prevista no `ROADMAP.md` (seção 10). As 6 horas de RF-02 valem para a coleta automática, que ainda não existe; elas entram com M3 e M5.
- A exceção termina com a primeira integração oficial (M8). Ela não cria rotina permanente.

**C-10 — Orçamento**

> O teto mensal de infraestrutura antes de o produto gerar receita é de **R$ 50**.
>
> Esse limite engloba hospedagem, banco, worker, monitoramento e demais serviços operacionais.
>
> Regras:
> - Priorizar serviços gratuitos.
> - Avaliar limites reais, não apenas preços anunciados.
> - Não contratar upgrades que ultrapassem o teto.
> - Não cadastrar serviços pagos ou gerar compromissos financeiros sem autorização.
> - Se a coleta horária não puder ser garantida dentro do orçamento, apresentar alternativas e seus impactos antes de alterar o requisito.

Como se aplica: toda escolha de serviço registra o custo previsto e a margem até o teto. RF-01 (coleta a cada hora) não muda sem nova decisão.

**C-12 — Correções críticas**

> Autorizadas duas exceções à ordem de desenvolvimento:
>
> 1. Correções mínimas e necessárias no motor para impedir recomendações de componentes esgotados ou montagens incorretas.
> 2. Painel administrativo mínimo para situações excepcionais, incluindo revisão de ofertas suspensas.
>
> Não desenvolver um painel operacional que exija acompanhamento cotidiano.

Como se aplica:

- **Exceção 1, em M1:** a correção mínima de GPU e de teto prevista no plano (A-01 e A-02), sem mudar o contrato. As demais correções do motor continuam em M11.
- **Exceção 2:** o painel mínimo continua em M10. A exceção permite adiantá-lo em relação à experiência do usuário (RF-71), mas ele não entra em M1 nem em M2.

**C-13 — Especificação**

> A cobertura funcional da especificação foi considerada suficiente para seguir.
>
> Utilizar `docs/PRODUCT_SPEC.md` como fonte oficial e preservar a rastreabilidade dos requisitos.

Como se aplica: onde o `ROADMAP.md` colidir com esta especificação, vale a especificação.

**Ainda pendentes:** C-01, C-03 a C-09, C-11, C-14 e C-15. A coluna "Trava", na tabela acima, mostra qual fase cada uma segura.

## 6. Precedências delegadas à arquitetura

Valem como padrão, salvo objeção. Detalhes em `ARCHITECTURE.md`.

| Id | Tema | Regra proposta |
| --- | --- | --- |
| **P-01** | 6 h × 3 falhas (PT-04) | **A suspensão vence a validade.** As 6 h valem só até a loja ser suspensa, e são contadas desde a última verificação bem-sucedida. Na prática, 3 falhas chegam em até 4 h, antes de 6 h |
| **P-02** | Publicação (RF-89, PT-03) | Publicar = commit por oferta/produto no banco. A API vê a mudança em até 60 s, se houver tráfego. Depois de dormir, carrega o estado atual |
| **P-03** | Gráfico (RF-20 a 30) | Armazenar por oferta. Mostrar o menor preço válido do componente, com detalhe por loja. Preço suspeito não entra na linha |
| **P-04** | Primeiro e último do dia (RF-27, 28) | Dia civil de `America/Sao_Paulo`. Primeira mudança fixa o ponto; as seguintes substituem o "último". Indisponibilidade é evento, nunca preço |
| **P-05** | Duplicatas (RF-05, 06, 84 a 88) | Primeiro escolhe-se o anúncio dentro da loja (RF-87, RF-88). Depois, a oferta mais barata entre as lojas (RF-05, RF-06). Correspondência automática só com identificador exato (GTIN ou MPN), sem similaridade de título sozinha |
| **P-06** | Confiabilidade (RF-34 a 36) | Fórmula pública e testada. Ajuste do administrador persiste até ser revogado e fica registrado; o valor calculado continua sendo guardado |

## 7. Obrigatório × escolha técnica

| Obrigatório (só o proprietário muda) | Escolha técnica (decidida na implementação) |
| --- | --- |
| Frequência alvo de 1 h; retenção de 6 h | Biblioteca de acesso ao banco, esquema exato, migrações |
| Worker separado; uma loja por vez | Binário único ou contínuo; onde roda, dentro do orçamento |
| Limites de 1 h e 2 h; regras de 3 falhas | Timeouts de rede abaixo desses limites; forma do lease |
| PostgreSQL em serviço externo gratuito no início | **Neon ou Supabase: RF-73 delega à implementação** |
| Só API ou feed oficial; sem scraping não autorizado | Formato interno de adapter |
| Publicação por alteração válida, sem esperar outras lojas | Forma de propagar à API; intervalo de verificação |
| Registro apenas em mudança; primeiro e último do dia | Índices, particionamento, compressão |
| Gráfico com filtros de 7, 30, 90 dias e tudo; início em 30 | Biblioteca de gráfico, respeitando "sem dependências desnecessárias" |
| Confiabilidade alta/média/baixa, híbrida, recalculada por hora | Fórmula e pesos, públicos e testados |
| Correspondência só com alta confiança; pontuação de RF-87 | Valor do limiar, definido por teste |
| Autenticação e bloqueios de RF-46 a 70, nos números definidos | Algoritmo de senha; formato do TOTP; armazenamento de sessão |
| Canais: central, Web Push e e-mail opcionais | Provedor de e-mail, depois de verificar limites |

## 8. Fora desta especificação

`docs/ROADMAP.md` continua sendo a referência para motor dinâmico, ranking por objetivo, diversidade, afiliados, neutralidade e páginas institucionais. Em caso de conflito, ver C-13.
