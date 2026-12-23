import Ssrf.Spec.Resolver

/-! Proofs of FR-020. -/
namespace Ssrf.Proofs

open Ssrf Ssrf.Spec

private theorem allowed_iff (a : Addr) : a.allowed = true ↔ Allowed a := by
  cases a <;> exact Option.isNone_iff_eq_none

theorem resolverKeepsExactlyAllowed : Ssrf.Spec.resolverKeepsExactlyAllowed := by
  intro addrs a
  rw [filterSafe, List.mem_filter, allowed_iff]

theorem resolverKeepsOrder : Ssrf.Spec.resolverKeepsOrder := by
  intro addrs
  exact List.filter_sublist

theorem resolverFailsIffNoneAllowed : Ssrf.Spec.resolverFailsIffNoneAllowed := by
  intro addrs
  have empty : (filterSafe addrs).isEmpty = true ↔ ∀ a ∈ addrs, ¬ Allowed a := by
    rw [filterSafe, List.isEmpty_iff, List.filter_eq_nil_iff]
    simp only [allowed_iff]
  rw [← empty]
  unfold resolve
  cases h : (filterSafe addrs).isEmpty <;> simp [h]

theorem resolverReturnsFiltered : Ssrf.Spec.resolverReturnsFiltered := by
  intro addrs out h
  unfold resolve at h
  cases e : (filterSafe addrs).isEmpty with
  | true => simp [e] at h
  | false =>
    simp [e] at h
    subst h
    exact ⟨rfl, by simpa using e⟩

end Ssrf.Proofs
