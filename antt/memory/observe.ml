open Verified

let levels = [| Public; Internal; Sensitive; Secret |]
let rank = function Public -> 0 | Internal -> 1 | Sensitive -> 2 | Secret -> 3

let () =
  Array.iter (fun a ->
      Array.iter (fun b ->
          let fits, level = labels a b in
          Printf.printf "%b %d\n" fits (rank level)) levels) levels;
  for mask = 0 to 31 do
    let bit n = mask land (1 lsl n) <> 0 in
    print_endline
      (match verdict (bit 4) (bit 3) (bit 2) (bit 1) (bit 0) with
       | Outside -> "Outside" | Quarantined -> "Quarantined" | Invalid -> "Invalid"
       | Expired -> "Expired" | Denied -> "Denied" | Visible -> "Visible")
  done;
  for mask = 0 to 3 do
    print_endline
      (match disclosure (mask land 2 <> 0) (mask land 1 <> 0) with
       | Suppress -> "Suppress" | Redact -> "Redact" | Reveal -> "Reveal")
  done
