#!/usr/bin/env bash
# Reúne o código-fonte correspondente ao pandoc.exe distribuído (RF-15, GPL).
#
# Ao atualizar o Pandoc, refaça scripts/fontes-pandoc/ a partir do `cabal freeze`
# impresso no log do build oficial para Windows: o repositório deles não o guarda.
set -euo pipefail

versao=3.15
raiz=$(cd "$(dirname "$0")/.." && pwd)
lista=$raiz/scripts/fontes-pandoc
nome=pandoc-$versao-codigo-fonte
pasta=$raiz/target/$nome

if ! tr -d '\r' < "$raiz/src-tauri/LICENCAS.txt" | grep -qxF "Pandoc $versao"; then
    echo "O LICENCAS.txt não cita o Pandoc $versao: atualize scripts/fontes-pandoc/." >&2
    exit 1
fi

mkdir -p "$pasta"
cp "$lista/LEIA-ME.txt" "$lista/cabal.project.freeze" "$pasta/"
cd "$pasta"
awk '{ print "url = \"" $2 "\"\nremote-name" }' "$lista/fontes.txt" |
    curl --config - --fail --location --silent --show-error \
        --retry 5 --parallel --parallel-max 8
awk '{ sub(".*/", "", $2); print $1 "  " $2 }' "$lista/fontes.txt" |
    sha256sum --check --quiet --strict
# Sem compressão: o conteúdo já está comprimido.
tar -cf "$pasta.tar" -C "$raiz/target" "$nome"
echo "$pasta.tar"
