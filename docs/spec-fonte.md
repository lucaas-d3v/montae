# Montaê --- Especificação funcional de origem

**Versão:** 1.0\
**Finalidade:** documento-fonte das decisões funcionais tomadas pelo
proprietário durante o levantamento de requisitos.\
**Escopo:** catálogo, ofertas, coleta, preços, histórico, deduplicação,
notificações, operação autônoma e administração.

> Este documento consolida as decisões registradas na conversa. Ele
> preserva o sentido das escolhas, mas não pretende ser uma transcrição
> literal das 90 perguntas e respostas. Onde a decisão original deixou
> margem operacional, isso é indicado como ponto a detalhar na
> arquitetura, sem inventar uma nova regra de produto.

------------------------------------------------------------------------

## 1. Coleta, atualização e validade das ofertas

1.  O catálogo deve ser coletado/atualizado a cada **1 hora**.
2.  Quando uma coleta falhar, o último dado válido pode ser mantido por
    até **6 horas**. Depois disso, deve ser marcado como desatualizado e
    removido das recomendações.
3.  Quando não houver confirmação de estoque, a disponibilidade deve ser
    representada como **desconhecida**, e não presumida como disponível
    ou indisponível.
4.  Ofertas com estoque desconhecido só podem ser usadas em
    recomendações quando não houver alternativas com estoque confirmado.
5.  Entre lojas, a prioridade é o **menor preço válido**, respeitando as
    regras de validade e disponibilidade.
6.  Para o mesmo componente anunciado em várias lojas, utilizar a oferta
    válida mais barata como principal e manter outras ofertas válidas
    como alternativas.
7.  O frete não entra no cálculo do orçamento ou custo total da
    montagem. O site deve informar que o frete é calculado pela loja
    conforme endereço e condições da compra.
8.  Exibir o estado de atualização dos dados e a data/hora da última
    verificação.
9.  Se uma fonte/loja estiver indisponível, manter a loja cadastrada,
    suspender suas ofertas enquanto a fonte estiver indisponível e
    preservar o histórico. A loja poderá voltar após uma coleta
    bem-sucedida e validação das ofertas.
10. Se uma mudança de preço fizer a montagem ultrapassar o orçamento,
    atualizar o catálogo imediatamente e avisar o usuário conforme suas
    preferências de notificação.
11. O usuário configura individualmente quais eventos de mudança de
    preço deseja acompanhar.
12. Os canais previstos são central interna de notificações, Web Push
    opcional e e-mail opcional.
13. O usuário escolhe individualmente quais tipos de evento deseja
    receber.
14. O acompanhamento deve permitir tanto listas de desejos de
    componentes individuais quanto montagens salvas.
15. O usuário escolhe entre notificações imediatas e resumos periódicos,
    com opções diária e semanal.
16. Se uma oferta desaparecer ou a página apresentar erro, manter o
    último dado por até 6 horas e avisar o usuário conforme suas
    preferências. Depois, suspender a oferta das recomendações até nova
    coleta confirmar sua validade.
17. Preços considerados suspeitos devem causar suspensão da oferta e
    nova verificação. O usuário deve ser avisado sobre a suspeita
    conforme suas preferências.
18. Se a segunda verificação também indicar suspeita, manter a oferta
    suspensa e tentar novamente após 1 hora.
19. Quando uma oferta voltar a ser válida, reativá-la automaticamente e
    avisar o usuário conforme suas preferências.
20. O histórico exibido inicialmente deve ser resumido: menor preço,
    maior preço e evolução recente.
21. Manter o histórico indefinidamente enquanto o produto permanecer no
    catálogo.
22. Quando um produto for removido/descontinuado, preservar seu
    histórico e permitir consultar o produto como descontinuado.
23. A consulta ao histórico deve ser pública, sem exigir conta.
24. A visualização do histórico deve usar gráfico de preços e apresentar
    menor/maior preço. Não é necessária uma tabela de registros
    individuais nesta etapa.
25. O período inicial do gráfico é de **30 dias**.
26. Disponibilizar filtros de **7, 30, 90 dias e todo o histórico**.
27. Registrar um novo ponto de preço somente quando o preço mudar.
28. Se houver várias mudanças no mesmo dia, registrar o primeiro e o
    último preço do dia.
29. Quando uma oferta ficar indisponível, registrar a indisponibilidade
    no histórico e interromper a linha do gráfico.
30. Quando a oferta voltar, registrar o novo preço normalmente e retomar
    a linha do gráfico.
31. Se o preço de retorno for diferente, a notificação deve respeitar as
    preferências de eventos configuradas pelo usuário.
32. Não cadastrar lojas sem API ou feed oficial disponível. Não recorrer
    a scraping não autorizado para preencher essa lacuna.
33. Se uma API oficial não fornecer todos os campos necessários,
    integrar os dados disponíveis e representar os campos ausentes como
    desconhecidos.
34. Exibir a confiabilidade da fonte como alta, média ou baixa,
    identificar a origem (API/feed oficial) e indicar quais dados a
    fonte fornece e quais estão ausentes.
35. A classificação de confiabilidade deve ser híbrida: calculada pelo
    sistema, com possibilidade de revisão/ajuste administrativo.
36. Recalcular a classificação de confiabilidade a cada coleta horária.
37. Após **3 falhas consecutivas** de uma loja, suspender todas as
    ofertas daquela loja.
38. A reativação da loja suspensa deve ocorrer automaticamente quando a
    coleta voltar a funcionar.
39. Ao retornar, validar preço e disponibilidade de cada oferta
    individualmente antes de reativá-la.
40. Se somente algumas ofertas forem validadas, reativar as aprovadas e
    continuar tentando validar as pendentes a cada hora.
41. Se uma oferta individual falhar **3 vezes**, suspendê-la e
    encaminhá-la para revisão administrativa.
42. Durante a revisão de uma oferta, o administrador pode reativar,
    manter suspensa ou remover a oferta do catálogo. O administrador não
    deve corrigir manualmente preço ou estoque.
43. Registrar cada ação administrativa e sua data.
44. Manter registros administrativos por 90 dias; depois, arquivar por
    mais 90 dias e então excluir definitivamente.
45. O acesso aos registros administrativos é restrito a administradores.

## 2. Segurança administrativa

46. A autenticação administrativa deve usar login e senha, com 2FA
    obrigatório.
47. A recuperação do 2FA deve usar códigos de recuperação gerados
    durante a configuração.
48. Gerar **5 códigos** de recuperação, cada um de uso único.
49. Quando restar apenas 1 código, gerar um novo conjunto e invalidar os
    códigos antigos.
50. Se o administrador não renovar os códigos, o painel continua
    funcionando, mas deve exibir um alerta visível.
51. Bloquear o login administrativo após **5 tentativas malsucedidas**.
52. O primeiro bloqueio deve durar **15 minutos**.
53. Bloqueios posteriores devem aumentar progressivamente.
54. O segundo bloqueio deve durar 30 minutos e cada novo bloqueio deve
    dobrar o anterior.
55. O limite máximo de bloqueio é **24 horas**.
56. Um login bem-sucedido zera imediatamente a contagem de falhas.
57. Alertar sobre tentativas de login na primeira falha, em login
    bem-sucedido e depois a cada 3 falhas adicionais.
58. Os alertas de segurança devem usar e-mail e Push, se habilitado.
59. O administrador pode escolher canais alternativos de segurança.
60. Deve ser possível cadastrar um contato adicional de segurança.
61. O contato adicional deve ser validado por código enviado a e-mail ou
    telefone.
62. Cada administrador pode cadastrar até **2 contatos** de segurança.
63. O administrador escolhe quais eventos cada contato recebe; pode
    compartilhar todos os eventos, selecionar eventos específicos ou
    dividir os tipos de evento entre contatos.
64. O contato de segurança pode solicitar bloqueio e iniciar processo de
    recuperação, mas não pode acessar o painel nem assumir diretamente a
    conta.
65. A recuperação iniciada pelo contato deve usar código enviado ao
    próprio contato de segurança.
66. Depois da validação do código, o contato pode solicitar a
    redefinição, mas o administrador deve confirmar por outro meio.
67. A confirmação do administrador deve usar um dos códigos de
    recuperação do 2FA.
68. Depois de confirmar a recuperação, encerrar todas as sessões
    administrativas, inclusive a sessão que iniciou o processo. O
    administrador deverá autenticar-se novamente.
69. Reconfigurar o 2FA somente quando houver suspeita de comprometimento
    da conta.
70. A identificação de possível invasão deve ser automática e combinar
    tentativas excessivas, dispositivos/locais desconhecidos e
    alterações suspeitas.

> O proprietário pediu que o foco permaneça no necessário para o produto
> e que a segurança não se torne o centro do projeto. As regras acima
> registram as escolhas feitas, mas a implementação deve evitar
> complexidade adicional não solicitada.

## 3. Prioridade de desenvolvimento e infraestrutura

71. A prioridade de desenvolvimento é sequencial: **infraestrutura de
    dados primeiro, motor de montagem depois e experiência do usuário
    por último**.
72. Utilizar **PostgreSQL** como banco de dados.
73. Hospedar inicialmente o banco em serviço externo gratuito. A escolha
    concreta entre Neon e Supabase deve ser feita durante a
    implementação, comparando limites gratuitos, performance, conexões e
    integração com Render.
74. A coleta horária deve ser executada por um **worker independente**,
    separado do servidor HTTP.
75. O worker deve processar as lojas **uma por vez, em sequência**.
76. Se uma coleta ultrapassar aproximadamente 1 hora,
    interromper/encerrar aquela tentativa, colocar a loja no final da
    fila e seguir para a próxima.
77. Se restarem apenas uma ou duas lojas problemáticas, o worker pode
    insistir na tentativa por até aproximadamente **2 horas**. Ao
    atingir o limite, deve desistir daquela tentativa e avançar.
78. Após atingir o limite de tentativas demoradas, a nova tentativa deve
    ser definida dinamicamente pelo worker conforme a
    quantidade/histórico de falhas.
79. O worker deve registrar, por execução, sucesso ou falha, duração e
    quantidade de ofertas atualizadas.
80. Quando uma loja falhar, colocá-la no final da fila e continuar com a
    próxima. Se ela estiver sozinha na fila, aguardar aproximadamente
    **2 horas** antes de tentar novamente. Depois de **3 tentativas**
    sem sucesso, deixar para tentar novamente somente no próximo dia.
81. Após 3 falhas consecutivas da loja, suspender imediatamente suas
    ofertas, mas mantê-las visíveis no catálogo com aviso de suspensão.
82. Enquanto a loja estiver suspensa, manter o último preço registrado,
    identificado claramente como desatualizado.
83. Quando a loja voltar a funcionar, atualizar todos os preços e
    disponibilidades, inclusive os que permaneceram iguais.
84. Identificar automaticamente anúncios do mesmo componente entre lojas
    quando houver alta confiança de correspondência.
85. Quando não houver confiança suficiente para identificar dois
    anúncios como o mesmo componente, mantê-los separados até que surjam
    informações suficientes.
86. Detectar duplicatas dentro da mesma loja, selecionar o anúncio mais
    confiável e preservar os demais como alternativas.
87. A pontuação para escolher o anúncio mais confiável deve combinar
    completude das informações técnicas, confiabilidade da fonte, preço
    e disponibilidade.
88. Se duas duplicatas tiverem pontuações muito próximas, desempatar
    favorecendo o anúncio mais barato, desde que o preço seja válido.
89. Publicar cada alteração válida assim que for coletada e validada,
    sem aguardar o término da coleta das demais lojas.

## 4. Diretriz geral de autonomia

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

## 5. Pontos técnicos que precisam ser resolvidos na arquitetura

Os pontos abaixo não são novas decisões de produto; são consequências
técnicas que a arquitetura e o plano de implementação precisam tratar
explicitamente:

1.  **Capacidade da coleta horária:** a fila sequencial, o tempo de até
    2 horas para lojas problemáticas e o número de lojas podem tornar
    impossível concluir uma rodada a cada hora. O plano deve quantificar
    a capacidade e definir como priorizar o trabalho sem alterar
    silenciosamente a frequência desejada.
2.  **Persistência da fila:** tentativas, estado das lojas, horários,
    falhas consecutivas e próxima tentativa devem sobreviver a
    reinicializações do worker.
3.  **Publicação incremental:** publicar cada alteração imediatamente
    sem expor estados parcialmente gravados ou inconsistentes. Usar
    transações e uma estratégia de atualização por oferta/produto.
4.  **Conflito entre retenção de 6 horas e suspensão após 3 falhas:**
    aplicar as regras conforme o tipo de falha e o estado da loja,
    deixando explícita a precedência entre suspensão imediata da loja e
    validade temporal dos dados.
5.  **Dados desconhecidos:** preço, estoque, frete, especificações e
    campos ausentes não podem ser convertidos em valores fictícios ou
    presumidos.
6.  **Deduplicação:** correspondência automática somente com alta
    confiança; casos incertos permanecem separados. A pontuação e o
    limiar precisam ser definidos e testados.
7.  **Histórico:** preservar eventos de preço e indisponibilidade,
    inclusive para produtos descontinuados, sem confundir preço antigo
    com oferta atual.
8.  **Hospedagem:** não presumir execução contínua gratuita. Avaliar
    limites reais do banco, worker, agendador, Render e serviços
    externos.
9.  **Integrações:** nenhuma loja deve ser considerada integrada até que
    uma API/feed oficial e seus termos de uso tenham sido verificados.
10. **Observabilidade:** alertar sobre worker parado, fila atrasada,
    fontes suspensas e falhas que excedam a capacidade de recuperação
    automática.

## 6. Critério de conclusão do produto

O Montaê deverá ser considerado operacionalmente autônomo quando:

-   O catálogo for atualizado sem intervenção humana rotineira.
-   Uma loja indisponível não bloquear as demais.
-   Falhas transitórias forem recuperadas automaticamente.
-   Ofertas inválidas, esgotadas ou desatualizadas não contaminarem
    recomendações.
-   Preços e histórico forem preservados corretamente.
-   Duplicatas forem tratadas com cautela.
-   Alterações válidas forem publicadas incrementalmente.
-   O worker recuperar seu estado após reinicialização.
-   Usuários puderem acompanhar produtos e montagens e configurar
    notificações.
-   Problemas críticos forem detectados e comunicados ao responsável.
-   O proprietário não precisar atuar como operador diário do sistema.
