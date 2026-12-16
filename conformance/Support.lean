namespace Sample

def arithmetic (n d : Nat) : Nat × (Nat × Nat) :=
  (n - d, n / d, n % d)

theorem arithmetic_eq (n d : Nat) :
    arithmetic n d = (n - d, n / d, n % d) := by rfl

def passthrough (pairs : List (Nat × String)) (letters : Array Char) :=
  (pairs, letters)

theorem passthrough_eq (pairs : List (Nat × String)) (letters : Array Char) :
    passthrough pairs letters = (pairs, letters) := by rfl

end Sample
