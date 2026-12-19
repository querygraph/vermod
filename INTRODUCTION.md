# Verified Modules in Lean, OCaml, and Rust

*An introduction for people who know how to map and fold and have yet to
write a proof.*

![Dudley at his café table, looking for the pencil behind his ear.](cover/dudley-cafe.png)

**Meet Dudley.** A regular at a café on West 72nd Street, Dudley can lose the pencil behind his ear and still spot a missing case in your proof. In a Dudley edition he takes the other chair. He tries the next line before we explain it, objects when we skip a step, and occasionally makes a mistake worth keeping. Try answering him before you read on.

*Portrait from [Functional Programming in Lean for Functional Programmers, Edition 2D](https://firstpair.org/read/fpilfp/2d/), created with [OpenAI’s image generator](https://github.com/firstpair/fpilfp/blob/734f0db7/docs/Dudley.md).*

At a café on West 72nd Street, Dudley writes **pistachio** on a
napkin and slides it across the table.

> **Dudley** — Suppose I search the bakery’s notes for that word. I get
> back “One match. You don’t have permission to read it.” Have I learned
> anything about the new cake?

He knows that at least one note mentions pistachio. Now suppose he asks
for the list of notes, without a search term. The bakery lets him see
that note A exists, with its contents blacked out. He still has to guess
the ingredient.

The very same redaction can be appropriate for a list and give away the
answer to a search. The difference is **how the record got into the
result set**. Let's write that distinction down once, prove the cases we
care about, and call the result from two ordinary programs.

A **verified module** in Vermod is a collection of pure Lean functions
with an explicit contract. The contract names the functions that callers
can use, the theorems the build must check, and the assumptions it may
accept. A successful build gives us typed host code and a report. We'll
see exactly how much confidence to put in each.

You can read straight through without installing anything. The complete
[Lean file](examples/recall/Recall.lean), [OCaml client](examples/recall/client.ml)
and [Rust client](examples/recall/client.rs) fit in one directory.
[Run the experiment](#run-the-experiment) whenever you like.
Then try [TypeSec 1.0.0 Spinoza](#typesec-100-spinoza) with a real vault
and a Python client.

For a slower introduction to Lean, join Dudley in
[*Functional Programming in Lean for Functional Programmers*, edition 2D](https://firstpair.org/read/fpilfp/2d/).
We'll introduce each bit of Lean as we need it here.

## What the caller already knows

[TypeSec](https://github.com/querygraph/typesec) is a toolkit for controlling
what an AI agent can do. Suppose an agent has a memory vault full of notes.
In TypeSec's Rust API, a call to read a space requires a value of type
`Capability<CanRead, MemorySpace>`. The policy engine can issue that value
after approving a request. A caller holding only a write capability gets
a type error at the read call.

The records in that space can still have different privacy labels.
A reader with `Internal` clearance can see an `Internal` note and a
`Public` one. A `Secret` note is above that reader's ceiling. Which notes
match a query, and what labels they carry, are facts we learn at run time.

> **Dudley** — I brought the right ticket. Now you want to look in
> every envelope?
>
> **Me** — The ticket says you may open the drawer. The
> drawer contains envelopes addressed to different people.
>
> **Dudley** — All right. Who tells your function which ones are mine?

The host does. It checks the space, quarantine, validity, retention and
purpose of each candidate. For the records still in play, it compares
the record's label with the caller's ceiling. Call the result `within`.
It also knows whether it selected records by content.

We'll model two ways of selecting candidates. A *scan* here means a
content-independent listing where policy permits a stub with an ID and
label. In a *search*, the contents helped select the candidates. Even a
search with no text box, such as a similarity query, belongs in the
second category.

| Within clearance? | How selected? | What the caller may get |
| --- | --- | --- |
| Yes | Scan | Reveal the record |
| Yes | Search | Reveal the record |
| No | Scan | Redact the contents, return the stub |
| No | Search | Suppress the result entirely |

These are the decisions behind TypeSec's
[Rust](https://github.com/querygraph/typesec/blob/v1.0.0/crates/typesec-memory/src/vault/visibility.rs)
and [OCaml](https://github.com/querygraph/typesec/blob/v1.0.0/oxcaml/memory/visibility.ml)
memory filters. Our teaching version gives selection its own two-case
type and leaves the database out. For the larger design, see the
[TypeSec book](https://firstpair.org/read/typesec/), especially
[capabilities and secure values](https://firstpair.org/read/typesec/chapters/chapter-007.html#capabilities)
and [agent memory](https://firstpair.org/read/typesec/chapters/chapter-010.html#memory-is-a-resource).

## Write the function

Read `inductive` as “here are all the ways to construct one of these.”
For the two types below, that's an OCaml variant or a Rust enum.

```lean
inductive Selection where
  | scan
  | search

inductive Disclosure where
  | suppress
  | redact
  | reveal

def disclose (within : Bool) (how : Selection) : Disclosure :=
  if within then .reveal
  else match how with
    | .scan => .redact
    | .search => .suppress
```

`def` gives the function a name. Each pair of parentheses binds an
argument and states its type. The last `: Disclosure` gives the result
type, and `:=` starts the body. Lean knows which type is expected at
`.suppress`, so it lets us leave off `Disclosure`.

Application uses spaces. Read `disclose false .search` as the Rust call
`disclose(false, Search)`. Work it through once. The first argument sends
us to the `else`. The second picks the last arm. The result is
`Disclosure.suppress`.

## Write the first proof

```lean
theorem hiddenSearch : disclose false .search = .suppress := by rfl
```

Cover the last two words with your hand. Everything from the colon to
`:=` is a claim. The `=` expresses a proposition, something we can ask
Lean to prove. A Boolean comparison would compute another value for the
program to use.

In Lean a proposition is a type. A proof is a value of that type. This
makes the line look remarkably like a function definition. The name on
the left is `hiddenSearch`. Its type says exactly which equality we owe.
After `:=` comes the evidence.

`by` starts a sequence of proof instructions, called *tactics*. There's
only one here. `rfl` stands for reflexivity, the fact that any value
equals itself.

### Compute both sides

> **Dudley** — Hold on. I see a function call on the left and one word
> on the right. How did you get “itself”?
>
> **Me** — Which arm did you get when you ran the call by hand?
>
> **Dudley** — Suppress. Oh. You mean it does that part too.

Lean can use the computation rules of a definition when checking an
equality. Here is the missing line, with both sides written out.

```text
disclose false .search = Disclosure.suppress
   Disclosure.suppress = Disclosure.suppress
```

This is *definitional equality*. For these two expressions, computation
suffices. Soon we'll have to help Lean choose a branch.

The other three rows of the table take two lines.

```lean
theorem hiddenScan : disclose false .scan = .redact := by rfl

theorem readable (how : Selection) : disclose true how = .reveal := by rfl
```

`how` is a variable in `readable`. The claim holds **for every** value of
`Selection`. With `true` as the first argument the function returns
immediately. Lean can finish the proof without knowing `how`. That's why
we could cover both readable rows in a single line.

> **Dudley** — Four rows. I can test all four before the coffee gets
> here. Why pay for a proof?

For a single four-row function with one implementation, an exhaustive test
is a good deal. Keep it. Here we also want to name the promise, require it
at every build and use the same decision in two languages. And our next
function has infinitely many input pairs.

## The label on a summary

Suppose the agent combines two notes into a summary. TypeSec orders the
[privacy labels](https://github.com/querygraph/typesec/blob/v1.0.0/crates/typesec-memory/src/label.rs)
as `Public < Internal < Sensitive < Secret`. Give them ranks 0, 1, 2 and
3. A summary of notes at 1 and 3 needs rank 3. Anyone cleared for the
summary must be cleared for both sources. Taking the higher rank also
avoids excluding a reader who could already read both.

This operation is called a *join*. For labels in a single ordered chain
it's just maximum. If your labels also include independent compartments,
such as two different client accounts, a single number may lose information.

```lean
def joinLabel (a b : Nat) : Nat :=
  if a ≤ b then b else a
```

Read `≤` as “less than or equal to.” `(a b : Nat)` binds two natural
numbers. `Nat` starts at zero and has no largest value. Our host uses
four ranks. The Lean function works for any pair of naturals, so let's
prove something for all of them.

```lean
theorem keepsLeft (a b : Nat) : a ≤ joinLabel a b := by
  unfold joinLabel
  split
  · assumption
  · exact Nat.le_refl a
```

The statement says that adding a second note can never lower the first
note's privacy rank. Here's how to read the proof with pencil and paper.

1. `unfold joinLabel` replaces the call with its body. Our goal becomes
   `a ≤ (if a ≤ b then b else a)`.
2. `split` asks us to finish the job in each branch. A dot `·` starts
   work on one of the resulting goals.
3. In the first branch we know `a ≤ b` and need to prove `a ≤ b`.
   `assumption` finds precisely that fact among the things we know.
4. In the second branch the result is `a`, so we need `a ≤ a`.
   `Nat.le_refl` is the library proof that each natural number is at most
   itself. Apply it to `a`. The tactic `exact` hands that proof to Lean.

The assumption at step 3 came from entering a branch. We discharged that
case and proved the other one too. No caller of the function has to promise `a ≤ b`.

### A faster join

> **Dudley** — I've got a faster version. Return the first number.
> No comparison. Your theorem's happy. I mixed an Internal note with
> a Secret one and now the summary's Internal.
>
> **Me** — Which numbers did you use?
>
> **Dudley** — One and three. I wrote them down this time.

He's right. For that replacement `keepsLeft` would reduce to `a ≤ a`.
Even adding the corresponding lower bound for `b` leaves room to return
`a + b`. On inputs 1 and 3 we'd invent a rank 4. We owe an **exact**
answer for each branch.

```lean
theorem rightWins (a b : Nat) (h : a ≤ b) : joinLabel a b = b := by
  unfold joinLabel
  split
  · rfl
  · contradiction

theorem leftWins (a b : Nat) (h : ¬ a ≤ b) : joinLabel a b = a := by
  unfold joinLabel
  split
  · contradiction
  · rfl
```

Read `(h : a ≤ b)` as one more argument, this time a proof. The theorem
says *given evidence that a is at most b, the result equals b*. After
`split` the first goal is `b = b`. In the other branch we would have
both `h` and evidence that `a ≤ b` is false. The tactic `contradiction`
closes that impossible case. The symbol `¬` means “it is false that,”
so `leftWins` has the opposite hypothesis. It handles the remaining
inputs. Ties go to `rightWins`.

Notice the difference between using `rightWins` and calling `joinLabel`.
Only the theorem takes `h`. Neither host has to construct a proof before
it can combine two notes.

## Make the laws part of the build

A Lean file can grow hundreds of theorems. How does the next maintainer
know which ones the application relies on? We put their names in
[`module.json`](examples/recall/module.json) beside the definitions.

```json
{
  "version": 1,
  "source": "Recall.lean",
  "toolchain": "leanprover/lean4:v4.36.0",
  "exports": ["disclose", "joinLabel"],
  "proofs": ["hiddenSearch", "hiddenScan", "readable",
             "keepsLeft", "rightWins", "leftWins"],
  "intBounds": [],
  "policy": {"noAxioms": true, "allow": []},
  "machineNatMax": null
}
```

`exports` gives us two callable functions. `proofs` makes the six
theorems required dependencies of the build. The empty `intBounds` and
`null` limit leave our naturals at arbitrary precision. An *axiom* is
a declaration accepted without a proof. This request forbids axioms.
That's different from a local hypothesis like `h`, which appears in the
type of a theorem for anyone to inspect.

Here is what happens when we ask Vermod to build both libraries.

1. **LeanOx** reads the source and fills in details such as the type of
   `.suppress`. This step is called *elaboration*. Even tactics end up
   producing ordinary proof terms. A *kernel* checks those terms against
   their claimed types. LeanOx also generates the OCaml library for OxCaml.
2. **slean**, a second kernel written in Rust, checks the same elaborated
   declarations. Sharing the elaboration keeps the two checks about the
   same program. It also means a misunderstanding in the shared frontend
   can affect both.
3. **Vermod** checks the required theorem names, looks for each export in
   the statements or definitions they refer to, and audits assumptions.
   It generates the Rust library and records the inputs, statements and
   artifacts in `report.json`. Both kernels can check a weak statement
   perfectly well. Remember Dudley's faster join.

The OCaml interface goes in `verified.mli` and its implementation in
`verified.ml`. The Rust module goes in `verified.rs`.
The two clients can call ordinary functions without running a theorem
prover for every note.

## The search for one result

The bakery has two notes matching “pistachio,” in this order.

| ID | Within clearance? | Decision in a search |
| --- | --- | --- |
| A | No | Suppress |
| B | Yes | Reveal |

Ask for **one** result. Predict what these two pipelines return.

```text
take 1  →  remove suppressed records
remove suppressed records  →  take 1
```

The first takes A, removes it, and returns nothing. The second removes A
and returns B. An important control experiment is to remove A from the
input *before either pipeline runs*. Now both return B.

> **Dudley** — So it's the empty answer that gives me a clue this time.
> I can put in B myself. I know it matches. Where'd it go?

A hidden match consumed the only slot. Even if we get every individual
decision right, the caller can observe the effect of that match through
the limit. Both versions of TypeSec's memory filter apply suppression
before the result limit. We'll implement the special case of one result
with `find_map`.

### OCaml

Here is the entire interface generated for the example.

```ocaml
type lean_selection = Scan | Search
type lean_disclosure = Suppress | Redact | Reveal
val lean_disclose : bool -> lean_selection -> lean_disclosure
val lean_joinLabel : Z.t -> Z.t -> Z.t
```

The file `verified.ml` supplies a module called `Verified`. We compile
this OCaml [client](examples/recall/client.ml) with OxCaml. Each pair
contains an ID and the result of the clearance check.

```ocaml
open Verified

let first_match rows =
  List.find_map (fun (id, within) ->
    match lean_disclose within Search with
    | Reveal -> Some id
    | Suppress -> None
    | Redact -> failwith "unexpected stub in a search"
  ) rows
```

`None` means keep scanning. `Some id` stops the search. The generated
type permits all three constructors. Our theorems tell us `Redact` is
impossible here, and the example makes an unexpected stub a loud failure.

### Rust

In the [Rust client](examples/recall/client.rs), `verified.rs` sits beside
the caller. Here is the same walk over a borrowed slice.

```rust
pub mod verified;
use verified::{Disclosure::*, Selection::*, disclose, join_label};

fn first_match<'a>(rows: &[(&'a str, bool)]) -> Option<&'a str> {
    rows.iter()
        .find_map(|&(id, within)| match disclose(within, Search) {
            Reveal => Some(id),
            Suppress => None,
            Redact => panic!("unexpected stub in a search"),
        })
}
```

`'a` ties the returned ID to the borrowed strings in the input. No string
is copied. The `&` in the closure pattern takes apart a reference to a pair.
The rest is the same `Some` or `None` decision.

For the summary, OCaml calls `lean_joinLabel (Z.of_int 1) (Z.of_int 3)`.
Rust calls `join_label(1u32.into(), 3u32.into())`. Both get 3. OCaml uses
Zarith's `Z.t` and the generated boundary rejects negatives. Rust uses
`vermod::Nat`, an unsigned big integer. The checked laws are about natural
numbers. Mapping `Secret` to the right number is still our job.

## Run the experiment

In a Vermod checkout with the [build prerequisites](README.md#build-and-try-it)
including Lean 4.36.0, run these commands from the repository root.
The first obtains the pinned LeanOx checkout and builds the tools.

```sh
make bootstrap LEANOX=.deps/leanox
make intro LEANOX=.deps/leanox
```

With the pinned LeanOx checkout already at `../leanox`, `make intro`
alone suffices. The target checks the file with upstream Lean, runs
both Vermod backends, compiles the two clients and runs two experiments
on temporary copies. Both clients assert all four disclosure cases, all
16 pairs of TypeSec ranks and three small searches. Look for these lines.

```text
ocaml: first match = B, joined rank = 3
rust: first match = B, joined rank = 3
Vermod rejected the changed decision at hiddenSearch.
The same change passed after removing the law and its requirement.
```

To see just the generation step after the build, run

```sh
target/debug/vermod build examples/recall/module.json \
  --root examples/recall --backend both --out _build/recall
cat _build/recall/verified.mli
```

Open `_build/recall/report.json`. Find `hiddenSearch` under `statements`
and the empty `assumptions` list. The report records what was checked.
The readable statement lives in `Recall.lean`.

### Break the program

Change the `.search` arm to return `.redact`. Leave the theorems alone.
Upstream Lean reports that `rfl` failed. Vermod stops at `hiddenSearch`.
Reduce the two sides yourself and you get `Disclosure.redact` on the left
and `Disclosure.suppress` on the right. No amount of unfolding will make
those constructors equal.

Try the generation command above after the edit. A failed build can
leave the previous successful output on disk. Treat the command's exit
status as authoritative. Loading an old file after a failed check would
run yesterday's decision.

### Break the contract

> **Dudley** — What if I cross out the line that objected?

Delete the theorem. Its name is still required in `module.json`, so
Vermod refuses to build. Remove the name too, and the buggy decision passes.
`hiddenScan` and `readable` still mention `disclose`. Neither says
anything about a hidden search. The [experiment](tests/intro.py) tests
that last outcome explicitly. Our client assertions would still object.

When reviewing a change, read the statements and the list of required
laws before reading the proof scripts. A theorem can keep its name while
its author quietly weakens the claim.

### Break only the caller

Restore the original Lean file and request. In the Rust client, insert
`.take(1)` between `.iter()` and `.find_map(...)`. Or in the OCaml client,
pass just the first row to `List.find_map`. Run the introduction again.
The proofs pass. The assertion for A followed by B fails. Restore the
caller before moving on.

If several applications keep getting the order wrong, give filtering
and limiting a single home. Here’s a law to try. Inserting a suppressed
row anywhere in a fixed ordered input leaves the returned IDs unchanged
for every limit. Keep that question in mind when Dudley hires a second
clerk. Ranking, storage and timing will still deserve their own review.

## TypeSec 1.0.0 Spinoza

> **Dudley** — That little function of yours took a list of pairs. I
> don't have a list of pairs. I've got a search box and
> somebody else's memory vault. Where do the pairs come from?

Let's follow a real read through [TypeSec 1.0.0, **Spinoza**](https://github.com/querygraph/typesec/releases/tag/v1.0.0).
The [TypeSec book](https://firstpair.org/read/typesec/) calls the memory
system *Marciana*. We'll try two of its interfaces. First we'll use
[typed capabilities](https://firstpair.org/read/typesec/chapters/chapter-010.html#memory-is-a-resource)
to read a vault directly. Then we'll submit the
[agent's tool calls](https://firstpair.org/read/typesec/chapters/chapter-010.html#the-guarded-agent-surface)
from Rust, OCaml and Python.

The [worked examples](examples/spinoza/README.md) import the released
packages from crates.io, opam and the Python source distribution. Run
`make spinoza` after the [one-time setup](examples/spinoza/README.md#run-it).
Everything happens in memory. No account, model or running server is needed.

### Which decisions did Spinoza prove?

The release includes two Lean modules for memory. We check the
[same files](examples/spinoza/proofs) here. `Labels` supplies the
comparison that our teaching example took as an input.

```lean
def withinLimit (level ceiling : Nat) : Bool :=
  if level ≤ ceiling then true else false
```

`Visibility` first checks eligibility. It asks five
questions in order. Is the note in this space? Does it pass quarantine? Is it valid
at the requested time? Has it expired? Is this purpose allowed? The first
failure determines the reason. Notice the direction of the fourth question.

```lean
theorem pastRetention (p : Bool) :
    checkRecord true true true true p = Verdict.expired := by rfl
```

Read the fourth `true` as “expired.” By the time we get there, `p` can
be anything. A permitted purpose cannot rescue an expired note. The proof
works for the same reason `readable` did.

For an eligible record, Spinoza encodes our `Scan` as `report = true`
and `Search` as `report = false`.

```lean
def disclose (within report : Bool) : Disclosure :=
  if within then .reveal else if report then .redact else .suppress
```

Now we can build one of Dudley's pairs. A has label `Internal` (rank 1).
The reader asks for `Public` (rank 0). Since `withinLimit 1 0` returns
`false`, the pair is `(A, false)`. A search uses `disclose false false`,
so we skip A. What happens to the next record?

## The one-slot test in a real vault

Our [policy](examples/spinoza/policy.yaml) gives `agent:keeper` read,
write and delete permissions under `memory/**`. It gives `agent:reader`
read permission under `memory/user:alice/**`. Use Alice's profile space
and request the two capabilities in [Rust](examples/spinoza/src/main.rs).

```rust
let space = MemorySpace::new("user:alice", "profile");
let write: Capability<CanWrite, MemorySpace> =
    mint_capability(engine, "agent:keeper", &space).unwrap();
let read: Capability<CanRead, MemorySpace> =
    mint_capability(engine, "agent:reader", &space).unwrap();
```

In [OCaml](examples/spinoza/client.ml) a small helper supplies the same
engine and space to `Capability.mint`. Read `Perm.read Vault.cap` as
“a vault capability indexed by read permission.”

```ocaml
let write : Perm.write Vault.cap = mint Perm.write "agent:keeper" in
let read : Perm.read Vault.cap = mint Perm.read "agent:reader" in
```

The keeper saves “B: pistachio” at `Public`, then “A: pistachio” at
`Internal`. We use the write capability for both calls. The in-memory
store returns recent records first. We check the order by searching at
`Internal` and seeing A, then B. Now repeat the search at `Public`.

```rust
query.limit = Some(1);
let result = vault.recall::<Public>(&space, &read, query, &ctx).unwrap();
```

```ocaml
let query = { query with limit = Some 1 } in
let result = unwrap (Vault.recall vault space read query ctx Label.public) in
```

In Rust, `::<Public>` supplies a type argument. In OCaml, `Label.public`
is a value whose type carries the clearance. Pass `write` in place of
`read` and either compiler will object. Pass the right capability and
both vaults return **B alone**, with no redacted stub for A. The clients
check the actual record IDs.

> **Dudley** — I see two decisions hiding in that one line. Am I allowed
> in Alice's drawer? And once I'm in, which notes can I see?

Exactly. The role policy answers the first. The clearance and the mode
of selection help answer the second. In a deployed service the host must
bind the subject to an authenticated identity and set the maximum
clearance. This exercise supplies the identities itself.

## Espresso in three languages

Now use the book's agent interface. Each client gets a fresh vault.
The reader tries to write and is denied. The keeper remembers “Alice
prefers espresso.” A tool write like this starts at `Internal`.
The reader can ask about Alice, but a request for Bob's profile fails
even before we get to disclosure.

The runner sends the same requests to each client. The Rust and OCaml
clients turn each request into a tool call. The router looks up the
operation, obtains the corresponding capability and calls the vault.
Here is the Rust call.

```rust
router.handle(subject, &call, &ctx)
```

OCaml names the subject argument and supplies an empty request context.

```ocaml
Memory.Router.handle router ~subject call Policy.empty_context
```

Spinoza's Python package offers the same operations as methods. Try
this from the repository root using `_build/spinoza/venv/bin/python`
after the build.

```python
import json
from typesec import MemoryGate

gate = MemoryGate.from_file("examples/spinoza/policy.yaml")
space = "memory/user:alice/profile"
note = gate.remember("agent:keeper", space,
                     "Alice prefers espresso", kind="profile")

def read(ceiling, word=None):
    reply = gate.recall("agent:reader", space,
                        query=word, clearance=ceiling)
    return json.loads(reply)

assert read("internal", "espresso")["hits"][0]["id"] == note
assert read("public")["redacted"] == [{"id": note, "label": "internal"}]
assert read("public", "espresso") == read("public", "latte") == {
    "hits": [], "redacted": []
}
```

`MemoryGate` loads the native OxCaml runtime through Python's `ctypes`.
Its `recall` method returns a JSON string. The assertions inspect the
decoded reply. This API lets us exercise the policy and disclosure cases.
The one-slot test uses the typed vaults because this version of
`MemoryGate.recall` has no limit argument.

## What three matching answers tell us

Keep the role, note and space fixed. Change only the requested clearance
and the query. Here are the observations from all three clients.

| Ceiling | Query | Hits | Redacted |
| --- | --- | --- | --- |
| Internal | No filter | Alice prefers espresso | None |
| Public | No filter | None | ID and label |
| Internal | espresso | Alice prefers espresso | None |
| Public | espresso | None | None |
| Public | latte | None | None |

In the fourth row the hidden record matches. In the fifth it doesn't.
The public caller sees the same empty reply. The internal search is a
positive control. It catches an implementation that simply disables
search and returns nothing every time.

> **Dudley** — If Python's phoning the same fellow as OCaml, do I
> really get three votes?
>
> **Me** — You get a test of the phone. Pass `query` and `clearance`
> in the wrong order and the Python call can disagree even though
> the OCaml code is perfectly sound.

Here's how the [runner](examples/spinoza/check.py) connects the parts.

1. It checks both generated libraries against 16 ordered label pairs,
   32 combinations of eligibility facts and four disclosure cases. For
   every label pair the clients also call their installed TypeSec
   library's comparison and join.
2. It runs the one-slot test on the two installed typed vaults. The Lean
   theorem about a single decision leaves pagination to the host.
3. It uses the checked comparison and disclosure results to predict the
   shape of the tool replies. The three clients receive only the requests.
   Each vault generates its own ID. The runner compares complete replies
   against the expected fields, using the ID from that vault's write.

Spinoza's [release process](https://github.com/querygraph/typesec/blob/v1.0.0/docs/formal-verification.md#verified-modules-for-memory)
turns the finite decision tables into exhaustive matches in Rust and
OCaml. Rebuilding the contracts here gives us a way to check the public
APIs against the source laws. An error in the shared policy, the facts
fed into the decision, or the translation could still matter. Equal
JSON replies also leave timing and other observable effects open.

## The next change request

Dudley has turned over the napkin. On the back he's written
**“Show me notes similar to this one.”**

> **Dudley** — My replacement starts Monday. She adds this button.
> Does she need to learn how to prove things? And which of these four
> files is she supposed to edit?

Start with the question that decided the first example. Did the contents
help select the candidates? Yes. A similarity lookup belongs to `Search`.
Use the existing decision. Test the new route with a hidden match ahead
of a visible one and limit one. Check where the index truncates its
results. A caller can't recover B if the index has already thrown it away.

Now imagine a genuine policy change. The bakery decides that even scans
must hide the existence of secret notes. Ask whether this applies to
*every* note above the ceiling. Our function sees only `within`. It
can't distinguish `Secret` from `Sensitive` when both are above the
ceiling. That question determines whether we need a new input.

If the rule applies to every above-ceiling note, change the `hiddenScan`
statement first. See it fail. Change the function, recheck the proof and
update the two host expectations. Review the new report and the call
sites. If the new rule singles out `Secret`, first design a type that
can represent the distinction. Keep the generated files out of the
editing loop.

That's a practical division of the maintenance work.

| When this changes | What to review |
| --- | --- |
| A policy decision | The Lean statement, its proof, the required names and the expected examples |
| A query route or clearance mapping | The host inputs, including which operation counts as a search |
| A new label | The rank mapping, ordering assumptions and both clients' test domains |
| The compiler or generator | The pinned versions, reports, generated interfaces and results from both hosts |

> **Dudley** — So if I forget everything by Monday?
>
> **Me** — You'll have the law, the example that breaks it, and the
> build that runs them.
>
> **Dudley** — Leave me the example with the empty answer. That's the
> one I'd have shipped.

## The first clerk to finish

> **Dudley** — We’ve hired a second clerk. C is just beside the till.
> B is on the top shelf. C will get here first.
>
> **Me** — Which one comes first in the search?
>
> **Dudley** — B. Oh, I’ve done it again.

Keep the hidden match A and the visible match B. Add another visible
match C, ranked *after* B. If the first clerk to finish gets the slot,
the same question can return B on Monday and C on Tuesday. Both
decisions to reveal are perfectly legal. The order has changed.

| Position | Row | Search decision | Finished |
| --- | --- | --- | --- |
| 0 | A | Suppress | Second |
| 1 | B | Reveal | Last |
| 2 | C | Reveal | First |

Dudley needs two promises. Each clerk must follow the disclosure rule.
The answer must come from the earliest *visible position*. We can give
each clerk a numbered envelope. Put the individual decisions in their
own envelopes, then open them in number order. Nobody has to race for
the slot.

### Two proofs meet in OCaml

[Vox](https://github.com/querygraph/vox) checks parallel programs written
in OxCaml. Its library, Aurox, supplies an initializer for immutable
arrays. Let Vermod supply the decision inside each envelope. Here’s the
[caller](examples/recall/ordered_recall.ml) we can compile today.

```ocaml
open Verified
module P = Aurox.Parallel

let decide (id, within) =
  match lean_disclose within Search with
  | Reveal -> Some id
  | Suppress -> None
  | Redact -> failwith "unexpected stub in a search"

let first_match ?pool ~jobs ~grain rows =
  let at i = decide (Iarray.get rows i) in
  let answers = P.init ?pool ~jobs ~grain (Iarray.length rows) at in
  Iarray.find_map Fun.id answers
```

An `iarray` is an immutable array. Position zero holds `None`, position
one holds `Some "B"` and position two holds `Some "C"`. The identity
function `Fun.id` passes each answer to `find_map` as it stands.
The first `Some` wins. Turn over the sheet with the finishing times.
You can solve the problem without it.

### What did we verify?

| Question | Vermod’s Lean path | Vox |
| --- | --- | --- |
| What do I write first? | A Lean function and laws about its result | An OxCaml implementation and its contract |
| How does the code get to the client? | Generate Rust or OCaml from checked declarations | Link the ordinary native OxCaml library |
| What does the checker see? | The Lean declarations and required proofs | A model extracted from the typed native build |
| Which claim matters here? | A hidden search match is suppressed | The initializer returns results in index order |

Vermod checks our required Lean laws and generates `lean_disclose`.
Vox checks the scheduler model with both AnTT kernels. Lean also
checks the arithmetic that divides the work. Both systems rely on
translations. The caller above still needs review. In particular, the
scheduler proof assumes the callback terminates and gives a deterministic
answer without visible side effects. A clerk who reports every hidden
row to a public log has broken that promise.

> **Dudley** — I’ll take the first envelope before I open it.
>
> **Me** — That’s A. And you still owe me B.

Try changing the last line to `Iarray.get answers 0`. Both component
proofs still hold. The test fails because you’ve applied the limit
before suppression. There’s a cost as well. This client evaluates
*every* row, even when the first one is visible. For a cheap test and
one answer, a sequential scan may be faster. We chose this example
because the order is easy to see.

### Try both schedules

Use the same OxCaml switch as before. From the Vermod checkout, with
[Vox 0.3.0 alongside it](https://github.com/querygraph/vox/tree/v0.3.0),
run the following after the earlier bootstrap.

```sh
make -C ../vox vox-install
make intro-vox LEANOX=.deps/leanox
```

The extra target links the generated OCaml module with the installed
`aurox` package. The final two lines should read

```text
first match = B, without A = B, 2295 pooled checks
18432 visible prefixes
```

The cases with and without A run with fresh workers. A separate build
tests the broken caller in a temporary directory. The harness also tries
every visibility pattern on zero through seven rows, with three worker
counts and three grain sizes, reusing one pool. That’s 255 patterns
times nine. The independent reference picks the first row within
clearance. You can [replay the library proofs](https://firstpair.org/read/vox/)
separately. Running this example needs no prover in the executable.

### What if Dudley asks for two?

> **Dudley** — I’ll have B and C. Shall I open the first two envelopes?
>
> **Me** — Count the answers you can give me. How many envelopes do
> you have to open?

All three. The rule that counts visible answers belongs beside the
rule that keeps the envelopes in order. Here is the second caller in
the same test. We keep the decision we wrote before.

```ocaml
let matches ?pool ~jobs ~grain ~limit rows =
  Aurox.Ordered.filter_map ?pool ~jobs ~grain ~limit decide rows
```

This time Aurox owns the loop that counts the answers. The
[Vox proof](https://github.com/querygraph/vox/blob/v0.3.0/vox/proofs/Selection.antt)
called `search_hidden` gives us the stronger law we wanted. Insert
any number of suppressed decisions. If every original decision
keeps its value and relative order, the returned IDs stay the same
for *every* limit. The test tries limits from zero to one more than
the row count, which accounts for the second line of output.

See what the theorem asks us to supply. Each decision must give a
result. Vermod’s law for `Search` rules out the `Redact` branch.
For our little caller we still rely on faithful code generation
and the caller passing the right clearance.

Try handing the library only the first two matches. You get B alone.
The second broken caller in the test makes that mistake with a limit
of one. A library cannot return a row the index never sent it.

### Would we catch a wrong stamp?

> **Dudley** — Suppose I stamp A *redacted*. I throw it away anyway.
> You still get B. How will you catch me?

That’s exactly the problem in the [TypeSec caller](https://github.com/querygraph/vox/blob/v0.3.0/examples/typesec/recall.ml).
Look at the last step of its decision.

```ocaml
match Verified.disclosure within false with
| Reveal -> Some r.id
| Suppress | Redact -> None
```

For a search we pass `false` to say we may not report that a hidden
match exists. A redacted stub would give the game away. The caller
discards both stamps, so even a perfect test of the returned IDs
would miss Dudley’s swap.

Here Vermod starts with the law in Lean. Vox starts a second check
at the [OCaml module generated for TypeSec](https://github.com/querygraph/typesec/blob/6ba64579cceea250aad82f185971285736a59887/oxcaml/memory/verified.ml).
It reads the typed matches from the native build. AnTT checks all
16 pairs of labels, 32 combinations of eligibility facts and four
disclosure decisions. One equation requires `Suppress` for
`false, false`. That’s where we catch the stamp.

Try it from the Vermod checkout after installing Vox. The pipe
sends an edited copy to the checker. The file on disk stays intact.

```sh
cd ../vox
export PATH="$PWD/aurox:$PATH"
file=examples/typesec/verified.ml
sed 's/false, false -> Suppress/false, false -> Redact/' "$file" |
  vox diagnose "$file" --stdin
```

Expect `V103` and the two inputs. Now ask what the table buys
the caller. In the same directory, run

```sh
vox explain decision_iff
vox explain recall_hidden
```

The first claim tells us exactly when a row produces an ID. It
must belong to the space, be free of quarantine, be valid and
unexpired, serve an allowed purpose and fit the reader’s clearance.
The second lets us insert rows that fail those tests anywhere in
the ranking. Every visible prefix stays the same, even if B occurs
twice. Try replacing the first B with another A. That’s a deletion
of a visible row, and the claim no longer applies.

[Replay the AnTT proofs](https://firstpair.org/read/vox/)
with `make vox-recall JOBS=8` and the Vox proof tools. The two
checks meet at the generated OCaml. Vox checks its own model of
that code. It doesn’t import Vermod’s Lean proof. We still depend
on the translation, the truth of the facts and the order supplied
by the index. Neither argument settles what a stopwatch could reveal.

## One rule in two programs

> **Dudley** — Our clerk has put a note in quarantine. I can still
> read it if the ink is dry, can’t I?
>
> **Me** — It belongs to the right customer, the ink is dry, it hasn’t
> expired and the purpose is allowed. Which box didn’t you tick?
>
> **Dudley** — The one that says I may open the envelope.

Call the five answers `inside`, `unrestricted`, `valid`, `expired`
and `allowed`. Dudley has supplied `true, false, true, false, true`.
The answer must be `Quarantined`. That one row gives us a useful
way to compare Vermod’s two pairs of tools.

| Question | slean and LeanOx | Rattle and Vox |
| --- | --- | --- |
| What do we write? | A function and its laws in Lean | A Rattle function, an OxCaml caller and a shared rule in AnTT |
| Where does Rust enter? | slean checks the Lean export. Vermod generates Rust. | Rattle proves a contract on a Rust dialect. A closed program checks the emitted answers. |
| Where does OxCaml enter? | LeanOx checks declarations and the bridge produces OCaml. | Vox reads the typed matches and the caller’s actual arguments and branches. |
| What meets at the boundary? | Generated modules observed on the same inputs | Two checks against the same AnTT definitions and the same finite observations |

The first pair supports the general requests we used earlier. The
second currently supports the three [TypeSec memory decisions](antt/memory/).
Both can produce the exact Rust and OxCaml tables that TypeSec ships.
No Lean process runs when we choose the second pair alone.

### Read a promise in Rattle

Here is the part of [the Rattle implementation](antt/memory/src/lib.rt)
that gets Dudley into trouble.

```rust
    if !inside { return Verdict::Outside; }
    if !unrestricted { return Verdict::Quarantined; }
    if !valid { return Verdict::Invalid; }
    if expired { return Verdict::Expired; }
    if !allowed { return Verdict::Denied; }
    Verdict::Visible
```

`#[total]` asks Rattle to check termination and absence of panics.
The `ensures` clause additionally promises that the answer equals
`specs.refuseBy` applied to six possible outcomes and those five
facts. [The proof file](antt/memory/proofs/Lib.antt) selects a tactic
to discharge the cases. Removing the quarantine check would leave
ordinary Rust with a perfectly good value of type `Verdict`.
Rattle would still ask how that value could equal `Quarantined`.

Read the smaller [disclosure rule](antt/memory/specs/Lib.antt)
before we return to the search.

```antt
abbrev pub discloseBy : {A : Type 0} → A → A → A → Bool → Bool → A
discloseBy argSuppress argRedact argReveal argFits argReport =
  cond argFits argReveal (cond argReport argRedact argSuppress)
```

`A` stands for the type of a stamp. Supply the three stamps in a
particular order. When the record fits, the answer is the third
stamp. Otherwise the reporting flag chooses the second or the
first. This arrangement lets us use Rattle’s own constructors on
one side and Vox’s names for OxCaml constructors on the other.
We have one rule whose users can spell their answers differently.

### What stops a faulty generator?

Sixteen pairs of labels, thirty-two rows of five bits and four
disclosure rows make fifty-two observations. Vermod takes the bodies
that also compile as ordinary Rust and proposes a table of answers.
Now imagine a bug in the code that prints the table.

> **Dudley** — You ask the clerk to read his own handwriting?
>
> **Me** — We ask Rattle to prove a new program that calls the
> original functions. Look what happens if the clerk copied one
> stamp wrongly.

The generated program tries all fifty-two calls. Here is its
forty-ninth case.

```rust
    match disclosure(false, false) {
        Disclosure::Suppress => (),
        _ => return 49,
    }
```

Each other mismatch returns its own positive number. After the
last case the program returns zero. Its contract requires that it
**always returns zero**. If the table proposed `Redact` on this
line, the compiler would need to prove that returning 49 satisfies
that contract. The failed proof belongs to `main`. The proof of the
unchanged disclosure function still succeeds.

Rattle checks the library, proves this closed client and produces an
executable. Vermod runs it, compiles the generated Rust and OxCaml
modules and compares their observations. The label function
in Rattle accepts a byte. The application uses just four ranks,
Public through Secret. The finite comparison covers those four ranks.

### What does Vox add?

The shared [application law](antt/memory/Law.antt) reads as follows.

```antt
law :
  ((x y : Clearance) → labelsTable x y ≡ labelsBy (within x y) x y) ×
  ((i u v e a : Bool) → verdictTable i u v e a ≡
    refuseBy tsOutside tsQuarantined tsInvalid tsExpired tsDenied tsVisible i u v e a) ×
  ((fits report : Bool) → disclosureTable fits report ≡
    discloseBy tsSuppress tsRedact tsReveal fits report)
law = (labels_ok, verdict_ok, disclosure_ok)
```

Look at the last equality. Left of `≡` we have the table Vox read
from the native OxCaml build. Right of it we have the rule we read
earlier. `disclosure_ok` supplies the proof. Each side computes
the same result on every input. The two preceding equalities do
the same job for label comparison and the first reason for refusal.

Even a perfect table could receive the wrong arguments. Imagine
the caller passes `true` for reporting when the search requires
`false`. The table faithfully produces a redaction at public
clearance for an internal record. Both refusals map to no ID.
Looking only at the final list would miss the mistake.

Vox 0.3.0 interprets the field projections, arguments, constructor
groups and return branches it found in the typed caller. The
`projected_reason` and `projected_action` theorems check the reason
and the disclosure separately. `source_decision` relates the match
to the optional ID. `source_hidden` then covers parallel search.
Given truthful facts, a fixed relative order for the existing rows
and total decisions, inserting invisible matches preserves every
visible prefix. Logs, elapsed time and an index that changes the
order of visible records need their own arguments.

### Run all three experiments

Start at the Vermod root with [the Rattle and Vox tools](antt/README.md)
configured. The existing Rattle compiler is enough. Its first Bazel
run may spend time checking the upstream library. A deployed TypeSec
client needs neither Bazel nor either prover.

```sh
make antt-test RECALL=../typesec/oxcaml/vox/recall.ml
wc -l _build/antt/observations.txt
cat _build/antt/check_rows.rt
```

Find the row that returns 49. Read the final law in
`_build/antt/Lib.antt`. The report records 81 recall claims plus
that law. The test then refuses the wrong Rattle return, the wrong
stamp in the closed client and the wrong argument in OxCaml. A
missing compiler cannot satisfy any of these tests. Each failure
must name the intended problem.

In [TypeSec](https://github.com/querygraph/typesec), try the two
proof routes on the same files. The second command uses the release
pins selected by TypeSec, so keep the AnTT environment from above.

```sh
cd ../typesec
python3 scripts/verify_modules.py --pair both
cd oxcaml
TYPESEC_VOX=1 dune exec examples/vox_memory/vox_memory.exe
```

The public listing has a redacted stub. The first public text
match is B before and after inserting A. The first internal text
match is A. The agent builds a vault with `Typesec_vox.create_vault`.
The vault checks the capability and the policy before it queries the
store. Vox receives immutable metadata and selects IDs. The vault
looks up each occurrence in the same ranking and checks its eligibility
and label again before releasing the contents. A repeated ID needs a
second visible occurrence. The example compares the entire reply with
a second vault that runs the selection sequentially.

> **Dudley** — Could the clerk quietly throw B away before either
> program sees it?
>
> **Me** — Yes. We’ve checked what happens to the ranking we’re
> given. We still owe you a test of the index.

## Where to go next

- **Read more Lean.** In the [Dudley edition](https://firstpair.org/read/fpilfp/2d/),
  start with [the core language](https://firstpair.org/read/fpilfp/2d/chapters/chapter-004.html#chapter-02),
  then [propositions as types](https://firstpair.org/read/fpilfp/2d/chapters/chapter-006.html#propositions-are-types)
  and [tactics and proofs](https://firstpair.org/read/fpilfp/2d/chapters/chapter-011.html#chapter-09).
  Lean's own [*Theorem Proving in Lean 4*](https://lean-lang.org/theorem_proving_in_lean4/Propositions-and-Proofs/)
  develops the logic behind those steps.
- **Trace the real application.** Follow [TypeSec's memory chapter](https://firstpair.org/read/typesec/chapters/chapter-010.html#labels-travel-with-content)
  into [`recall_at`](https://github.com/querygraph/typesec/blob/v1.0.0/crates/typesec-memory/src/vault.rs#L370-L405).
  Find the lines that choose a disclosure mode and clear the store's limit.
- **Try your own module.** The [consumer guide](USAGE.md) covers Cargo,
  OCaml and comparing reports. The [design](shared/vermod/DESIGN.md)
  describes the checks and their limits. The kernels check Lean proofs.
  We still rely on the translation, runtime operations, data conversions
  and the host to give those proofs their intended meaning in a running program.

---

Dudley joins us from Alexy Khrabrov's
[*Functional Programming in Lean for Functional Programmers*, edition 2D](https://github.com/firstpair/fpilfp),
adapted from David Thrane Christiansen's *Functional Programming in Lean*
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The conversations here are new.
