# The secret in an empty search result

![A red bull leaps beneath the aurora between a desert and a glacier.](../../../cover/vermod-headboard.png)

Dudley wants to know whether the bakery is putting pistachios in the new cake. In the bakery's notebook, he can read the shopping lists. The recipes are private.

He types *pistachio* into the search box.

> One match. You don't have permission to read it.

“Thank you,” says Dudley.

I thought I had a good opening for a little book about writing a decision once in Lean and using it from OCaml and Rust. Then Dudley found a way to learn the same secret from a search that returns nothing at all.

## Where did my shopping list go?

Rewind to yesterday. Dudley writes “buy pistachios” on shopping list B. He searches for *pistachio* and sees his list. This morning the baker adds private recipe A. Nothing else has changed. Dudley runs the same search, asking for just the first result. The store returns the newest matches first, and this time the application hides private matches altogether.

If the new recipe mentions pistachios, the store finds the private recipe A, followed by his shopping list B. The application asks the store for one match, sees A, checks the permissions, and drops it. The screen is blank.

If the recipe doesn't mention pistachios, the first match is B. Up comes the shopping list.

Dudley has made himself a little measuring instrument. If yesterday’s list included almonds and walnuts too, he can try those next. Every single permission check can return the right answer.

Try moving the limit. Walk down the matches until you find one you can show. Now Dudley gets his shopping list in both cases.

## A proof you can read over coffee

In [Verified Modules in Lean, OCaml, and Rust](https://firstpair.org/read/vermod/), we make a distinction between listing notes and searching their contents. In our example the bakery lets you see a stub for a private note when you list the notebook. If the note appeared because its contents matched your guess, even the stub gives too much away.

Here is a complete theorem from our [first module](https://github.com/querygraph/vermod/blob/main/examples/recall/Recall.lean).

```lean
theorem hiddenSearch : disclose false .search = .suppress := by rfl
```

Read `false` as “above my clearance.” The middle of the line is the promise. On the left of the equals sign, run the function with these arguments. On the right, write the answer you require. Lean can compute the left side until the two sides are identical. That's what makes the tiny proof at the end work.

> **Dudley** — I could have tested that in less time than it took you to tell me.

So we test it. Then we break it twice.

First we change the function to return a stub. The build stops at `hiddenSearch`. Then we remove that theorem and take its name out of the list of required proofs. The build passes. A reviewer looking only at the green check would miss the entire change of policy.

That's why I want to see the list of promises in a code review. I'd also like the test with the shopping list. The theorem says what happens to A. It says nothing about whether the store sends us B.

## The working vault

[TypeSec](https://firstpair.org/read/typesec/) gives AI agents controlled access to tools and memory. Its 1.0.0 release, Spinoza, ships the memory rules we study in the book. With [Vermod](https://github.com/querygraph/vermod), we can take the Lean source for those rules, check the proofs, and generate code for both languages.

[LeanOx](https://github.com/querygraph/leanox) turns the Lean source into terms and checks them. A second kernel, [slean](https://github.com/vjeux/slean) by [@vjeux](https://github.com/vjeux), checks those same terms in Rust. Both programs work from the same definition of what to do with a hidden match. Each still has to put the limit in the right place.

The [worked example](https://github.com/querygraph/vermod/tree/main/examples/spinoza) puts A and B into two actual TypeSec vaults. A reader with enough clearance sees A followed by B. A public search with a limit of one returns B in both Rust and OCaml.

For Python we use Spinoza's `MemoryGate`. A keeper saves “Alice prefers espresso.” At public clearance, listing the notes shows a stub. Searching for *espresso* gives exactly the same empty reply as searching for *latte*. We check both searches again against the other clients. Python calls the OCaml runtime, so this also tests what crosses the language boundary.

The book assumes you know how to map and fold. You can meet Lean on the first page of code. Dudley, on loan from [Functional Programming in Lean for Functional Programmers](https://firstpair.org/read/fpilfp/2d/), stays for the maintenance questions.

[Read the book on First Pair](https://firstpair.org/books/vermod/), download the [EPUB](https://firstpair.org/vermod/epub/) or [PDF](https://firstpair.org/vermod/pdf/), or [run the experiment](https://github.com/querygraph/vermod/blob/main/INTRODUCTION.md#run-the-experiment).

Try one edit in the [Rust client](https://github.com/querygraph/vermod/blob/main/examples/recall/client.rs). Put `.take(1)` between `.iter()` and `.find_map(...)`. Run `make intro` again. The proof still checks. Where did the shopping list go?
