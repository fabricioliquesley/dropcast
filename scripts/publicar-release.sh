#!/usr/bin/env bash
# Publica a versão só com os instaladores. O código-fonte do Pandoc (RF-15, GPL) fica em
# uma Release própria, para não confundir quem quer apenas baixar o app.
#
# Uso: publicar-release.sh <tag> <pasta com os artefatos do workflow>
set -euo pipefail

tag=$1
artefatos=$2
raiz=$(cd "$(dirname "$0")/.." && pwd)
pagina=https://github.com/$GITHUB_REPOSITORY/releases

# Falha se não houver exatamente um arquivo com a extensão.
unico() {
    local achados
    mapfile -t achados < <(find "$artefatos" -type f -name "*$1")
    if [[ ${#achados[@]} -ne 1 ]]; then
        echo "Esperado um arquivo $1 em $artefatos; há ${#achados[@]}." >&2
        return 1
    fi
    echo "${achados[0]}"
}

exe=$(unico .exe)
msi=$(unico .msi)
fontes=$(unico -codigo-fonte.tar)
pacote=$(basename "$fontes")
ferramenta=${pacote%-codigo-fonte.tar}
tag_fontes=fontes-$ferramenta

# Vem antes do instalador: ele nunca fica público sem o código correspondente.
publicar_fontes() {
    if gh release view "$tag_fontes" --json isDraft,assets \
        --jq 'select(.isDraft | not) | .assets[].name' | grep -qxF "$pacote"; then
        echo "$tag_fontes já está publicada."
        return
    fi
    # Pré-lançamento para nunca ocupar o lugar da versão mais recente do app.
    gh release create "$tag_fontes" "$fontes" --prerelease \
        --title "Código-fonte: $ferramenta" --notes-file - <<FIM
**Procurando o Dropcast?** Baixe o instalador na [página de versões]($pagina).

Este é o código-fonte do Pandoc incluído no Dropcast e das bibliotecas embutidas nele,
oferecido conforme a GPL. Não é necessário para instalar nem para usar o app.
FIM
}

notas() {
    local download=$pagina/download/$tag
    cat <<FIM
## [Baixar para Windows (.exe)]($download/$(basename "$exe"))

Alternativa para instalar em toda a máquina: [instalador .msi]($download/$(basename "$msi")).

O Pandoc e o Typst já vêm incluídos; não é preciso instalar mais nada. O instalador não é
assinado, então o SmartScreen do Windows avisa na instalação.

**Ferramentas incluídas**
$(tr -d '\r' < "$raiz/src-tauri/LICENCAS.txt" | grep -E '^(Pandoc|Typst) [0-9.]+$' | sed 's/^/- /')

<sub>Licenças: [código-fonte do Pandoc incluído]($pagina/tag/$tag_fontes) (GPL). Os arquivos
“Source code” abaixo são adicionados pelo GitHub e não são necessários para usar o app.</sub>
FIM
}

publicar_fontes
opcoes=(--latest)
if [[ "$tag" == *-rc.* ]]; then opcoes=(--prerelease); fi
notas | gh release create "$tag" "$exe" "$msi" --verify-tag "${opcoes[@]}" \
    --title "Dropcast ${tag#v}" --notes-file -
