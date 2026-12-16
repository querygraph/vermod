#!/bin/sh
set -eu
mkdir -p _build/smoke/bin _build/smoke/share/vermod
cp _build/vermod-export bridge/vermod-ocaml _build/smoke/bin/
cp shared/vermod/request.py _build/smoke/share/vermod/
_build/smoke/bin/vermod-ocaml shared/vermod/requests/Quota.json --root shared --out _build/smoke/quota
cd _build/smoke
cp quota/verified.ml quota/verified.mli .
echo 'let () = assert (Verified.lean_grant 12 8 = 8 && Verified.lean_grant 3 8 = 3)' > demo.ml
ocamlfind ocamlopt -package zarith -linkpkg verified.mli verified.ml demo.ml -o demo
./demo
