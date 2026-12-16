namespace Rule

def remaining (available used : Nat) : Nat :=
  available - used

theorem unused (available : Nat) : remaining available 0 = available := by rfl

theorem equation (available used : Nat) :
    remaining available used = available - used := by rfl

end Rule
