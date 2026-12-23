import Ssrf.Model

/-! FR-019: which host names are rejected. -/
namespace Ssrf.Spec

/-- The names FR-019 rejects, written for a lower-case name without trailing dots. -/
def Listed (name : List Char) : Prop :=
  (∃ s ∈ ["localhost", "localhost.localdomain", "127.0.0.1", "::1", "[::1]",
      "metadata.google.internal", "169.254.169.254", "metadata", "metadata.azure.com"],
    name = s.toList) ∨
  (∃ s ∈ [".local", ".localhost", ".internal", ".intranet", ".corp", ".home", ".lan"],
    s.toList <:+ name)

/-- Trailing root-label dots do not change the verdict. -/
def hostTrailingDots : Prop :=
  ∀ (host : List Char) (k : Nat),
    classifyHost (host ++ List.replicate k '.') = classifyHost host

/-- ASCII case does not change the verdict. -/
def hostAsciiCase : Prop :=
  ∀ host : List Char, classifyHost (host.map Char.toLower) = classifyHost host

/-- A canonical name is rejected exactly when it is listed. -/
def hostRejectedIffListed : Prop :=
  ∀ host : List Char, host.map Char.toLower = host → host.getLast? ≠ some '.' →
    (classifyHost host ≠ none ↔ Listed host)

theorem hostTrailingDots_witness : classifyHost "localhost..".toList ≠ none := by decide

theorem hostAsciiCase_witness : classifyHost "LocalHost".toList ≠ none := by decide

/-- Both sides of the equivalence occur: a listed and an unlisted canonical name. -/
theorem hostRejectedIffListed_witness :
    ("db.internal".toList.map Char.toLower = "db.internal".toList ∧
      "db.internal".toList.getLast? ≠ some '.' ∧ classifyHost "db.internal".toList ≠ none) ∧
    ("example.com".toList.map Char.toLower = "example.com".toList ∧
      "example.com".toList.getLast? ≠ some '.' ∧ classifyHost "example.com".toList = none) := by
  decide

end Ssrf.Spec
