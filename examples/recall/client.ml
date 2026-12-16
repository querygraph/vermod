open Verified

let first_match rows =
  List.find_map (fun (id, within) ->
    match lean_disclose within Search with
    | Reveal -> Some id
    | Suppress -> None
    | Redact -> failwith "unexpected stub in a search"
  ) rows

let () =
  assert (lean_disclose false Scan = Redact);
  assert (lean_disclose true Scan = Reveal);
  assert (lean_disclose false Search = Suppress);
  assert (lean_disclose true Search = Reveal);
  let rows = [("A", false); ("B", true)] in
  assert (first_match rows = Some "B");
  assert (first_match [("B", true)] = Some "B");
  assert (first_match [("A", false)] = None);
  for a = 0 to 3 do
    for b = 0 to 3 do
      let rank = lean_joinLabel (Z.of_int a) (Z.of_int b) in
      assert (Z.equal rank (Z.of_int (max a b)))
    done
  done;
  let joined = lean_joinLabel (Z.of_int 1) (Z.of_int 3) in
  Printf.printf "first match = %s, joined rank = %s\n"
    (Option.get (first_match rows)) (Z.to_string joined)
