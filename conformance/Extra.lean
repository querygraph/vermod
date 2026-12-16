import Support

namespace Sample

def choose (b : Bool) (f : Nat → Nat) (x : Nat) :=
  if b then f x else x

theorem choose_false (f : Nat → Nat) (x : Nat) :
    choose false f x = x := by rfl

theorem choose_true (f : Nat → Nat) (x : Nat) :
    choose true f x = f x := by rfl

def bump (x : Nat) := x + 1

theorem bump_eq (x : Nat) : bump x = x + 1 := by rfl

end Sample
