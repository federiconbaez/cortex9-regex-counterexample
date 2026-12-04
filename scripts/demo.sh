#!/usr/bin/env bash
# Demo reproducible: 11 refactors reales de regex como gate de CI, comparados contra la salida esperada.
set -euo pipefail
bin="$1"
mkdir -p demo-out
echo "### rxeq --pairs examples/refactors.tsv"
set +e
"$bin" --pairs examples/refactors.tsv | tee demo-out/refactors.out
rc=${PIPESTATUS[0]}
set -e
echo "código de salida: $rc (2 = algún refactor cambió el lenguaje)"
[ "$rc" -eq 2 ]
diff -u examples/refactors.out demo-out/refactors.out
echo
echo "### inclusión: ¿todo lo que aceptaba [a-z]+ lo acepta \\w+? ¿y al revés?"
"$bin" --subset '[a-z]+' '\w+'
"$bin" --subset '\w+' '[a-z]+' || true
echo
echo "### búsqueda en cualquier parte del texto"
"$bin" --search 'ERROR|FATAL' '(ERROR|FATAL)+'
"$bin" --search '^ERROR' 'ERROR' || true
echo
echo "demo OK"
