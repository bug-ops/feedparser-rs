import Ssrf.Model

/-! FR-020: which resolved addresses the resolver hands to the connection. -/
namespace Ssrf.Spec

/-- The classifier of FR-018 gives no reason to reject the address. -/
def Allowed : Addr → Prop
  | .v4 ip => classifyV4 ip = none
  | .v6 ip => classifyV6 ip = none

/-- An address is in the output exactly when it is in the input and is allowed. -/
def resolverKeepsExactlyAllowed : Prop :=
  ∀ (addrs : List Addr) (a : Addr), a ∈ filterSafe addrs ↔ a ∈ addrs ∧ Allowed a

/-- The output keeps the input order. -/
def resolverKeepsOrder : Prop :=
  ∀ addrs : List Addr, (filterSafe addrs).Sublist addrs

/-- Resolution fails exactly when no input address is allowed. -/
def resolverFailsIffNoneAllowed : Prop :=
  ∀ addrs : List Addr, resolve addrs = none ↔ ∀ a ∈ addrs, ¬ Allowed a

/-- A successful resolution returns the filtered list, which is not empty. -/
def resolverReturnsFiltered : Prop :=
  ∀ addrs out : List Addr, resolve addrs = some out → out = filterSafe addrs ∧ out ≠ []

/-- `[8.8.8.8, 127.0.0.1]` resolves to `[8.8.8.8]`; `[127.0.0.1]` fails. -/
theorem resolver_witness :
    resolve [.v4 0x08080808, .v4 0x7F000001] = some [.v4 0x08080808] ∧
      resolve [.v4 0x7F000001] = none := by
  decide

end Ssrf.Spec
