# Extensões locais

Uma extensão é um módulo seu. Ela usa o mesmo formato dos módulos oficiais do
`registry/modules/`, mas fica na sua máquina, na pasta `extensions` da configuração do
hiraku:

| Sistema | Pasta |
|---|---|
| Linux | `~/.config/hiraku/extensions/<id>/` |
| macOS | `~/Library/Application Support/hiraku/extensions/<id>/` |
| Windows | `%APPDATA%\hiraku\extensions\<id>\` |

Use uma extensão para instalar e configurar algo que o registry não tem: um programa da
sua área, o seu `htoprc`, um script do trabalho. Ela aparece em **Módulos** (com a
etiqueta *extensão local*), tem opções em **Personalizar**, entra no sync e vai para o
Histórico como qualquer módulo.

## Começar

No app: **Módulos › Extensões locais › Nova extensão**. No terminal:

```sh
hiraku ext new meu-htop "Meu htop"     # cria a pasta com um module.toml comentado
$EDITOR ~/.config/hiraku/extensions/meu-htop/module.toml
hiraku ext show meu-htop               # o que ela pode fazer (e se tem erro)
hiraku ext allow meu-htop              # permite (mostra a lista antes)
hiraku enable meu-htop                 # entra no sync
hiraku sync
```

O esqueleto já funciona: ele escreve `~/.config/meu-htop/exemplo.conf` com a opção
`saudacao`, que você muda em **Personalizar** ou com `hiraku set meu-htop saudacao=oi`.

## Estrutura

```
meu-htop/
├── module.toml        # obrigatório; o id precisa ser o nome da pasta
├── files/             # configs (com template = true, aceitam {{ opção }})
└── hooks/             # scripts .sh rodados depois de instalar/configurar
```

O `module.toml` aceita tudo o que os oficiais aceitam. A referência completa está em
[DESENVOLVIMENTO.md](DESENVOLVIMENTO.md#configs-modos-opções-e-hooks), e há bons exemplos em
`registry/modules/`:

- só configuração com opções: `atuin`, `lf`;
- binário fixado com `sha256`: `dust`, `jq`;
- bloco dentro de um arquivo seu: `delta` (no `~/.gitconfig`) e `shell`;
- plugins baixados por hook: `tmux`, ligados na aba Descobrir;
- estilos prontos (`[[preset]]`): `tmux`, `kitty`, `nvim`.

`tags = [...]` põe a extensão no filtro **Para** (vim, tmux, kitty, terminal, shell, git,
arquivos, fonte, tema, dev) e `discover = ["tmux"]` faz ela aparecer na aba Descobrir do
tmux.

## Permissões

Nenhuma extensão roda sem permissão. O hiraku lê o manifest e mostra o que ela pode fazer
antes de você permitir:

- **pacotes do sistema**: com apt, dnf, pacman ou zypper, pedem a senha do sudo. Pacotes
  podem rodar scripts como root. A regra do *Lembrar a senha do sudo* só cobre os pacotes
  oficiais, então os de uma extensão sempre pedem a senha;
- **downloads**: de quais sites ela baixa binários ou repositórios git;
- **scripts e comandos** (hooks): rodam com o seu usuário. Leia antes de permitir;
- **sudo** em algum hook;
- **arquivos** que ela escreve, com aviso se algum ficar fora da sua pasta pessoal;
- **script remoto** (`method = "script"`): só roda no sync manual, nunca no agendado.

A permissão vale para o conteúdo exato da pasta, guardado como um hash de todos os
arquivos. Se você (ou outra pessoa) mudar qualquer arquivo, a permissão cai e a extensão
fica **mudou desde a permissão** até ser revista. Enquanto isso, o sync pula a extensão com
um aviso e segue com o resto.

A permissão é desta máquina: fica em `extensions-trust.toml`, na pasta de estado, e não vai
junto com perfis exportados. Permitir e retirar vão para o Histórico, com Desfazer.

## Regras

- O id é o nome da pasta: minúsculas, números e `-`.
- Uma extensão não pode usar o id de um módulo oficial: ela aparece **com problema** e não
  roda.
- `src` de configs e `script` de hooks precisam existir dentro da pasta.
- Retirar a permissão ou desabilitar não desinstala nada. Para tirar o que ela instalou, use
  **Desinstalar**.

## Terminal

| Comando | O que faz |
|---|---|
| `hiraku ext` | lista: ● habilitada, e a situação de cada uma |
| `hiraku ext show <id>` | o que pode fazer, a pasta e o problema, se houver |
| `hiraku ext allow <id>` | mostra a lista e permite |
| `hiraku ext revoke <id>` | retira a permissão |
| `hiraku ext new <id> [nome]` | cria o esqueleto |
