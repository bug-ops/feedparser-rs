import Spec.Refines

/-!
Proofs of the L3 statements. The two shift tests are shown to compute the model's block tests;
both classifiers are then the same chain of those tests.
-/
namespace Ssrf.Extracted.Proofs

open Aeneas Aeneas.Std Result
open Ssrf.Extracted
open feedparser_rs

private theorem eq_ok_of_spec {α : Type} {m : Result α} {v : α} (h : m ⦃ r => r = v ⦄) :
    m = ok v := by
  cases m with
  | ret x =>
    rw [WP.spec_ok] at h
    rw [h]
  | vis e k => exact ((WP.spec_vis e k).mp h).elim
  | div => exact (WP.spec_div.mp h).elim

private theorem v4_in_eq (ip p len : Std.U32) (h0 : 0 < len.val) (h : len.val ≤ 32) :
    util.ssrf.v4_in ip p len = ok (Ssrf.v4In ip.bv p.bv len.val) := by
  apply eq_ok_of_spec
  unfold util.ssrf.v4_in Ssrf.v4In
  step as ⟨ i, _, hi ⟩
  step as ⟨ i1, h3 ⟩
  step as ⟨ i2, _, h5 ⟩
  rw [Bool.eq_iff_iff]
  simp only [decide_eq_true_eq, beq_iff_eq, UScalar.eq_equiv_bv_eq]
  rw [h5, h3, ← hi]
  rfl

private theorem v6_in_eq (ip p : Std.U128) (len : Std.U32) (h0 : 0 < len.val)
    (h : len.val ≤ 128) :
    util.ssrf.v6_in ip p len = ok (Ssrf.v6In ip.bv p.bv len.val) := by
  apply eq_ok_of_spec
  unfold util.ssrf.v6_in Ssrf.v6In
  step as ⟨ i, _, hi ⟩
  step as ⟨ i1, h3 ⟩
  step as ⟨ i2, _, h5 ⟩
  rw [Bool.eq_iff_iff]
  simp only [decide_eq_true_eq, beq_iff_eq, UScalar.eq_equiv_bv_eq]
  rw [h5, h3, ← hi]
  rfl

/-- One check of the extracted chain against one check of the model. -/
private theorem check {α β : Type} {c : Prop} [Decidable c] {d : Bool} {f : α → β} {x : α} {y : β}
    {rest : Result α} {restModel : β} (hc : c ↔ d = true) (hx : f x = y)
    (h : ∃ r, rest = ok r ∧ f r = restModel) :
    ∃ r, (if c then ok x else rest) = ok r ∧ f r = if d then y else restModel := by
  by_cases hd : d = true
  · exact ⟨x, by rw [ite_eq_left (hc.mpr hd)], by rw [ite_eq_left hd, hx]⟩
  · rw [ite_eq_right (mt hc.mp hd), ite_eq_right hd]
    exact h

/-- `check` for a block test of the extracted IPv4 chain. -/
private theorem check4 {α β : Type} {ip p len : Std.U32} {f : α → β} {x : α} {y : β}
    {rest : Result α} {restModel : β} (h0 : 0 < len.val) (hl : len.val ≤ 32) (hx : f x = y)
    (h : ∃ r, rest = ok r ∧ f r = restModel) :
    ∃ r, (do let b ← util.ssrf.v4_in ip p len; if b = true then ok x else rest) = ok r ∧
      f r = if Ssrf.v4In ip.bv p.bv len.val then y else restModel := by
  rw [v4_in_eq ip p len h0 hl]
  simp only [bind_ok]
  exact check Iff.rfl hx h

/-- `check` for a block test of the extracted IPv6 chain, after the prefix is computed. -/
private theorem check6 {α β : Type} {ip p : Std.U128} {shifted : Result Std.U128}
    {len : Std.U32} {f : α → β} {x y} {rest : Result α} {restModel : β}
    (hp : shifted = ok p) (h0 : 0 < len.val) (hl : len.val ≤ 128) (hx : f x = y)
    (h : ∃ r, rest = ok r ∧ f r = restModel) :
    ∃ r, (do
        let i ← shifted
        let b ← util.ssrf.v6_in ip i len
        if b = true then ok x else rest) = ok r ∧
      f r = if Ssrf.v6In ip.bv p.bv len.val then y else restModel := by
  rw [hp]
  simp only [bind_ok]
  rw [v6_in_eq ip p len h0 hl]
  simp only [bind_ok]
  exact check Iff.rfl hx h

/-- `check6` for a prefix written as a literal. -/
private theorem check6Literal {α β : Type} {ip p : Std.U128} {len : Std.U32} {f : α → β}
    {x : α} {y : β} {rest : Result α} {restModel : β} (h0 : 0 < len.val) (hl : len.val ≤ 128)
    (hx : f x = y) (h : ∃ r, rest = ok r ∧ f r = restModel) :
    ∃ r, (do let b ← util.ssrf.v6_in ip p len; if b = true then ok x else rest) = ok r ∧
      f r = if Ssrf.v6In ip.bv p.bv len.val then y else restModel := by
  rw [v6_in_eq ip p len h0 hl]
  simp only [bind_ok]
  exact check Iff.rfl hx h

theorem classifyV4Refines : Ssrf.Extracted.classifyV4Refines := by
  intro ip
  unfold util.ssrf.classify_v4 Ssrf.classifyV4
  refine check4 (by decide) (by decide) rfl (check4 (by decide) (by decide) rfl
    (check4 (by decide) (by decide) rfl (check4 (by decide) (by decide) rfl
    (check4 (by decide) (by decide) rfl (check ?broadcast rfl ?rest)))))
  case broadcast =>
    rw [beq_iff_eq, UScalar.eq_equiv_bv_eq]
    rfl
  case rest =>
    repeat' refine check4 (by decide) (by decide) rfl ?_
    exact ⟨none, rfl, rfl⟩

private theorem shl64 (x : Std.U128) : x <<< 64#i32 = ok ⟨x.bv <<< 64⟩ := rfl
private theorem shl80 (x : Std.U128) : x <<< 80#i32 = ok ⟨x.bv <<< 80⟩ := rfl
private theorem shl96 (x : Std.U128) : x <<< 96#i32 = ok ⟨x.bv <<< 96⟩ := rfl
private theorem shl112 (x : Std.U128) : x <<< 112#i32 = ok ⟨x.bv <<< 112⟩ := rfl
private theorem shr80 (x : Std.U128) : x >>> 80#i32 = ok ⟨x.bv >>> 80⟩ := rfl

private theorem eq_iff_bv (a b : Std.U128) : a = b ↔ (a.bv == b.bv) = true := by
  rw [beq_iff_eq, UScalar.eq_equiv_bv_eq]

private theorem le_one_iff (ip : Std.U128) :
    ip <= 1#u128 ↔ (ip.bv == 0 || ip.bv == 1) = true := by
  rw [Bool.or_eq_true, beq_iff_eq, beq_iff_eq, BitVec.toNat_eq, BitVec.toNat_eq]
  show ip.bv.toNat ≤ 1 ↔ ip.bv.toNat = 0 ∨ ip.bv.toNat = 1
  omega

private theorem cast_low (x : Std.U128) :
    (UScalar.cast .U32 x).bv = x.bv.extractLsb' 0 32 := by
  rw [UScalar.cast_bv_eq]
  exact BitVec.setWidth_eq_extractLsb' (by decide)

private theorem embedded_v4_refines (ip : Std.U128) :
    ∃ o, util.ssrf.embedded_v4 ip = ok o ∧ o.map (·.bv) = Ssrf.embeddedV4 ip.bv := by
  unfold util.ssrf.embedded_v4 Ssrf.embeddedV4
  simp only [shr80, lift, bind_ok]
  have low : (some (UScalar.cast .U32 ip)).map (·.bv) = some (ip.bv.extractLsb' 0 32) := by
    rw [Option.map_some, cast_low]
  have high : (some (UScalar.cast .U32 (⟨ip.bv >>> 80⟩ : Std.U128))).map (·.bv) =
      some (ip.bv.extractLsb' 80 32) := by
    rw [Option.map_some, UScalar.cast_bv_eq]
    refine congrArg some (BitVec.eq_of_toNat_eq ?_)
    simp
  exact check (le_one_iff ip) rfl (check6Literal (by decide) (by decide) low
    (check6Literal (by decide) (by decide) low
    (check6Literal (by decide) (by decide) low
    (check6 (shl96 _) (by decide) (by decide) low
    (check6 (shl112 _) (by decide) (by decide) high ⟨none, rfl, rfl⟩)))))

private theorem native_refines (ip : Std.U128) (h : Ssrf.embeddedV4 ip.bv = none)
    (e : util.ssrf.embedded_v4 ip = ok none) :
    ∃ r, util.ssrf.classify_v6 ip = ok r ∧ r.map toV6 = Ssrf.classifyV6 ip.bv := by
  unfold util.ssrf.classify_v6 Ssrf.classifyV6 Ssrf.classifyNativeV6
  rw [e, h]
  simp only [bind_ok]
  refine check (eq_iff_bv _ _) rfl (check (eq_iff_bv _ _) rfl
    (check6 (shl112 _) (by decide) (by decide) rfl (check6 (shl112 _) (by decide) (by decide) rfl
    (check6 (shl112 _) (by decide) (by decide) rfl (check6 (shl112 _) (by decide) (by decide) rfl
    (check6 (shl96 _) (by decide) (by decide) rfl (check6 (shl112 _) (by decide) (by decide) rfl
    (check6 (shl64 _) (by decide) (by decide) rfl (check6 (shl80 _) (by decide) (by decide) rfl
    (check6 (shl80 _) (by decide) (by decide) rfl (check6 (shl112 _) (by decide) (by decide) rfl
    (check6 (shl112 _) (by decide) (by decide) rfl
    (check6 (shl112 _) (by decide) (by decide) rfl ⟨none, rfl, rfl⟩)))))))))))))

theorem classifyV6Refines : Ssrf.Extracted.classifyV6Refines := by
  intro ip
  obtain ⟨o, e, h⟩ := embedded_v4_refines ip
  cases o with
  | none => exact native_refines ip h.symm e
  | some v4 =>
    obtain ⟨r, hr, hm⟩ := classifyV4Refines v4
    unfold util.ssrf.classify_v6 Ssrf.classifyV6
    rw [e, ← h]
    simp only [bind_ok, hr, Option.map_some, ← hm]
    cases r with
    | none => exact ⟨none, rfl, rfl⟩
    | some block => exact ⟨some (.Embedded v4 block), rfl, rfl⟩

end Ssrf.Extracted.Proofs
