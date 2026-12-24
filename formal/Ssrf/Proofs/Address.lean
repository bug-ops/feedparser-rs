import Ssrf.Spec.Address

/-!
Proofs of FR-019. Every check of the classifier is turned into "the address is in a block", so
that each statement reduces to a finite comparison of blocks against the registry rows, which
`decide` runs in the kernel.
-/
namespace Ssrf.Proofs

open Ssrf Ssrf.Spec

/-! ### Block relations -/

private def covers {n : Nat} (r s : Block n) : Bool := decide (r.len ≤ s.len) && r.has s.pfx

private def disjoint {n : Nat} (a b : Block n) : Bool := decide (a.len ≤ b.len) && !a.has b.pfx

private theorem has_of_covers {n : Nat} {r s : Block n} {ip : BitVec n} (hc : covers r s = true)
    (h : s.has ip = true) : r.has ip = true := by
  simp only [covers, Block.has, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq] at *
  obtain ⟨hl, hc⟩ := hc
  have e : n - r.len = (n - s.len) + ((n - r.len) - (n - s.len)) := by omega
  rw [e, BitVec.shiftRight_add, h, ← BitVec.shiftRight_add, ← e, hc]

private theorem not_has_of_disjoint {n : Nat} {a b : Block n} {ip : BitVec n}
    (hd : disjoint a b = true) (hb : b.has ip = true) : a.has ip = false := by
  simp only [disjoint, Block.has, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq,
    Bool.not_eq_true', beq_eq_false_iff_ne] at *
  obtain ⟨hl, hd⟩ := hd
  have e : n - a.len = (n - b.len) + ((n - a.len) - (n - b.len)) := by omega
  intro hx
  apply hd
  rw [e, BitVec.shiftRight_add, ← hb, ← BitVec.shiftRight_add, ← e, hx]

private theorem any_of_covers {n : Nat} (rs rows : List (Block n))
    (hd : (rows.all fun r => rs.any (covers · r)) = true) {ip : BitVec n}
    (hip : rows.any (·.has ip) = true) : rs.any (·.has ip) = true := by
  obtain ⟨row, hr, hh⟩ := List.any_eq_true.mp hip
  obtain ⟨r, hrs, hc⟩ := List.any_eq_true.mp (List.all_eq_true.mp hd row hr)
  exact List.any_eq_true.mpr ⟨r, hrs, has_of_covers hc hh⟩

/-! ### The checks of the model as blocks -/

private theorem xor_shift {n : Nat} (a b : BitVec n) (k : Nat) :
    ((a ^^^ b) >>> k == 0) = (a >>> k == b >>> k) := by
  rw [BitVec.ushiftRight_xor_distrib, Bool.eq_iff_iff]
  simp only [beq_iff_eq]
  exact BitVec.xor_eq_zero_iff

private theorem v4In_eq_has (ip p : BitVec 32) (l : Nat) : v4In ip p l = (Block.mk p l).has ip :=
  xor_shift ip p _

private theorem v6In_eq_has (ip p : BitVec 128) (l : Nat) : v6In ip p l = (Block.mk p l).has ip :=
  xor_shift ip p _

private theorem beq_eq_has {n : Nat} (ip p : BitVec n) : (ip == p) = (Block.mk p n).has ip := by
  simp only [Block.has, Nat.sub_self, BitVec.ushiftRight_zero]

/-- The blocks of `classifyV4`, in the order of its checks. -/
private def rules4 : List (Block 32) :=
  [⟨0x0A000000, 8⟩, ⟨0xAC100000, 12⟩, ⟨0xC0A80000, 16⟩, ⟨0x7F000000, 8⟩, ⟨0xA9FE0000, 16⟩,
   ⟨0xFFFFFFFF, 32⟩, ⟨0xC0000200, 24⟩, ⟨0xC6336400, 24⟩, ⟨0xCB007100, 24⟩, ⟨0xE0000000, 4⟩,
   ⟨0xF0000000, 4⟩, ⟨0xC0000000, 24⟩, ⟨0xC0586300, 24⟩, ⟨0xC6120000, 15⟩, ⟨0x64400000, 10⟩,
   ⟨0xC01FC400, 24⟩, ⟨0xC034C100, 24⟩, ⟨0xC0AF3000, 24⟩, ⟨0, 8⟩]

/-- The blocks of `classifyNativeV6`, in the order of its checks. -/
private def rules6 : List (Block 128) :=
  [⟨1, 128⟩, ⟨0, 128⟩, ⟨0xFE80#128 <<< 112, 10⟩, ⟨0xFEC0#128 <<< 112, 10⟩, ⟨0xFC00#128 <<< 112, 7⟩,
   ⟨0x2001#128 <<< 112, 23⟩, ⟨0x20010DB8#128 <<< 96, 32⟩, ⟨0x0100#128 <<< 112, 64⟩,
   ⟨0x0100000000000001#128 <<< 64, 64⟩, ⟨0x0064FF9B0001#128 <<< 80, 48⟩,
   ⟨0x2620004F8000#128 <<< 80, 48⟩, ⟨0x3FFF#128 <<< 112, 20⟩, ⟨0x5F00#128 <<< 112, 16⟩,
   ⟨0xFF00#128 <<< 112, 8⟩]

private theorem ite_some_ne_none {α : Type} (c : Bool) (x : α) (r : Option α) (t : Bool)
    (h : r ≠ none ↔ t = true) :
    (if c = true then some x else r) ≠ none ↔ (c || t) = true := by
  cases c <;> simp [h]

private theorem classifyV4_ne_none_iff (ip : BitVec 32) :
    classifyV4 ip ≠ none ↔ rules4.any (·.has ip) = true := by
  unfold classifyV4 rules4
  simp only [v4In_eq_has, beq_eq_has, List.any_cons, List.any_nil]
  repeat' apply ite_some_ne_none
  simp

private theorem classifyNativeV6_ne_none_iff (ip : BitVec 128) :
    classifyNativeV6 ip ≠ none ↔ rules6.any (·.has ip) = true := by
  unfold classifyNativeV6 rules6
  simp only [v6In_eq_has, beq_eq_has, List.any_cons, List.any_nil]
  repeat' apply ite_some_ne_none
  simp

/-! ### Embedded IPv4 addresses -/

/-- The forms that carry an IPv4 address. -/
private def embeddings : List (Block 128) := [compatible, mapped, translated, nat64, sixToFour]

private theorem embeddedV4_eq_has (ip : BitVec 128) :
    embeddedV4 ip =
      if (ip == 0 || ip == 1) = true then none
      else if compatible.has ip = true then some (ip.extractLsb' 0 32)
      else if mapped.has ip = true then some (ip.extractLsb' 0 32)
      else if translated.has ip = true then some (ip.extractLsb' 0 32)
      else if nat64.has ip = true then some (ip.extractLsb' 0 32)
      else if sixToFour.has ip = true then some (ip.extractLsb' 80 32)
      else none := by
  have hn : Block.mk (0x0064FF9B#128 <<< 96) 96 = nat64 := by decide
  have hs : Block.mk (0x2002#128 <<< 112) 16 = sixToFour := by decide
  unfold embeddedV4
  rw [v6In_eq_has, v6In_eq_has, v6In_eq_has, v6In_eq_has, v6In_eq_has, hn, hs]
  rfl

private theorem embeddedV4_of_zero_or_one (ip : BitVec 128) (h : ip = 0 ∨ ip = 1) :
    embeddedV4 ip = none := by
  rcases h with e | e <;> subst e <;> decide

private theorem embeddedV4_of_no_embedding (ip : BitVec 128)
    (h : ∀ a ∈ embeddings, a.has ip = false) : embeddedV4 ip = none := by
  have hc := h compatible (by decide)
  have hm := h mapped (by decide)
  have ht := h translated (by decide)
  have hn := h nat64 (by decide)
  have hs := h sixToFour (by decide)
  simp [embeddedV4_eq_has, hc, hm, ht, hn, hs]

private theorem embeddedV4_of_low (ip : BitVec 128) (h : LowEmbedding ip) :
    embeddedV4 ip = some (ip.extractLsb' 0 32) := by
  obtain ⟨z, o, h⟩ := h
  have zo : (ip == 0 || ip == 1) = false := by
    simp only [Bool.or_eq_false_iff, beq_eq_false_iff_ne]
    exact ⟨z, o⟩
  rw [embeddedV4_eq_has, zo]
  generalize compatible.has ip = p at h ⊢
  generalize mapped.has ip = q at h ⊢
  generalize translated.has ip = t at h ⊢
  generalize nat64.has ip = r at h ⊢
  cases p <;> cases q <;> cases t <;> cases r <;> simp_all

private theorem embeddedV4_of_sixToFour (ip : BitVec 128) (h : sixToFour.has ip = true) :
    embeddedV4 ip = some (ip.extractLsb' 80 32) := by
  have apart (a : Block 128) (ha : disjoint sixToFour a = true) : a.has ip = false := by
    cases c : a.has ip with
    | false => rfl
    | true =>
      have := not_has_of_disjoint ha c
      simp [h] at this
  have hc := apart compatible (by decide)
  have hm := apart mapped (by decide)
  have ht := apart translated (by decide)
  have hn := apart nat64 (by decide)
  have z := apart ⟨0, 128⟩ (by decide)
  have o := apart ⟨1, 128⟩ (by decide)
  rw [embeddedV4_eq_has, beq_eq_has, beq_eq_has, hc, hm, ht, hn, z, o, h]
  simp

theorem lowEmbeddingDecides : Ssrf.Spec.lowEmbeddingDecides := by
  intro ip h
  unfold classifyV6
  rw [embeddedV4_of_low ip h]

theorem sixToFourDecides : Ssrf.Spec.sixToFourDecides := by
  intro ip h
  unfold classifyV6
  rw [embeddedV4_of_sixToFour ip h]

/-! ### Registry rows -/

/-- A block that no embedding overlaps (or is `::` or `::1`) and that a native rule covers. -/
private def nativelyRejected (b : Block 128) : Bool :=
  (b == ⟨0, 128⟩ || b == ⟨1, 128⟩ || embeddings.all fun a => disjoint a b || disjoint b a) &&
    rules6.any (covers · b)

private theorem classifyV6_of_nativelyRejected (b : Block 128) (hk : nativelyRejected b = true)
    (ip : BitVec 128) (hi : b.has ip = true) : classifyV6 ip ≠ none := by
  unfold nativelyRejected at hk
  rw [Bool.and_eq_true] at hk
  have hn : classifyNativeV6 ip ≠ none := (classifyNativeV6_ne_none_iff ip).mpr (by
    obtain ⟨r, hr, hc⟩ := List.any_eq_true.mp hk.2
    exact List.any_eq_true.mpr ⟨r, hr, has_of_covers hc hi⟩)
  have he : embeddedV4 ip = none := by
    rcases Bool.or_eq_true _ _ ▸ hk.1 with h | h
    · apply embeddedV4_of_zero_or_one
      rcases Bool.or_eq_true _ _ ▸ h with e | e <;> rw [beq_iff_eq] at e <;> subst e <;>
        simp [Block.has] at hi <;> simp [hi]
    · apply embeddedV4_of_no_embedding
      intro a ha
      rcases Bool.or_eq_true _ _ ▸ List.all_eq_true.mp h a ha with d | d
      · exact not_has_of_disjoint d hi
      · cases c : a.has ip with
        | false => rfl
        | true =>
          have := not_has_of_disjoint d c
          simp [hi] at this
  unfold classifyV6
  rw [he]
  exact hn

theorem v4NotGlobalRejected : Ssrf.Spec.v4NotGlobalRejected := by
  intro ip h
  rw [classifyV4_ne_none_iff]
  apply any_of_covers rules4
    (((iana4.filter (·.reach = .no)).map (·.block)) ++ [multicast4]) (by decide)
  rcases h with ⟨r, hr, k, hi, _⟩ | h
  · exact List.any_eq_true.mpr ⟨r.block, List.mem_append_left _
      (List.mem_map.mpr ⟨r, List.mem_filter.mpr ⟨hr, by simp [k]⟩, rfl⟩), hi⟩
  · exact List.any_eq_true.mpr ⟨multicast4, by simp, h⟩

theorem v4NotApplicableRejected : Ssrf.Spec.v4NotApplicableRejected := by
  intro ip ⟨r, hr, k, hi, _⟩
  rw [classifyV4_ne_none_iff]
  apply any_of_covers rules4 ((iana4.filter (·.reach = .na)).map (·.block)) (by decide)
  exact List.any_eq_true.mpr ⟨r.block,
    List.mem_map.mpr ⟨r, List.mem_filter.mpr ⟨hr, by simp [k]⟩, rfl⟩, hi⟩

theorem v6NotGlobalRejected : Ssrf.Spec.v6NotGlobalRejected := by
  intro ip h
  have key : ((((iana6.filter (·.reach = .no)).map (·.block)).filter (· ≠ mapped)) ++
      [multicast6]).all nativelyRejected = true := by decide
  rcases h with ⟨⟨r, hr, k, hi, _⟩, m⟩ | h | h
  · refine classifyV6_of_nativelyRejected r.block
      (List.all_eq_true.mp key _ (List.mem_append_left _ (List.mem_filter.mpr
        ⟨List.mem_map.mpr ⟨r, List.mem_filter.mpr ⟨hr, by simp [k]⟩, rfl⟩, ?_⟩))) ip hi
    simp only [decide_eq_true_eq]
    intro e
    rw [e, m] at hi
    cases hi
  · exact classifyV6_of_nativelyRejected multicast6 (by decide) ip h
  · exact classifyV6_of_nativelyRejected siteLocal6 (by decide) ip h

theorem v6NotApplicableRejected : Ssrf.Spec.v6NotApplicableRejected := by
  intro ip ⟨r, hr, k, hi, _⟩
  have key : (((iana6.filter (·.reach = .na)).map (·.block)).filter
      (· ≠ sixToFour)).all nativelyRejected = true := by decide
  by_cases e : r.block = sixToFour
  · right
    rw [← e]
    exact hi
  · left
    exact classifyV6_of_nativelyRejected r.block
      (List.all_eq_true.mp key _ (List.mem_filter.mpr
        ⟨List.mem_map.mpr ⟨r, List.mem_filter.mpr ⟨hr, by simp [k]⟩, rfl⟩, by simp [e]⟩)) ip hi

theorem overblocksAreReal : Ssrf.Spec.overblocksAreReal := by
  constructor
  · intro b hb
    refine ⟨by revert b; decide, fun ip hi => ?_⟩
    rw [classifyV4_ne_none_iff]
    exact any_of_covers rules4 overblock4 (by decide) (List.any_eq_true.mpr ⟨b, hb, hi⟩)
  · intro b hb
    refine ⟨by revert b; decide, fun ip hi => ?_⟩
    have key : overblock6.all nativelyRejected = true := by decide
    exact classifyV6_of_nativelyRejected b (List.all_eq_true.mp key b hb) ip hi

/-! ### Nothing else is rejected -/

private theorem exists_mostSpecific {n : Nat} :
    ∀ (rows : List (Row n)) (ip : BitVec n), (∃ r ∈ rows, r.block.has ip = true) →
      ∃ k, MostSpecific rows ip k
  | [], _, ⟨_, hr, _⟩ => by simp at hr
  | a :: t, ip, ⟨r, hr, hh⟩ => by
    by_cases ht : ∃ r ∈ t, r.block.has ip = true
    · obtain ⟨k, m, hm, hk, hmi, hmax⟩ := exists_mostSpecific t ip ht
      by_cases ha : a.block.has ip = true ∧ m.block.len ≤ a.block.len
      · refine ⟨a.reach, a, List.mem_cons_self, rfl, ha.1, ?_⟩
        intro s hs hsi
        rcases List.mem_cons.mp hs with e | e
        · subst e
          exact Nat.le_refl _
        · exact Nat.le_trans (hmax s e hsi) ha.2
      · refine ⟨k, m, List.mem_cons_of_mem _ hm, hk, hmi, ?_⟩
        intro s hs hsi
        rcases List.mem_cons.mp hs with e | e
        · subst e
          have : ¬ m.block.len ≤ s.block.len := fun x => ha ⟨hsi, x⟩
          omega
        · exact hmax s e hsi
    · have hra : r = a := by
        rcases List.mem_cons.mp hr with e | e
        · exact e
        · exact absurd ⟨r, e, hh⟩ ht
      subst hra
      refine ⟨r.reach, r, List.mem_cons_self, rfl, hh, ?_⟩
      intro s hs hsi
      rcases List.mem_cons.mp hs with e | e
      · subst e
        exact Nat.le_refl _
      · exact absurd ⟨s, e, hsi⟩ ht

/-- An address matched by a rule is in a not-global or N/A row, in a project addition, or in
a listed over-block, provided every rule lies in a row and every global row is listed or apart
from the rules. -/
private theorem listed_of_rule {n : Nat} (rules over extra : List (Block n))
    (rows : List (Row n))
    (inRows : (rules.all fun k => (rows.map (·.block) ++ extra).any (covers · k)) = true)
    (global : (rows.all fun r => !(r.reach = .yes) || (over.any (covers · r.block) ||
      rules.all fun k => disjoint k r.block || disjoint r.block k)) = true)
    (ip : BitVec n) (matched : rules.any (·.has ip) = true) :
    MostSpecific rows ip .no ∨ MostSpecific rows ip .na ∨ extra.any (·.has ip) = true ∨
      over.any (·.has ip) = true := by
  have hc := any_of_covers _ rules inRows matched
  rw [List.any_append, Bool.or_eq_true] at hc
  rcases hc with hc | hc
  · obtain ⟨b, hm, hi⟩ := List.any_eq_true.mp hc
    obtain ⟨r, hrm, e⟩ := List.mem_map.mp hm
    obtain ⟨k, hk⟩ := exists_mostSpecific rows ip ⟨r, hrm, by rw [e]; exact hi⟩
    cases k with
    | no => exact Or.inl hk
    | na => exact Or.inr (Or.inl hk)
    | yes =>
      obtain ⟨y, hym, hyk, hyi, _⟩ := hk
      have := List.all_eq_true.mp global y hym
      simp only [hyk, decide_true, Bool.not_true, Bool.false_or, Bool.or_eq_true] at this
      rcases this with ho | hd
      · obtain ⟨o, hom, hoc⟩ := List.any_eq_true.mp ho
        exact Or.inr (Or.inr (Or.inr (List.any_eq_true.mpr ⟨o, hom, has_of_covers hoc hyi⟩)))
      · obtain ⟨k, hkm, hki⟩ := List.any_eq_true.mp matched
        rcases Bool.or_eq_true _ _ ▸ (List.all_eq_true.mp hd k hkm) with d | d
        · have := not_has_of_disjoint d hyi
          simp [hki] at this
        · have := not_has_of_disjoint d hki
          simp [hyi] at this
  · exact Or.inr (Or.inr (Or.inl hc))

theorem v4RejectedOnlyIfListed : Ssrf.Spec.v4RejectedOnlyIfListed := by
  intro ip h
  simpa using listed_of_rule rules4 overblock4 [multicast4] iana4 (by decide) (by decide) ip
    ((classifyV4_ne_none_iff ip).mp h)

private theorem embeddedV4_of_not_embedding (ip : BitVec 128) (low : ¬ LowEmbedding ip)
    (six : ¬ sixToFour.has ip = true) : embeddedV4 ip = none := by
  by_cases z : ip = 0
  · exact embeddedV4_of_zero_or_one ip (Or.inl z)
  by_cases o : ip = 1
  · exact embeddedV4_of_zero_or_one ip (Or.inr o)
  have notLow : ∀ a : Block 128, (a = compatible ∨ a = mapped ∨ a = translated ∨ a = nat64) → a.has ip = false := by
    intro a ha
    cases c : a.has ip with
    | false => rfl
    | true => exact absurd ⟨z, o, by rcases ha with e | e | e | e <;> subst e <;> simp [c]⟩ low
  apply embeddedV4_of_no_embedding
  intro a ha
  simp only [embeddings, List.mem_cons, List.not_mem_nil, or_false] at ha
  rcases ha with e | e | e | e | e
  · exact notLow a (Or.inl e)
  · exact notLow a (Or.inr (Or.inl e))
  · exact notLow a (Or.inr (Or.inr (Or.inl e)))
  · exact notLow a (Or.inr (Or.inr (Or.inr e)))
  · subst e
    simpa using six

theorem v6RejectedOnlyIfListed : Ssrf.Spec.v6RejectedOnlyIfListed := by
  intro ip h
  by_cases low : LowEmbedding ip
  · rw [lowEmbeddingDecides ip low] at h
    exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr
      ⟨_, Or.inl ⟨low, rfl⟩, by intro e; rw [e] at h; exact h rfl⟩))))
  by_cases six : sixToFour.has ip = true
  · rw [sixToFourDecides ip six] at h
    exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inr
      ⟨_, Or.inr ⟨six, rfl⟩, by intro e; rw [e] at h; exact h rfl⟩))))
  unfold classifyV6 at h
  rw [embeddedV4_of_not_embedding ip low six] at h
  rcases listed_of_rule rules6 overblock6 [multicast6, siteLocal6] iana6 (by decide) (by decide) ip
    ((classifyNativeV6_ne_none_iff ip).mp h) with x | x | x | x
  · exact Or.inl x
  · exact Or.inr (Or.inl x)
  · simp only [List.any_cons, List.any_nil, Bool.or_false, Bool.or_eq_true] at x
    rcases x with x | x
    · exact Or.inr (Or.inr (Or.inl x))
    · exact Or.inr (Or.inr (Or.inr (Or.inl x)))
  · exact Or.inr (Or.inr (Or.inr (Or.inr (Or.inl x))))

end Ssrf.Proofs
