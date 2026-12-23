import Ssrf.Spec.Host

/-! Proofs of FR-019. -/
namespace Ssrf.Proofs

open Ssrf Ssrf.Spec

private theorem dropWhile_trailing_dots (l : List Char) (k : Nat) :
    (l ++ List.replicate k '.').reverse.dropWhile (· == '.') =
      l.reverse.dropWhile (· == '.') := by
  induction k with
  | zero => simp
  | succ k ih =>
    rw [List.replicate_succ', ← List.append_assoc]
    simp

theorem hostTrailingDots : Ssrf.Spec.hostTrailingDots := by
  intro host k
  unfold classifyHost normalizeHost
  rw [List.map_append, List.map_replicate, show Char.toLower '.' = '.' by decide,
    dropWhile_trailing_dots]

private theorem toLower_toLower (c : Char) : c.toLower.toLower = c.toLower := by
  by_cases hc : c.isUpper = true
  · have h1 : c.toLower.isUpper = false := by
      simp only [Char.isUpper, Char.toLower] at *
      split <;> simp_all [UInt32.le_iff_toNat_le] <;> omega
    generalize c.toLower = d at h1
    unfold Char.toLower
    simp only [Char.isUpper] at h1
    split
    · next hd =>
      exfalso
      simp [UInt32.le_iff_toNat_le] at h1 hd
      omega
    · rfl
  · unfold Char.toLower
    simp only [Char.isUpper] at hc
    have hn : ¬ (c.val ≥ 'A'.val ∧ c.val ≤ 'Z'.val) := by simpa using hc
    simp only [hn, dite_false]

theorem hostAsciiCase : Ssrf.Spec.hostAsciiCase := by
  intro host
  unfold classifyHost normalizeHost
  rw [List.map_map,
    show (Char.toLower ∘ Char.toLower) = Char.toLower from funext toLower_toLower]

private theorem normalizeHost_canonical (host : List Char) (lower : host.map Char.toLower = host)
    (noDot : host.getLast? ≠ some '.') : normalizeHost host = host := by
  unfold normalizeHost
  rw [lower]
  cases e : host.reverse with
  | nil =>
    simp at e
    simp [e]
  | cons a t =>
    have ha : host.getLast? = some a := by
      rw [← List.head?_reverse, e]
      rfl
    have : (a == '.') = false := by
      simp only [beq_eq_false_iff_ne]
      intro x
      subst x
      exact noDot ha
    rw [List.dropWhile_cons, this, ite_eq_right (by simp), ← e, List.reverse_reverse]

private theorem ite_some_ne_none_prop (p : Prop) [Decidable p] (b : HostBlock)
    (r : Option HostBlock) : (if p then some b else r) ≠ none ↔ p ∨ r ≠ none := by
  by_cases p <;> simp [*]

theorem hostRejectedIffListed : Ssrf.Spec.hostRejectedIffListed := by
  intro host lower noDot
  unfold classifyHost
  rw [normalizeHost_canonical host lower noDot]
  unfold Listed localhostVariants internalTlds metadataDomains
  clear lower noDot
  simp only [ite_some_ne_none_prop]
  simp
  constructor
  · rintro (h | h | h)
    · rcases h with h | h | h | h | h <;> simp [h]
    · exact Or.inr h
    · rcases h with h | h | h | h <;> simp [h]
  · rintro (h | h)
    · rcases h with h | h | h | h | h | h | h | h | h <;> simp [h]
    · exact Or.inr (Or.inl h)

end Ssrf.Proofs
