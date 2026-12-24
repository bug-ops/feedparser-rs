import Generated.Funs
import Ssrf.Model

/-!
L3 of FR-019: the classifier extracted from `util/ssrf.rs` is the model the L2 statements are
about. The two translations below are part of the statement: each variant of the Rust enum is
read as the model's variant of the same meaning.
-/
namespace Ssrf.Extracted

open Aeneas Aeneas.Std Result
open feedparser_rs

/-- The model's reason for an IPv4 variant of the code. -/
def toV4 : util.ssrf.V4Block → Ssrf.V4Block
  | .Private => .privateUse
  | .Loopback => .loopback
  | .LinkLocal => .linkLocal
  | .Broadcast => .broadcast
  | .Documentation => .documentation
  | .Multicast => .multicast
  | .Reserved => .reserved
  | .IetfProtocol => .ietfProtocol
  | .SixToFourRelay => .sixToFourRelay
  | .Benchmarking => .benchmarking
  | .SharedAddress => .sharedAddress
  | .As112 => .as112
  | .Amt => .amt
  | .As112Direct => .as112Direct
  | .ThisNetwork => .thisNetwork

/-- The model's reason for an IPv6 variant of the code. -/
def toV6 : util.ssrf.V6Block → Ssrf.V6Block
  | .Embedded v4 block => .embedded v4.bv (toV4 block)
  | .Loopback => .loopback
  | .Unspecified => .unspecified
  | .LinkLocal => .linkLocal
  | .SiteLocal => .siteLocal
  | .UniqueLocal => .uniqueLocal
  | .IetfProtocol => .ietfProtocol
  | .Documentation => .documentation
  | .DiscardOnly => .discardOnly
  | .DummyPrefix => .dummyPrefix
  | .Nat64Local => .nat64Local
  | .As112Direct => .as112Direct
  | .Documentation2 => .documentation2
  | .SegmentRouting => .segmentRouting
  | .Multicast => .multicast

/-- The extracted `classify_v4` never fails and returns the model's verdict, reason included. -/
def classifyV4Refines : Prop :=
  ∀ ip : Std.U32, ∃ r, util.ssrf.classify_v4 ip = ok r ∧ r.map toV4 = Ssrf.classifyV4 ip.bv

/-- The extracted `classify_v6` never fails and returns the model's verdict, reason and embedded
address included. -/
def classifyV6Refines : Prop :=
  ∀ ip : Std.U128, ∃ r, util.ssrf.classify_v6 ip = ok r ∧ r.map toV6 = Ssrf.classifyV6 ip.bv

end Ssrf.Extracted
