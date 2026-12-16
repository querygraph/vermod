(* A single elaboration supplies both backends. Keep record metadata alongside
   lean4export, which deliberately erases the source field names. *)
open Leanox
open Yojson.Basic.Util

let run () =
  let config = Yojson.Basic.from_channel stdin in
  let get key = member key config in
  let req = get "request" in
  let strings obj key = member key obj |> to_list |> List.map to_string in
  let jobs = get "jobs" |> to_int and fuel = 500000 in
  let root = get "root" |> to_string in
  let project = Project.load ~jobs ~root (get "file" |> to_string) in
  let prelude = get "prelude" |> to_string_option in
  let files = ref [] in
  let protect file = files := Unix.realpath file :: !files in
  let env = Native.elaborate ~protect ~jobs ~fuel ?prelude project in
  let policy = member "policy" req in
  let strict = member "noAxioms" policy |> to_bool in
  Kernel.run ~jobs ~fuel env |> Iarray.iter (function
    | Some (d,msg) -> failwith ("kernel: " ^ d.Env.name ^ ": " ^ msg)
    | None -> ());
  if strict then Iarray.iter (fun (d:Env.decl) -> match d.kind with
    | Axiom -> failwith ("disallowed axiom " ^ d.name)
    | _ -> ()) env.decls;
  (* Only specialize pinned Init operations. Additional runtime primitives
     must first match the reference, including their dependency closure. *)
  let extra = ["String.append"; "String.Internal.append"; "String.Internal.length";
               "String.decEq"; "instDecidableEqString"; "instDecidableEqChar";
               "Char.toNat"; "Option"; "Option.none"; "Option.some"] in
  let required = Primitive.required_from extra env in
  Env.Names.iter (fun n _ -> Primitive.check required (Env.Names.find n env.names)) required;
  if get "ocaml" |> to_bool then begin
    let contract = Module_contract.{
      proofs = strings req "proofs"; bounds = strings req "intBounds";
      allowed = strings policy "allow" } in
    let unit_ = Codegen.prepare ~contract Library ~jobs ~fuel env (strings req "exports") in
    let write file s = Out_channel.with_open_bin file (fun oc -> output_string oc s) in
    write "verified.ml" (Codegen.flat unit_);
    write "verified.mli" (Option.get unit_.interface)
  end;
  let records = Env.Names.bindings env.records |> List.map (fun (name,(r:Env.record_info)) ->
    name, `Assoc ["fields", Emit.array Emit.str r.fields; "inherited", `Bool (r.parents <> [])]) in
  let sources = Iarray.to_list project.sources |> List.map (fun (s:Project.source) -> s.path) in
  let metadata = Emit.obj ["records", `Assoc records; "inputs", Emit.array Emit.str (sources @ !files);
    "constants", `Int (Iarray.length env.decls); "leanox", `String Version.revision; "wordSize", `Int Sys.word_size] in
  print_endline (Yojson.Basic.to_string metadata);
  Emit.write ~jobs stdout env

let () = try run () with
  | Failure msg | Invalid_argument msg | Sys_error msg -> prerr_endline msg; exit 1
