open Typesec
module Memory = Typesec_memory

let laws () =
  let open Memory.Label in
  let levels = [|Public; Internal; Sensitive; Secret|] in
  Array.iteri (fun i a ->
    Array.iteri (fun j b ->
      let x = Z.of_int i and y = Z.of_int j in
      let within = Labels.lean_withinLimit x y in
      let joined = Labels.lean_joinLabel x y in
      assert (within = le a b);
      assert (levels.(Z.to_int joined) = join a b);
      Printf.printf "%b %s\n" within (Z.to_string joined)
    ) levels
  ) levels;
  let open Visibility in
  for mask = 0 to 31 do
    let bit n = mask land (1 lsl n) <> 0 in
    print_endline (match lean_checkRecord (bit 4) (bit 3) (bit 2) (bit 1) (bit 0) with
      | Outside -> "Outside" | Quarantined -> "Quarantined" | Invalid -> "Invalid"
      | Expired -> "Expired" | Denied -> "Denied" | Visible -> "Visible")
  done;
  List.iter (fun within ->
    List.iter (fun report ->
      print_endline (match lean_disclose within report with
        | Suppress -> "Suppress" | Redact -> "Redact" | Reveal -> "Reveal")
    ) [false; true]
  ) [false; true]

let ok = function Ok x -> x | Error msg -> failwith msg

let one_slot engine =
  let open Memory in
  let space = Space.create "user:alice" "profile" in
  let resource = Space.resource_id space in
  let mint perm subject =
    Capability.mint perm engine ~subject ~resource ()
    |> Result.map_error Capability.error_to_string |> ok
  in
  let write : Perm.write Vault.cap = mint Perm.write "agent:keeper" in
  let read : Perm.read Vault.cap = mint Perm.read "agent:reader" in
  let store, _ = Store.in_memory () in
  let vault = Vault.create store in
  let unwrap result = ok (Result.map_error Error.to_string result) in
  let save text label =
    let draft = Record.draft Space.Profile (Record.text text) Record.Operator in
    unwrap (Vault.remember vault space write (Record.with_label label draft))
  in
  let b = save "B: pistachio" Label.Public in
  let a = save "A: pistachio" Label.Internal in
  let ctx = Policy.empty_context in
  let query = Recall.text "pistachio" in
  let all = unwrap (Vault.recall vault space read query ctx Label.internal) in
  assert (List.map (fun (h : Recall.recalled) -> h.id) all.hits = [a; b]);

  let query = { query with limit = Some 1 } in
  let result = unwrap (Vault.recall vault space read query ctx Label.public) in
  match result.hits, result.redacted with
  | [hit], [] when hit.id = b -> print_endline hit.content.text
  | _ -> failwith "expected only B"

let run engine =
  let store, _ = Memory.Store.in_memory () in
  let router = Memory.Router.create (Memory.Vault.create store) engine in
  In_channel.input_lines stdin |> List.iter (fun line ->
    let row = ok (Json.parse line) in
    let subject = Option.get (Json.get_string "subject" row) in
    let call : Tool_guard.request = {
      call_id = None;
      tool_name = Option.get (Json.get_string "tool" row);
      arguments = Option.get (Json.get "args" row);
    } in
    let result =
      match Memory.Router.handle router ~subject call Policy.empty_context with
      | Ok reply -> reply
      | Error (Memory.Error.Policy_denied _) -> Json.obj [("denied", Json.Bool true)]
      | Error error -> failwith (Memory.Error.to_string error)
    in
    print_endline (Json.to_string result)
  )

let () =
  let engine () =
    let policy = In_channel.with_open_text "policy.yaml" In_channel.input_all in
    Rbac.engine (ok (Rbac.of_yaml policy))
  in
  match Sys.argv with
  | [| _; "--laws" |] -> laws ()
  | [| _; "--limit" |] -> one_slot (engine ())
  | [| _ |] -> run (engine ())
  | _ -> failwith "expected --laws, --limit or requests on stdin"
