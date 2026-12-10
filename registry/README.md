# Registry do Hiraku

Cada pasta em `modules/` é um módulo (`module.toml` + `files/` + `hooks/`).

A lista completa (25 hoje), com plataformas, versões fixadas, opções e estilos, está em
[docs/MODULOS.md](../docs/MODULOS.md), gerada dos manifests por
`python3 scripts/gen-module-catalog.py` (o CI confere que está em dia).

## Versões novas

`hiraku registry bump --registry registry/modules` busca as versões mais novas, baixa, calcula o
`sha256` e reescreve os manifests (o `registry.yml` faz isso toda segunda e só publica se o Vim
e o Neovim abrirem sem erro). O `hiraku install` recusa placeholder (`0.0.0`, zeros).

Substitui o antigo seletor interativo de aparência do kitty (`appearance-picker.sh`) e o
`palettes.sh`: as paletas viraram arquivos em `kitty/files/palettes/` e a escolha, uma opção.
