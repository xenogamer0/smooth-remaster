# Google Agenda, passo a passo

O Smooth Remaster pode manter a agenda dele igual à do Google Agenda. Para isso o Google exige uma chave, e **cada pessoa cria a sua**. Nenhuma chave vem com o programa, e a sua nunca sai do seu PC. É de graça, leva alguns minutos e você faz uma vez só.

Os mesmos passos estão no programa: *Configurações → Clima e contas → Configurar o Google Agenda*. Cada um tem um botão que abre a página certa.

1. **Crie um projeto.** Abra [Novo projeto](https://console.cloud.google.com/projectcreate), entre com a conta Google da agenda que você quer, digite qualquer nome, como `Minha agenda`, e clique em *Criar*.
2. **Ative a agenda.** Abra [Google Calendar API](https://console.cloud.google.com/apis/library/calendar-json.googleapis.com). Confira se o seu projeto é o que está escolhido no topo da página e clique em *Ativar*.
3. **Diga quem vai usar.** Abra [Branding](https://console.cloud.google.com/auth/branding) e clique em *Começar* (Get started). Digite um nome e escolha o seu e-mail, escolha *Externo*, digite o seu e-mail de novo, aceite a política e clique em *Criar*.
4. **Publique.** Abra [Público-alvo](https://console.cloud.google.com/auth/audience) e clique em *Publicar app*. Ninguém mais vê. Enquanto está em teste, o Google corta o acesso depois de sete dias.
5. **Crie a chave.** Abra [Clientes](https://console.cloud.google.com/auth/clients) e clique em *Criar cliente*. No tipo, escolha *App para computador*, clique em *Criar* e depois em *Baixar o JSON*. Deixe o arquivo na pasta de downloads, com o nome que ele tem.
6. **Conecte.** De volta ao Smooth Remaster, clique em *Conectar* no passo 6. Ele pega o arquivo dos seus downloads e abre o navegador. Escolha a sua conta e permita.

O Google vai avisar que *não verificou este app*. O app em questão é o projeto que você acabou de criar. Clique em *Avançado* e depois em *Acessar (o nome que você digitou)*.

## Bom saber

- O que você adiciona vai para a sua agenda principal. As agendas marcadas no Google Agenda aparecem no Smooth Remaster.
- Os eventos são conferidos a cada cinco minutos, mais ou menos, e quando você abre o painel inicial.
- Só dá para apagar pelo Smooth Remaster os eventos criados nele.
- A chave é o `google.json` em `%LOCALAPPDATA%\Smooth Remaster`. O acesso que você deu fica ao lado, no `google.bin`, criptografado pelo Windows para o seu usuário. Depois de conectar, pode apagar o arquivo dos downloads. Não mande ele para ninguém.
- *Desconectar* joga fora o acesso neste PC. Para tirar também no Google, abra as [conexões da sua conta](https://myaccount.google.com/connections).

## Se algo der errado

| O que aparece | O que fazer |
| --- | --- |
| Ainda não há chave do Google nos seus downloads | Refaça o passo 5. O arquivo se chama `client_secret_….json`. |
| Ative a API Google Calendar no seu projeto do Google | Refaça o passo 2, com o projeto certo escolhido no topo. Pode levar alguns minutos para valer. |
| O Google pede que você conecte de novo | Clique em *Conectar*. Se acontece toda semana, faltou o passo 4. |
| O acesso não foi permitido | Clique em *Conectar* de novo e deixe todas as caixas marcadas. |
