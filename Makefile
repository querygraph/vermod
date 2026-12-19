SHELL := /bin/sh
LEANOX ?= $(if $(wildcard ../leanox/VERIFIED-MODULES.md),../leanox,.deps/leanox)
LEANOX_ROOT := $(abspath $(LEANOX))
LEANOX_REV := 58f7c4283a417af584f0726be14c4af596cbbfee
SWITCH ?= 5.4.0+ox
OPAM := opam exec --switch=$(SWITCH) --
CARGO ?= cargo +stable
LIB := $(LEANOX_ROOT)/_build/default/lib
export VERMOD_BRIDGE := $(CURDIR)/_build/vermod-export
export LEANOX_ROOT
export PATH := $(PATH):$(HOME)/.elan/bin

.PHONY: all bootstrap bridge bridge-archive test cli conformance
all: bridge cli

bootstrap:
	@test -d "$(LEANOX_ROOT)/.git" || git clone --branch verified-modules https://github.com/querygraph/leanox.git "$(LEANOX_ROOT)"
	@if [ "$(LEANOX)" = ".deps/leanox" ]; then git -C "$(LEANOX_ROOT)" switch --detach $(LEANOX_REV); fi
	$(MAKE) all

bridge:
	@test "$$(git -C "$(LEANOX_ROOT)" rev-parse HEAD)" = "$(LEANOX_REV)" || { echo 'Set LEANOX to the pinned checkout or run make bootstrap LEANOX=.deps/leanox'; exit 1; }
	git -C "$(LEANOX_ROOT)" diff --exit-code HEAD -- lib runtime tools dune-project
	$(MAKE) bridge-archive

# The opam distribution includes the pinned sources and runs inside its switch.
bridge-archive:
	cd "$(LEANOX_ROOT)" && $(OPAM) dune build --profile release lib/leanox_core.cmxa lib/leanox.cmxa
	mkdir -p _build
	echo 'let revision = "$(LEANOX_REV)"' > _build/version.ml
	cd _build && $(OPAM) ocamlopt -c version.ml
	cd _build && $(OPAM) ocamlfind ocamlopt -package unix,zarith,yojson \
	  -I "$(LIB)" -I "$(LIB)/.leanox_core.objs/byte" -I "$(LIB)/.leanox_core.objs/native" \
	  -I "$(LIB)/.leanox.objs/byte" -I "$(LIB)/.leanox.objs/native" \
	  -o export.cmx -c ../bridge/export.ml
	cd _build && $(OPAM) ocamlfind ocamlopt -package unix,zarith,yojson -linkpkg \
	  -I "$(LIB)" leanox_core.cmxa leanox.cmxa version.cmx export.cmx -o vermod-export

cli:
	$(CARGO) build --locked -p vermod-build

_build/scheduler.ndjson: $(LEANOX_ROOT)/tools/scheduler.sh $(LEANOX_ROOT)/tools/prelude.sh $(LEANOX_ROOT)/lean-toolchain
	mkdir -p "$(@D)"
	cd "$(LEANOX_ROOT)" && sh tools/scheduler.sh > "$(CURDIR)/$@.tmp"
	mv $@.tmp $@

conformance: all _build/scheduler.ndjson
	cd shared && python3 -B vermod/request.py && python3 -B -m unittest discover -s vermod
	cd shared/examples/verified_access && python3 -B check_vectors.py
	cd shared && lean proofs/Scheduler.lean
	$(CARGO) build --locked -p vermod-conformance --examples
	$(CARGO) test --locked --workspace
	$(OPAM) python3 -B tests/conformance.py

.PHONY: intro
intro: all
	cd examples/recall && lean Recall.lean
	$(OPAM) python3 -B tests/intro.py

# Optional book chapter. Keep the base tutorial independent of Aurox.
.PHONY: intro-vox
intro-vox: intro
	$(OPAM) python3 -B tests/ordered_recall.py

# The AnTT driver is independent of the Lean bridge and export.
VOX_ROOT ?= $(HOME)/src/vox
RECALL ?= $(VOX_ROOT)/examples/typesec/recall.ml
ANTT_JOBS ?= 4
.PHONY: antt antt-test
antt:
	$(OPAM) bridge/vermod-antt build --client "$(RECALL)" --out _build/antt -j $(ANTT_JOBS)
	@echo "Rattle and Vox checked the memory policy. See _build/antt/report.json."

antt-test: antt
	$(OPAM) python3 -B tests/antt.py _build/antt "$(RECALL)" $(ANTT_JOBS)

test: conformance consumer intro
	# Dune passes a bare parity.exe to the pinned Python runner.
	PATH="$(LEANOX_ROOT)/_build/default/examples/verified_access:$$PATH" $(MAKE) -C "$(LEANOX_ROOT)" SWITCH=$(SWITCH) verified-modules

.PHONY: consumer
consumer: all
	python3 -B tests/consumer.py

# Optional companion to the introduction. Uses the published Spinoza APIs.
SPINOZA := $(CURDIR)/_build/spinoza
.PHONY: spinoza
spinoza: all $(SPINOZA)/venv/.installed
	@test "$$($(OPAM) ocamlfind query -format '%v' typesec.memory)" = "1.0.0" || \
	  { echo 'Install typesec.1.0.0 in $(SWITCH) as described in examples/spinoza/README.md'; exit 1; }
	@set -e; for name in Labels Visibility; do \
	  (cd examples/spinoza/proofs && lean "$$name.lean"); \
	  "$${CARGO_TARGET_DIR:-target}/debug/vermod" build "examples/spinoza/proofs/$$name.json" \
	    --root examples/spinoza/proofs --backend both --out "$(SPINOZA)/$$name"; \
	  for ext in ml mli; do cp "$(SPINOZA)/$$name/verified.$$ext" "$(SPINOZA)/$$name.$$ext"; done; \
	done
	cp examples/spinoza/client.ml "$(SPINOZA)/"
	cd "$(SPINOZA)" && $(OPAM) ocamlfind ocamlopt -package typesec.memory,zarith -linkpkg \
	  Labels.mli Labels.ml Visibility.mli Visibility.ml client.ml -o ocaml
	SPINOZA_OUT="$(SPINOZA)" $(CARGO) build --locked --manifest-path examples/spinoza/Cargo.toml \
	  --target-dir "$(SPINOZA)/cargo"
	"$(SPINOZA)/venv/bin/python" -I examples/spinoza/check.py

$(SPINOZA)/venv/.installed: examples/spinoza/requirements.txt
	python3 -m venv "$(SPINOZA)/venv"
	TYPESEC_OPAM_SWITCH="$(SWITCH)" "$(SPINOZA)/venv/bin/python" -m pip install -r $<
	touch "$@"
