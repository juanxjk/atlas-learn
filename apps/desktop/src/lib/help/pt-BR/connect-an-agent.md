# Conectar um agente de IA (MCP)

Agentes que aceitam MCP podem trabalhar direto com o Atlas Learn. Eles leem e buscam nos seus tópicos e adicionam anotações, cartões, questões de múltipla escolha e desafios de programação, sem copiar e colar. O próprio Atlas Learn nunca chama uma IA.

## Conecte um

1. Abra **Configurações** e escolha a aba **Agentes de IA**.
2. Escolha **Copiar** e adicione a entrada às configurações de MCP do seu agente. Se o seu agente usar outro formato ou pedir um comando, use os mesmos valores de `command`, `args` e, se aparecer, `env`. Em um comando, coloque entre aspas um caminho com espaços.
3. Para o agente poder adicionar material, ligue **Permitir que os agentes adicionem e atualizem conteúdo neste perfil**. Em um perfil novo, essa opção vem desligada.
4. Peça ao agente para preparar material. Ele aparece no Atlas Learn conforme é adicionado.

A entrada conecta o agente ao perfil que estava aberto quando você a copiou. Se você mover ou atualizar o app, copie-a de novo.

## Mantenha o controle

- Em **O que os agentes podem fazer neste perfil**, desligue a leitura, a escrita ou as duas. A mudança vale a partir do próximo pedido do agente.
- Todo perfil novo começa com a escrita desligada, inclusive o primeiro. Os perfis que você já tinha mantêm a configuração.
- O app não chama nenhuma IA, mas um agente pode enviar o que lê nos seus tópicos ao serviço de IA dele.
- Um desafio que um agente adiciona contém código. Nada é executado quando ele é adicionado: antes de executar, leia o código e marque que leu.
- Agentes não podem apagar nada. Um agente que importa de novo um item com a mesma chave pode substituí-lo, até um que você mesmo adicionou.
- Em **Importações recentes de agentes**, escolha **Desfazer** para voltar atrás em uma importação. Os itens adicionados são removidos e os substituídos voltam ao que eram. O que você revisou, usou em uma prova, marcou como aprendido, moveu, colocou na Lixeira ou mudou depois permanece, assim como um desafio para o qual você enviou uma solução, e você vê quantos são. Uma solução digitada e não enviada se perde junto com um desafio removido.
