import Ssrf.Model
import Ssrf.Spec.Registry

/-! FR-019: which IP addresses are rejected, against the IANA registries. -/
namespace Ssrf.Spec

/-- Project addition to the IPv4 registry: multicast. -/
def multicast4 : Block 32 := ⟨0xE0000000, 4⟩
/-- Project addition to the IPv6 registry: multicast. -/
def multicast6 : Block 128 := ⟨0xFF000000000000000000000000000000, 8⟩

/-- Project addition to the IPv6 registry: deprecated site-local addresses (RFC 3879). -/
def siteLocal6 : Block 128 := ⟨0xFEC00000000000000000000000000000, 10⟩

/-- Deprecated IPv4-compatible form `::a.b.c.d`. -/
def compatible : Block 128 := ⟨0, 96⟩
/-- IPv4-mapped form `::ffff:a.b.c.d`. -/
def mapped : Block 128 := ⟨0xFFFF00000000, 96⟩
/-- IPv4-translated form `::ffff:0:a.b.c.d` (RFC 2765). -/
def translated : Block 128 := ⟨0xFFFF000000000000, 96⟩
/-- NAT64 well-known prefix `64:ff9b::/96`. -/
def nat64 : Block 128 := ⟨0x0064FF9B000000000000000000000000, 96⟩
/-- 6to4 `2002::/16`. -/
def sixToFour : Block 128 := ⟨0x20020000000000000000000000000000, 16⟩

/-- Globally reachable IPv4 rows that are rejected all the same. -/
def overblock4 : List (Block 32) :=
  [⟨0xC0000009, 32⟩, -- 192.0.0.9/32
   ⟨0xC000000A, 32⟩, -- 192.0.0.10/32
   ⟨0xC01FC400, 24⟩, -- 192.31.196.0/24
   ⟨0xC034C100, 24⟩, -- 192.52.193.0/24
   ⟨0xC0AF3000, 24⟩] -- 192.175.48.0/24

/-- Globally reachable IPv6 rows that are rejected all the same. -/
def overblock6 : List (Block 128) :=
  [⟨0x20010001000000000000000000000001, 128⟩, -- 2001:1::1/128
   ⟨0x20010001000000000000000000000002, 128⟩, -- 2001:1::2/128
   ⟨0x20010001000000000000000000000003, 128⟩, -- 2001:1::3/128
   ⟨0x20010003000000000000000000000000, 32⟩, -- 2001:3::/32
   ⟨0x20010004011200000000000000000000, 48⟩, -- 2001:4:112::/48
   ⟨0x20010020000000000000000000000000, 28⟩, -- 2001:20::/28
   ⟨0x20010030000000000000000000000000, 28⟩, -- 2001:30::/28
   ⟨0x2620004F800000000000000000000000, 48⟩] -- 2620:4f:8000::/48

/-- `ip` is judged by the IPv4 address in its low 32 bits. `::` and `::1` are not. -/
def LowEmbedding (ip : BitVec 128) : Prop :=
  ip ≠ 0 ∧ ip ≠ 1 ∧
    (compatible.has ip = true ∨ mapped.has ip = true ∨ translated.has ip = true ∨
      nat64.has ip = true)

/-- `ip` embeds the IPv4 address `v4`. -/
def Embeds (ip : BitVec 128) (v4 : BitVec 32) : Prop :=
  (LowEmbedding ip ∧ v4 = ip.extractLsb' 0 32) ∨
    (sixToFour.has ip = true ∧ v4 = ip.extractLsb' 80 32)

/-- An IPv4 address that is not globally reachable, or multicast, is rejected. -/
def v4NotGlobalRejected : Prop :=
  ∀ ip : BitVec 32, MostSpecific iana4 ip .no ∨ multicast4.has ip = true → classifyV4 ip ≠ none

/-- An IPv4 address of an N/A row is rejected. -/
def v4NotApplicableRejected : Prop :=
  ∀ ip : BitVec 32, MostSpecific iana4 ip .na → classifyV4 ip ≠ none

/-- An IPv6 address that is not globally reachable, or multicast, or site-local, is rejected. The
mapped row is left to `lowEmbeddingDecides`. -/
def v6NotGlobalRejected : Prop :=
  ∀ ip : BitVec 128,
    (MostSpecific iana6 ip .no ∧ mapped.has ip = false) ∨ multicast6.has ip = true ∨
        siteLocal6.has ip = true →
      classifyV6 ip ≠ none

/-- An IPv6 address of an N/A row is rejected, or is 6to4, where `sixToFourDecides` applies. -/
def v6NotApplicableRejected : Prop :=
  ∀ ip : BitVec 128, MostSpecific iana6 ip .na → classifyV6 ip ≠ none ∨ sixToFour.has ip = true

/-- Mapped, compatible, translated and NAT64 addresses get exactly the verdict of the embedded IPv4 address,
with that address and its reason. -/
def lowEmbeddingDecides : Prop :=
  ∀ ip : BitVec 128, LowEmbedding ip →
    classifyV6 ip =
      (classifyV4 (ip.extractLsb' 0 32)).map (V6Block.embedded (ip.extractLsb' 0 32))

/-- A 6to4 address gets exactly the verdict of the embedded IPv4 address. -/
def sixToFourDecides : Prop :=
  ∀ ip : BitVec 128, sixToFour.has ip = true →
    classifyV6 ip =
      (classifyV4 (ip.extractLsb' 80 32)).map (V6Block.embedded (ip.extractLsb' 80 32))

/-- Nothing else is rejected: IPv4. -/
def v4RejectedOnlyIfListed : Prop :=
  ∀ ip : BitVec 32, classifyV4 ip ≠ none →
    MostSpecific iana4 ip .no ∨ MostSpecific iana4 ip .na ∨ multicast4.has ip = true ∨
      overblock4.any (·.has ip) = true

/-- Nothing else is rejected: IPv6. -/
def v6RejectedOnlyIfListed : Prop :=
  ∀ ip : BitVec 128, classifyV6 ip ≠ none →
    MostSpecific iana6 ip .no ∨ MostSpecific iana6 ip .na ∨ multicast6.has ip = true ∨
      siteLocal6.has ip = true ∨
      overblock6.any (·.has ip) = true ∨ ∃ v4, Embeds ip v4 ∧ classifyV4 v4 ≠ none

/-- Every listed over-block is a globally reachable registry row, and every address in it is
rejected. -/
def overblocksAreReal : Prop :=
  (∀ b ∈ overblock4, ⟨b, .yes⟩ ∈ iana4 ∧ ∀ ip, b.has ip = true → classifyV4 ip ≠ none) ∧
    (∀ b ∈ overblock6, ⟨b, .yes⟩ ∈ iana6 ∧ ∀ ip, b.has ip = true → classifyV6 ip ≠ none)

theorem v4NotGlobalRejected_witness :
    MostSpecific iana4 0x7F000001 .no ∧ multicast4.has 0xE0000001 = true := by
  unfold MostSpecific; decide

theorem v4NotApplicableRejected_witness : MostSpecific iana4 0xC0586301 .na := by
  unfold MostSpecific; decide

theorem v6NotGlobalRejected_witness :
    MostSpecific iana6 1 .no ∧ mapped.has 1 = false ∧
      multicast6.has 0xFF020000000000000000000000000001 = true ∧
      siteLocal6.has 0xFEC00000000000000000000000000001 = true := by
  unfold MostSpecific; decide

theorem v6NotApplicableRejected_witness :
    MostSpecific iana6 0x20010000000000000000000000000001 .na := by
  unfold MostSpecific; decide

/-- `64:ff9b::7f00:1` (NAT64) and `::ffff:0:7f00:1` (translated) are rejected,
`::ffff:0:808:808` is allowed. -/
theorem lowEmbeddingDecides_witness :
    LowEmbedding 0x0064FF9B00000000000000007F000001 ∧
      classifyV6 0x0064FF9B00000000000000007F000001 ≠ none ∧
      LowEmbedding 0xFFFF00007F000001 ∧ classifyV6 0xFFFF00007F000001 ≠ none ∧
      LowEmbedding 0xFFFF000008080808 ∧ classifyV6 0xFFFF000008080808 = none := by
  unfold LowEmbedding; decide

/-- `2002:7f00:1::` is rejected, `2002:808:808::` is allowed. -/
theorem sixToFourDecides_witness :
    sixToFour.has 0x20027F00000100000000000000000000 = true ∧
      classifyV6 0x20027F00000100000000000000000000 ≠ none ∧
      classifyV6 0x20020808080800000000000000000000 = none := by
  decide

theorem v4RejectedOnlyIfListed_witness : classifyV4 0x0A000001 ≠ none := by decide

theorem v6RejectedOnlyIfListed_witness : classifyV6 1 ≠ none := by decide

/-- Addresses other than the prefix: `192.31.196.1` and `2620:4f:8000::1`. -/
theorem overblocksAreReal_witness :
    (⟨0xC01FC400, 24⟩ ∈ overblock4 ∧ Block.has ⟨0xC01FC400, 24⟩ (0xC01FC401 : BitVec 32) = true) ∧
      (⟨0x2620004F800000000000000000000000, 48⟩ ∈ overblock6 ∧
        Block.has ⟨0x2620004F800000000000000000000000, 48⟩
          (0x2620004F800000000000000000000001 : BitVec 128) = true) := by
  decide

end Ssrf.Spec
