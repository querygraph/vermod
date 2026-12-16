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

theorem hiddenSearch : disclose false .search = .suppress := by rfl

theorem hiddenScan : disclose false .scan = .redact := by rfl

theorem readable (how : Selection) : disclose true how = .reveal := by rfl

def joinLabel (a b : Nat) : Nat :=
  if a ≤ b then b else a

theorem keepsLeft (a b : Nat) : a ≤ joinLabel a b := by
  unfold joinLabel
  split
  · assumption
  · exact Nat.le_refl a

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
