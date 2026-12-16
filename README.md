# Vermod

Write a pure component and its laws once in Lean. Check them with each
backend, then call the resulting typed libraries from OCaml or Rust.

Start with the [design](shared/vermod/DESIGN.md) and
[shared checks](shared/vermod/README.md). The same Lean sources,
[requests](shared/vermod/requests), [rejection cases](shared/vermod/rejections)
and [expected values](shared/examples/verified_access/parity.jsonl)
apply to both pairs.

| Pair | Integration |
| --- | --- |
| LeanOx and OCaml | [Dune adapter and example clients](https://github.com/querygraph/leanox/tree/verified-modules) |
| slean and Rust | [Backend contract and milestones](shared/vermod/DESIGN.md#what-to-exchange-between-builds) |

Run the shared checks without either backend from this checkout.

```sh
cd shared
python3 -B vermod/request.py
python3 -B -m unittest discover -s vermod
(cd examples/verified_access && python3 -B check_vectors.py)
lean proofs/Scheduler.lean
```

These checks validate inputs and example equations. Each backend must
still check proofs and assumptions, generate the public boundary, run
negative tests and compare its compiled results. Those checks leave the
translation and host runtime trusted.

The shared material is adapted from [LeanOx](https://github.com/querygraph/leanox/tree/6ba0e3be0f1373e18137ccd2a3b2dbb8f16963ba)
under the [Apache License 2.0](shared/vermod/LICENSE). The design and
tools have been extended to support independent consumers.
