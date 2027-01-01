# Perfis e seus dados

Um perfil é um lugar separado para o seu material de estudo. Use um para cada pessoa ou finalidade, como trabalho e escola.

Perfis não têm senha: qualquer pessoa que use a sua conta do computador pode abri-los.

## Trabalhe com perfis

- Abra **Gerenciar perfis** no seletor de perfil para ver todos eles.
- Cada cartão mostra quanto o perfil guarda, quando você o estudou pela última vez e a pasta dele. Um perfil marcado como indisponível perdeu a pasta ou o arquivo: conecte a unidade de novo ou remova-o da lista.
- Uma pasta sincronizada pelo Dropbox, iCloud ou similar pode danificar um perfil enquanto ele está aberto. Troque para outro perfil antes de sincronizar.
- Escolha **Novo perfil**, digite um nome e escolha **Criar**. Um perfil novo começa vazio e abre na hora. Para guardar os arquivos em outro lugar, use antes **Escolher onde guardar…**.
- Escolha **Abrir uma pasta de perfil…** para adicionar um perfil que você já tem em uma pasta. Escolha a pasta, confira e escolha **Adicionar perfil**. Abra apenas pastas feitas por você ou de confiança: o código nelas pode ser executado sem perguntar.
- Use o lápis de um perfil para **Renomear**. **Remover da lista** tira o perfil da lista, e a pasta e os arquivos ficam onde estão. O perfil aberto não pode ser removido.
- Escolha **Trocar** para abrir outro perfil.
- Aperte a estrela de um perfil (**Definir como padrão**) para abri-lo toda vez que o app iniciar.
- Um perfil salvo por uma versão mais nova do app avisa isso no cartão. Atualize o app para abri-lo. Nada nele é alterado.
- Um perfil ou backup criado por uma versão de desenvolvimento anterior ao primeiro lançamento não pode ser aberto. Os arquivos são mantidos como estão.

## Seus dados

- Tudo é salvo no seu computador, em uma pasta para cada perfil. O app não precisa de conta. Se você guardar um perfil em uma pasta que outro programa sincroniza pela internet, esse programa vai copiá-lo.

## Faça backup e restaure

- Em **Gerenciar perfis**, escolha **Fazer backup…** em um perfil, marque **Um arquivo zip** ou **Uma pasta** e escolha onde salvar. Copiar a pasta de um perfil à mão com o app aberto pode deixar de fora mudanças recentes, por isso use **Fazer backup…**.
- Para parar um backup em andamento, escolha **Cancelar** ao lado dele. Nada é salvo.
- O backup não é criptografado: quem conseguir abri-lo poderá lê-lo. Uma pasta sincronizada pela internet o envia para lá.
- Escolha **Restaurar um backup…** e depois o arquivo zip ou a pasta. Veja o que há nele e escolha **Restaurar**. Ele vira um perfil novo, e seus outros perfis não mudam.
- Restaure apenas backups feitos por você ou de confiança: o código neles pode ser executado sem perguntar.
- Os agentes de IA não podem usar um perfil restaurado até você permitir. Um agente configurado para o original continua usando o original.

## Uma cópia com uma alteração inacabada

Uma pasta ou um zip copiado enquanto uma alteração era gravada não pode ser aberto nem restaurado. Se você ainda tem o original, abra-o no app, feche o app e copie novamente.

Se esta é a sua única cópia, e ela é sua, você mesmo pode desfazer a alteração inacabada. O que estava sendo gravado naquele momento se perde:

1. Se for um zip, descompacte-o.
2. Faça uma segunda cópia da pasta inteira e guarde-a. Não apague nem mova nenhum arquivo dela, inclusive o que termina em `-journal`.
3. Instale a ferramenta gratuita de linha de comando do SQLite, `sqlite3`, se o seu computador não a tiver.
4. Em um terminal, entre na pasta que contém `profile.db` e `profile.db-journal` e execute `sqlite3 profile.db "PRAGMA integrity_check;"`. O comando desfaz a alteração e deve responder `ok`, e o arquivo que termina em `-journal` deixa de existir.
5. Abra a pasta ou restaure-a novamente. Se o `sqlite3` responder outra coisa, guarde a sua segunda cópia.

## Quando o app usa a internet

O app só usa a internet nos casos abaixo. O site contatado vê seu endereço de rede e o que foi pedido. O app nunca envia suas notas.

- Títulos e imagens dos vídeos: quando uma nota com vídeo está na tela, o app os pede ao site do vídeo (YouTube, Vimeo, Dailymotion ou Rumble). Isso acontece sozinho, sem clique. Vem ativado. Para parar, desative **Mostrar títulos e imagens dos vídeos** em **Configurações**, em **Privacidade**.
- Reproduzir um vídeo: o player do YouTube, Vimeo ou Rumble se conecta a esse site e, no YouTube, ao Google. O player também pode contatar outros serviços próprios.
- **Transcrição**: embaixo de um vídeo do YouTube, o app pede o texto ao YouTube.
- **Baixar e verificar**: ao importar um estudo, o app o baixa do GitHub.
- Abrir o navegador: um vídeo do Dailymotion e as páginas do projeto e do autor no GitHub.

O app não chama nenhuma IA. Um agente de IA que você conectar, ou um chat em que você colar algo, pode enviar o que lê ou o que você cola ao serviço dele.

## Onde ficam os itens excluídos

- O que você exclui fica na **Lixeira** do perfil até escolher **Excluir definitivamente** ou **Esvaziar a Lixeira**. Nada é esvaziado sozinho.
- A exclusão definitiva não alcança cópias feitas antes: os backups que você fez, as cópias na pasta do perfil, pastas que você copiou, exportações ou cópias de outro programa. Elas ainda podem conter o texto.
