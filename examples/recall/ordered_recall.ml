(* The policy comes from Vermod. The scheduler comes from Aurox. *)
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

let matches ?pool ~jobs ~grain ~limit rows =
  Aurox.Ordered.filter_map ?pool ~jobs ~grain ~limit decide rows

let compare ?pool ~jobs ~grain rows =
  (* This independent oracle uses the search law directly. *)
  let expected = Iarray.find_map (fun (id, within) ->
    if within then Some id else None) rows in
  let got = first_match ?pool ~jobs ~grain rows in
  if got <> expected then failwith "wrong first visible match"

let () =
  let abc = Iarray.of_list ["A", false; "B", true; "C", true] in
  let bc = Iarray.of_list ["B", true; "C", true] in
  let solo rows = first_match ~jobs:8 ~grain:1 rows in
  if solo abc <> Some "B" || solo bc <> Some "B" then
    failwith "the hidden row consumed a slot";
  let query = matches ~jobs:3 ~grain:1 ~limit:1 in
  if query abc <> ["B"] || query bc <> ["B"] then
    failwith "the hidden row changed a result";
  let cases = ref 0 and prefixes = ref 0 in
  P.with_pool (fun pool ->
    List.iter (fun jobs ->
      List.iter (fun grain ->
        compare ~jobs ~grain abc;
        compare ~jobs ~grain bc;
        for length = 0 to 7 do
          for mask = 0 to (1 lsl length) - 1 do
            let rows = Iarray.init length (fun i ->
              i, (mask land (1 lsl i)) <> 0) in
            compare ~pool ~jobs ~grain rows;
            let ids = Iarray.to_list rows |> List.filter snd |> List.map fst in
            for limit = 0 to length + 1 do
              let found = matches ~pool ~jobs ~grain ~limit rows in
              if found <> List.take limit ids then failwith "wrong visible prefix";
              incr prefixes
            done;
            incr cases
          done
        done) [1; 3; max_int]) [1; 2; 8]);
  Printf.printf "first match = B, without A = B, %d pooled checks\n" !cases;
  Printf.printf "%d visible prefixes\n" !prefixes
