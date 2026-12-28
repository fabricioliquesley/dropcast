# PRD — Conversor de cursos DOCX para PDF

| Campo | Definição |
|---|---|
| Versão | 1.1 |
| Status | MVP (1.0) entregue; 1.1 incorpora Pandoc e Typst ao instalador |
| Plataforma | Windows |
| Produto | Aplicativo desktop de bandeja, em Rust, baseado no projeto existente |
| Entrada | Um arquivo `.docx` por conversão |
| Saída principal | Um PDF consolidado com o material do curso |
| Dependências | Pandoc e Typst incluídos no instalador; nada a instalar à parte |

## 1. Problema e objetivo

Quem prepara o material de um curso precisa transformar um documento Word em um PDF com apresentação consistente, mantendo a divisão em lições e a ordem original. O app deve automatizar esse fluxo sem exigir que a pessoa separe o documento manualmente, formate cada lição ou reúna os PDFs por conta própria.

A base existente já permite selecionar ou arrastar um arquivo e exibir suas informações. O MVP reaproveita a janela de bandeja e essas duas formas de entrada. A inspeção de metadados deixa de ser a finalidade do produto; a ação principal passa a ser **Gerar PDF**.

O MVP será bem-sucedido quando uma pessoa puder selecionar um `.docx` estruturado com `Título 1`, escolher onde salvar e receber um único PDF com a abertura e todas as lições, na ordem original e com o template configurado.

Na versão 1.1, o objetivo é eliminar a preparação do ambiente: quem instala o Dropcast deve conseguir gerar o primeiro PDF sem instalar, localizar ou configurar outra ferramenta.

## 2. Usuário e fluxo principal

O usuário-alvo é quem prepara ou revisa materiais de curso em Word e quer publicar um PDF padronizado sem operar Pandoc e Typst pela linha de comando a cada conversão.

1. O usuário abre a gaveta do app e seleciona ou arrasta um `.docx`.
2. O app mostra o arquivo selecionado e disponibiliza a ação “Gerar PDF”.
3. Ao acionar “Gerar PDF”, o app lê e valida a configuração e verifica se o Pandoc e o Typst incluídos, ou os indicados no `config.toml`, funcionam.
4. O diálogo “Salvar como” sugere a pasta do documento e o mesmo nome-base com extensão `.pdf`. Se o destino existir, o app pede confirmação antes de permitir a substituição.
5. O app converte o DOCX em Markdown, identifica as partes, formata cada uma com Typst e reúne os PDFs.
6. Com o PDF publicado no destino escolhido, o app mostra o resultado e oferece “Abrir PDF” e “Abrir pasta de destino”.

Cancelar o diálogo de salvamento não inicia uma conversão nem altera arquivos de saída. O fluxo não exige uma prévia das lições ou uma segunda confirmação após a divisão do documento.

## 3. Requisitos funcionais

| ID | Requisito | Comportamento esperado |
|---|---|---|
| RF-01 | Entrada de arquivo | Aceitar um `.docx` por botão ou arraste. Se a seleção contiver vários arquivos, rejeitar a seleção inteira e explicar que o app aceita um por vez. Não escolher automaticamente um arquivo do grupo. |
| RF-02 | Configuração | Criar um `config.toml` com valores iniciais e oferecer “Abrir configurações”. Não incluir tela de preferências no MVP. Reler e validar o arquivo ao acionar “Gerar PDF” e usar os mesmos valores até o fim da execução. |
| RF-03 | Verificação de dependências | Verificar se Pandoc e Typst funcionam antes de iniciar. Usar o caminho do `config.toml`, quando houver; caso contrário, a ferramenta incluída. Se a ferramenta incluída faltar ou não executar, identificá-la e orientar a reinstalação do Dropcast. Se o problema for um caminho configurado, orientar a correção no `config.toml`. Não recorrer, sem aviso, a outra cópia instalada na máquina. |
| RF-04 | Conversão e mídias | Usar Pandoc para converter o DOCX em Markdown e disponibilizar as mídias necessárias para as etapas seguintes. Os trechos divididos devem continuar apontando corretamente para suas imagens durante a compilação. |
| RF-05 | Divisão em lições | Iniciar uma lição em cada `Título 1`. O título faz parte da lição, que segue até o próximo `Título 1` ou até o fim do documento. Subtítulos e outros elementos permanecem na parte em que aparecem. |
| RF-06 | Abertura e ausência de lições | Transformar o conteúdo anterior ao primeiro `Título 1` em uma abertura sem numeração. Não gerar abertura quando não houver conteúdo. Se nenhum `Título 1` for encontrado, interromper a execução e explicar como marcar as lições no Word. |
| RF-07 | Template e compilação | Usar um único template Typst ativo por execução. Fornecer um template padrão e aceitar um personalizado pelo `config.toml`. Gerar um PDF por lição e, quando existir, um PDF para a abertura. |
| RF-08 | Consolidação | Reunir os PDFs nesta ordem: abertura, se houver, seguida pelas lições na ordem de origem. A ordenação não deve depender dos nomes dos arquivos nem de números escritos nos títulos. |
| RF-09 | Publicação do resultado | Publicar o PDF final apenas depois que todas as partes forem compiladas e a consolidação terminar com sucesso. Um destino existente só pode ser substituído se o usuário tiver autorizado. Falha ou cancelamento não pode deixar um PDF parcial no destino final nem alterar um PDF preexistente. |
| RF-10 | Progresso e bandeja | Continuar a conversão quando a gaveta fechar ou perder o foco. Ao reabri-la, mostrar a etapa atual e, durante a compilação das lições, uma indicação como `Lição 3 de 12 — Exercícios`. Não é necessário estimar o tempo restante. |
| RF-11 | Cancelamento e concorrência | Permitir apenas uma conversão por vez, sem fila. Oferecer “Cancelar” durante a execução. Se o usuário escolher “Sair” na bandeja durante uma conversão, pedir confirmação antes de cancelar e fechar o app. |
| RF-12 | Intermediários | Por padrão, entregar apenas o PDF consolidado. Se a retenção estiver ativa, guardar os intermediários em uma pasta por execução, ao lado do destino escolhido, sem sobrescrever uma pasta de uma execução anterior. |
| RF-13 | Diagnóstico | Exibir uma mensagem curta com a etapa e, quando aplicável, o título da lição que falhou. Em “Ver detalhes”, disponibilizar a mensagem técnica para cópia, mesmo sem retenção de intermediários. Não anexar o conteúdo integral do curso ao diagnóstico. |
| RF-14 | Ferramentas incluídas | Os instaladores `.msi` e `.exe` devem incluir Pandoc e Typst em versões fixas, testadas em conjunto com o app. As ferramentas ficam na pasta do Dropcast, sem alterar o `PATH` nem interferir em outras instalações, e são atualizadas e removidas junto com o app. O app não baixa ferramentas durante o uso. |
| RF-15 | Licenças de terceiros | Instalar junto com o app os textos de licença e os avisos do Pandoc (GPL) e do Typst (Apache 2.0). Cada versão publicada deve indicar as versões incluídas e oferecer o código-fonte correspondente do Pandoc. |

## 4. Regras de conteúdo e apresentação

### 4.1 Divisão estrutural

A divisão deve reconhecer os títulos como elementos estruturais, não cortar o Markdown apenas procurando linhas que começam com `#`. O contrato de entrada é que `Título 1` esteja reservado para o início de lições. Texto em negrito ou com aparência de título no Word não substitui esse estilo.

Por exemplo, um documento com `Apresentação`, `Lição 01 — Instalação` em `Título 1`, `Requisitos` em `Título 2` e `Uso` em `Título 1` produz três partes: abertura, `Lição 01 — Instalação` e `Uso`. `Requisitos` fica dentro da primeira lição. O app não acrescenta um número ao título `Uso` nem duplica o `01` de `Lição 01 — Instalação`.

Não existe uma regra especial para apêndices no MVP. Conteúdo após o último `Título 1` pertence à última lição; um novo `Título 1` inicia outra parte, independentemente do texto do título.

### 4.2 Fidelidade esperada

| Preservar no MVP | Definido pelo template ou fora da garantia |
|---|---|
| Ordem do conteúdo, títulos, subtítulos e parágrafos | Fontes, margens, cores e paginação do Word |
| Negrito, itálico, listas e links dentro do escopo de formatação | Funcionamento de links que apontam de uma lição para outra |
| Imagens inseridas e tabelas simples | Reprodução fiel de caixas de texto, células mescladas e quebras manuais de página |
| Texto e numeração original dos títulos das lições | Atualização de sumário do Word, sumário consolidado e numeração contínua entre partes |

### 4.3 Contrato do template

O template padrão deve servir como referência editável para templates personalizados. O contrato documentado deve disponibilizar:

- Tipo da parte: `abertura` ou `lição`.
- Título original, quando houver.
- Posição da lição no curso, quando aplicável.
- Conteúdo da parte para composição no Typst.

A abertura usa o mesmo template, mas é identificada separadamente e não recebe número de lição. O template controla a apresentação; o app controla a divisão, a ordem e a compilação. O fluxo não exige formulário nem tenta inferir autor, instituição ou nome do curso.

## 5. Configuração e arquivos gerados

| Preferência | Padrão ou comportamento |
|---|---|
| Template Typst | Usar o template incluído quando nenhum personalizado for indicado. |
| Retenção de intermediários | Desativada. |
| Caminho do Pandoc | Vazio usa a versão incluída. Um caminho explícito é opcional e tem prioridade. |
| Caminho do Typst | Vazio usa a versão incluída. Um caminho explícito é opcional e tem prioridade. |

O `config.toml` deve ser editável sem recompilar ou reiniciar o app. Se um valor for inválido, mostre qual campo precisa de correção antes da conversão. Mudanças feitas durante uma execução só valem para a próxima.

Quando a retenção estiver ativada, a pasta da execução deve reunir o Markdown completo, os Markdown por parte, as mídias extraídas, os arquivos Typst gerados e os PDFs por parte. A abertura, quando existir, faz parte desse conjunto.

| Resultado da execução | PDF final | Arquivos intermediários |
|---|---|---|
| Sucesso | Publicado no destino autorizado. | Retidos apenas se a opção estiver ativa. |
| Falha | Não publicado; PDF preexistente permanece intacto. | Retidos apenas se a opção estiver ativa, com a pasta identificada como incompleta. |
| Cancelamento | Não publicado; PDF preexistente permanece intacto. | Descartados mesmo se a opção estiver ativa. |

## 6. Experiência e requisitos de qualidade

- Interface: manter a gaveta compacta, elegante e discreta, com hierarquia clara entre arquivo selecionado, ação principal, progresso e resultado.
- Responsividade: o processamento não deve travar a interface. O usuário deve conseguir reabrir a gaveta, consultar o progresso e solicitar cancelamento durante a conversão.
- Clareza operacional: diferenciar os estados de arquivo selecionado, processamento, sucesso, falha e cancelamento. Só exibir ações para abrir o PDF ou a pasta como resultado de uma publicação bem-sucedida.
- Integridade da saída: preparar e validar o resultado antes de publicá-lo. Os PDFs intermediários nunca devem ser apresentados como se fossem o consolidado.
- Manutenção: manter a lógica do pipeline separada da interface para que divisão, ordenação e regras de publicação possam ser verificadas sem depender da interação com a bandeja.
- Tamanho: o instalador e a instalação ficam bem maiores, sobretudo pelo Pandoc. Essa é a contrapartida aceita para dispensar a preparação do ambiente.
- Documentação: explicar a convenção `Título 1`, as versões de Pandoc e Typst incluídas e suas licenças, os campos do `config.toml`, o contrato do template e as limitações de fidelidade do MVP.

## 7. Critérios de aceite

| ID | Cenário | Resultado esperado |
|---|---|---|
| CA-01 | Converter um curso de referência com abertura, três lições em `Título 1`, subtítulos, imagem e tabela simples. | Gerar um único PDF final, com abertura e três lições nessa ordem, títulos intactos e imagem e tabela legíveis. |
| CA-02 | Converter um documento cujo primeiro conteúdo já é um `Título 1`. | Começar na primeira lição, sem página ou PDF de abertura vazio. |
| CA-03 | Converter um documento sem `Título 1`. | Explicar que nenhuma lição foi encontrada e não publicar um PDF. |
| CA-04 | Arrastar vários arquivos de uma vez. | Informar que o app aceita um `.docx` por vez e não iniciar a conversão. |
| CA-05 | Usar configuração inválida ou executar com uma ferramenta incluída ausente ou danificada. | Identificar o campo a corrigir ou a ferramenta com defeito, antes de converter. No segundo caso, orientar a reinstalação. |
| CA-06 | Fechar a gaveta durante a conversão e reabri-la. | A execução continua e a gaveta mostra a etapa atual ou o resultado, se já tiver terminado. |
| CA-07 | Simular uma falha de compilação em uma lição com PDF preexistente no destino. | Preservar o PDF anterior, indicar a lição com falha e permitir copiar os detalhes técnicos. |
| CA-08 | Cancelar uma execução com PDF preexistente no destino. | Preservar o PDF anterior, não publicar resultado parcial e descartar os intermediários. |
| CA-09 | Executar com retenção ativa, uma vez com sucesso e outra com falha. | Usar pastas distintas; na execução com falha, identificar os arquivos retidos como incompletos. |
| CA-10 | Editar o template ou o caminho de uma ferramenta no `config.toml` durante uma execução. | Preservar a configuração da execução atual e aplicar a mudança na seguinte, sem reiniciar o app. |
| CA-11 | Escolher um destino existente e testar a recusa e a autorização de substituição. | Sem autorização, não sobrescrever. Com autorização, substituir somente após a consolidação bem-sucedida. |
| CA-12 | Configurar um template personalizado compatível com o contrato. | Aplicar o novo visual à abertura e às lições sem mudar títulos, divisão ou ordem. |
| CA-13 | Instalar o Dropcast em um Windows sem Pandoc nem Typst, desconectar a rede e converter o curso de referência. | Gerar o PDF como em CA-01, sem configurar nada. |
| CA-14 | Converter em uma máquina com outras versões de Pandoc e Typst no `PATH` e, depois, informar uma delas no `config.toml`. | Usar as versões incluídas na primeira conversão e a indicada na segunda. |
| CA-15 | Atualizar a partir da versão 1.0 mantendo o `config.toml` e, depois, desinstalar. | A configuração anterior continua válida. A desinstalação remove as ferramentas incluídas, sem afetar outras instalações de Pandoc e Typst. |
| CA-16 | Examinar a pasta de instalação e a página da versão publicada. | Encontrar as licenças e os avisos na pasta; na página, as versões incluídas e o código-fonte do Pandoc. |

## 8. Fora do escopo

- Linux e macOS.
- Conversão em lote, fila ou múltiplos documentos por execução.
- Regras de divisão alternativas, prévia das lições, reordenação manual ou edição de conteúdo no app.
- Tela de preferências, perfis por curso ou seletor de templates na interface.
- Atualização automática do app ou das ferramentas incluídas.
- Instalador nativo para Windows em ARM64.
- Assinatura de código do instalador.
- Reprodução fiel do layout do Word ou garantia de suporte aos elementos complexos citados acima.
- Sumário consolidado ou navegável, numeração contínua de páginas e links entre lições.

## 9. Sequência sugerida de implementação

Os passos 1 a 4 correspondem ao MVP, já entregue. O passo 5 é a versão 1.1, detalhada nas etapas 7 a 10 do `PLANO.md`.

1. **Validar o pipeline com o curso de referência.** A partir de um `.docx` realista, comprovar a conversão para Markdown, a divisão estrutural, a resolução das imagens, a compilação pelo template e a consolidação na ordem correta. Esse é o primeiro marco porque testa a passagem entre Word, Markdown e Typst antes de acoplar o fluxo à interface.
2. Integrar o pipeline ao app existente. Reaproveitar seleção e arraste, adicionar “Gerar PDF”, o diálogo de destino, os estados da gaveta e o progresso.
3. Fechar os caminhos de falha. Implementar cancelamento, proteção do destino, diagnóstico copiável, validação de configuração e retenção de intermediários.
4. Executar os critérios de aceite no Windows. Documentar como preparar o DOCX, configurar o ambiente e adaptar o template padrão.
5. Incorporar Pandoc e Typst. Incluir as ferramentas e as licenças no instalador, passar a usá-las por padrão, automatizar a publicação e executar CA-05 e CA-13 a CA-16 em um Windows limpo.
