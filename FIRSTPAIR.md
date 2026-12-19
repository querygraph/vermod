# Verified Modules on First Pair

slug: vermod
shelf: programming, querygraph
default_edition: full

## Ownership

Vermod owns [the manuscript](INTRODUCTION.md), examples, artwork,
`book.build.json` and the [announcement](docs/blog/vermod/post.md).
The book version is independent of the Vermod crates. The First Pair
repository in `~/src/firstpair` owns the shared builder, public catalog,
hosted readers, downloads, deployment and iCloud delivery. Consult its
`AGENTS.md` before publishing.

## Build

Run from the Vermod root. For the Spinoza prerequisites see
[the worked example](examples/spinoza/README.md#run-it).

```sh
make bootstrap LEANOX=.deps/leanox
make -C ../vox vox-install
make intro-vox spinoza LEANOX=.deps/leanox
"$HOME/src/firstpair/publishing/scripts/build-library-book.sh" --repo-root "$PWD"
```

The Vox chapter uses [Aurox 0.3.0](https://github.com/querygraph/vox/tree/v0.3.0)
in the same OxCaml switch. `intro-vox` runs the original tutorial,
two working parallel callers and two deliberately broken callers. Check
the [published Vox Guide](https://firstpair.org/read/vox/) before
releasing this edition. The original `make intro` works without Vox.
In [the disclosure exercise](INTRODUCTION.md#would-we-catch-a-wrong-stamp),
check that `vox diagnose` reports V103 on the unsaved buffer,
inspect `decision_iff` and `recall_hidden`, and run
`make -C ../vox vox-recall JOBS=8` with both AnTT tools configured.

The builder runs `docs/book/prepare.py` to turn tutorial sections into
chapters and link to the exact source revision. It checks the PDF, EPUB,
web readers and version marker in `docs/book/dist`. Keep the generated
books and scratch directory out of Git.

For the Rattle and Vox chapter, follow [the Linux setup](antt/README.md)
and run `make antt-test RECALL=../typesec/oxcaml/vox/recall.ml`.
Compare the 52 observations, the two checked-in TypeSec tables,
the generated Rattle client and the additional AnTT law. Keep the
original Lean tests in the release checklist.

## Publish

Build again from the final clean, pushed commit, including any textpack
handoff. Verify both repositories, then review the plan before publishing.

```sh
repo="$PWD"
cd "$HOME/src/firstpair"
python3 publishing/scripts/git_publish_preflight.py . "$repo"
publish_vermod_book() {
  npm run library:publish -- "$repo" \
    --title "Verified Modules in Lean, OCaml, and Rust" \
    --kicker "Programming with proofs" \
    --description "Can an empty search result give away a secret? Follow Dudley into a TypeSec memory vault. Compare slean and LeanOx with Rattle and Vox as they check the same 52 decisions, then search a frozen ranking in parallel." \
    --tags "Lean,OCaml,Rust,Python,TypeSec,Vox,OxCaml,AnTT,Rattle,Formal verification" \
    --lang en "$@"
}
publish_vermod_book --dry-run --no-build --no-smoke --no-deploy --no-icloud
```

With authorization for a live publication, run `publish_vermod_book --no-deploy`
in the same shell. First Pair’s Git integration deploys the pushed catalog
commit to production. This option skips the second deployment via the local
Vercel CLI. Verify the catalog, both shelves, readers, download routes,
and iCloud files. Confirm the publisher pushed its manifests.

## Blog textpack

Run from Vermod after pushing the post and headboard. Stamp and inspect
the pack, commit and push the three files in `docs/blog/vermod/dist`, then
run the delivery wrapper from the clean repository.

```sh
export REPO_ROOT="$PWD" BLOG_DOMAIN=querygraph.ai BLOG_VERSION=1.0.0
export BLOG_TAGS="Lean,OCaml,Rust,TypeSec,Formal Verification"
export BLOG_EXCERPT="Dudley knows his shopping list mentions pistachios. When it disappears from a search, he learns a secret about the bakery’s new cake. What can a Lean proof tell us about the bug?"
"$HOME/src/firstpair/publishing/scripts/stamp-versioned-blog.sh" docs/blog/vermod
unzip -t docs/blog/vermod/dist/vermod.textpack
unzip -p docs/blog/vermod/dist/vermod.textpack '*/info.json'
```

After the handoff commit is pushed, deliver the versioned pack with

```sh
"$HOME/src/firstpair/publishing/scripts/publish-versioned-blog.sh" docs/blog/vermod "$HOME/icloud/blogs"
```
