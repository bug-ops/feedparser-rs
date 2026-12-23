import Proofs.Refines

/-! Read by `check-axioms.sh`: restates each theorem at its approved type and lists its axioms. -/

example : Ssrf.Extracted.classifyV4Refines := Ssrf.Extracted.Proofs.classifyV4Refines
example : Ssrf.Extracted.classifyV6Refines := Ssrf.Extracted.Proofs.classifyV6Refines

#print axioms Ssrf.Extracted.Proofs.classifyV4Refines
#print axioms Ssrf.Extracted.Proofs.classifyV6Refines
