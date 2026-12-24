import Lean.Data.Json
import Ssrf.Model
import Ssrf.Spec.Registry

open Lean Ssrf

def v4Name : V4Block → String
  | .privateUse => "Private" | .loopback => "Loopback" | .linkLocal => "LinkLocal"
  | .broadcast => "Broadcast" | .documentation => "Documentation" | .multicast => "Multicast"
  | .reserved => "Reserved" | .ietfProtocol => "IetfProtocol"
  | .sixToFourRelay => "SixToFourRelay" | .benchmarking => "Benchmarking"
  | .sharedAddress => "SharedAddress" | .as112 => "As112" | .amt => "Amt"
  | .as112Direct => "As112Direct" | .thisNetwork => "ThisNetwork"

def v4Rule : V4Block → String × Option String
  | .privateUse => ("Private IP address", some "RFC 1918")
  | .loopback => ("Loopback address", none)
  | .linkLocal => ("Link-local address", some "169.254.0.0/16")
  | .broadcast => ("Broadcast address", none)
  | .documentation => ("Documentation IP", some "RFC 5737")
  | .multicast => ("Multicast address", some "224.0.0.0/4")
  | .reserved => ("Reserved address", some "240.0.0.0/4")
  | .ietfProtocol => ("IETF protocol assignment address", some "192.0.0.0/24")
  | .sixToFourRelay => ("6to4 relay anycast address", some "192.88.99.0/24")
  | .benchmarking => ("Benchmarking address", some "198.18.0.0/15")
  | .sharedAddress => ("Carrier-grade NAT address", some "100.64.0.0/10")
  | .as112 => ("AS112-v4 address", some "192.31.196.0/24")
  | .amt => ("AMT address", some "192.52.193.0/24")
  | .as112Direct => ("Direct Delegation AS112 Service address", some "192.175.48.0/24")
  | .thisNetwork => ("0.0.0.0/8 range", none)

def verdict (block : String) (rule : String × Option String) (embedded : Option (BitVec 32)) : Json :=
  Json.mkObj [("block", Json.str block), ("label", Json.str rule.1),
    ("range", (rule.2.map Json.str).getD Json.null),
    ("embedded_v4", (embedded.map (toJson ·.toNat)).getD Json.null)]

def v4Verdict (ip : BitVec 32) : Json :=
  ((classifyV4 ip).map fun b => verdict (v4Name b) (v4Rule b) none).getD Json.null

def v6Verdict (ip : BitVec 128) : Json :=
  let native (name label : String) (range : Option String) := verdict name (label, range) none
  match classifyV6 ip with
  | none => Json.null
  | some (.embedded v4 b) => verdict (v4Name b) (v4Rule b) (some v4)
  | some .loopback => native "Loopback" "IPv6 loopback address" none
  | some .unspecified => native "Unspecified" "IPv6 unspecified address" none
  | some .linkLocal => native "LinkLocal" "IPv6 link-local address" (some "fe80::/10")
  | some .siteLocal => native "SiteLocal" "IPv6 site-local address" (some "fec0::/10")
  | some .uniqueLocal => native "UniqueLocal" "IPv6 unique local address" (some "fc00::/7")
  | some .ietfProtocol =>
    native "IetfProtocol" "IPv6 IETF Protocol Assignments address" (some "2001::/23, RFC 6890")
  | some .documentation => native "Documentation" "IPv6 documentation address" (some "2001:db8::/32")
  | some .discardOnly => native "DiscardOnly" "IPv6 discard-only address" (some "100::/64")
  | some .dummyPrefix => native "DummyPrefix" "IPv6 dummy prefix address" (some "100:0:0:1::/64")
  | some .nat64Local => native "Nat64Local" "IPv6 NAT64 local-use address" (some "64:ff9b:1::/48")
  | some .as112Direct =>
    native "As112Direct" "IPv6 Direct Delegation AS112 Service address" (some "2620:4f:8000::/48")
  | some .documentation2 => native "Documentation2" "IPv6 documentation address" (some "3fff::/20")
  | some .segmentRouting => native "SegmentRouting" "IPv6 segment routing address" (some "5f00::/16")
  | some .multicast => native "Multicast" "IPv6 multicast address" (some "ff00::/8")

def hexDigit (c : Char) : Except String Nat :=
  if '0' ≤ c ∧ c ≤ '9' then pure (c.toNat - '0'.toNat)
  else if 'a' ≤ c ∧ c ≤ 'f' then pure (c.toNat - 'a'.toNat + 10)
  else throw s!"not a lowercase hex digit: {c}"

def parseV6 (s : String) : Except String (BitVec 128) := do
  if s.length != 32 then throw "an IPv6 address is 32 hex digits"
  let n ← s.toList.foldlM (fun acc c => return acc * 16 + (← hexDigit c)) 0
  return BitVec.ofNat 128 n

def showV6 (ip : BitVec 128) : String :=
  let digits := Nat.toDigits 16 ip.toNat
  String.ofList (List.replicate (32 - digits.length) '0' ++ digits)

def parseV4 (n : Nat) : Except String (BitVec 32) :=
  if n < 2 ^ 32 then pure (BitVec.ofNat 32 n) else throw "an IPv4 address is below 2^32"

def parseAddr (j : Json) : Except String Addr :=
  match j.getObjValAs? Nat "v4" with
  | .ok n => Addr.v4 <$> parseV4 n
  | .error _ => do Addr.v6 <$> parseV6 (← j.getObjValAs? String "v6")

def showAddr : Addr → Json
  | .v4 ip => Json.mkObj [("v4", toJson ip.toNat)]
  | .v6 ip => Json.mkObj [("v6", Json.str (showV6 ip))]

/-- Run-length encoding of `classifyV4` over `next, next + 1, …` (`left` addresses). -/
def runs (left next : Nat) (block : Option V4Block) (len : Nat) (acc : Array Json) : Array Json :=
  let push := acc.push (Json.arr #[toJson len, (block.map (Json.str ∘ v4Name)).getD Json.null])
  match left with
  | 0 => push
  | left + 1 =>
    let b := classifyV4 (BitVec.ofNat 32 next)
    if b = block then runs left (next + 1) block (len + 1) acc
    else runs left (next + 1) b 1 push

def v4Runs (octet : Nat) : Except String Json := do
  if octet > 255 then throw "octet is 0..255"
  let start := octet * 2 ^ 24
  return Json.arr (runs (2 ^ 24 - 1) (start + 1) (classifyV4 (BitVec.ofNat 32 start)) 1 #[])

def reachName : Spec.Reach → String
  | .yes => "yes" | .no => "no" | .na => "na"

def registry : Json :=
  let row {n : Nat} (pfx : BitVec n → Json) (r : Spec.Row n) :=
    Json.mkObj [("prefix", pfx r.block.pfx), ("len", toJson r.block.len),
      ("reach", Json.str (reachName r.reach))]
  Json.mkObj [
    ("v4", Json.arr (Spec.iana4.map (row (toJson ·.toNat))).toArray),
    ("v6", Json.arr (Spec.iana6.map (row (Json.str ∘ showV6))).toArray)]

def hostVerdict (host : String) : Json :=
  match classifyHost host.toList with
  | none => Json.null
  | some b =>
    let (name, label) := match b with
      | .localhost => ("Localhost", "Localhost domain")
      | .internalTld => ("InternalTld", "Internal domain TLD")
      | .metadata => ("Metadata", "Cloud metadata domain")
    Json.mkObj [("block", Json.str name), ("label", Json.str label)]

def handle : String → Json → Except String Json
  | "classify_v4", input => do return v4Verdict (← parseV4 (← input.getObjValAs? Nat "ip"))
  | "classify_v6", input => do return v6Verdict (← parseV6 (← input.getObjValAs? String "ip"))
  | "v4_runs", input => do v4Runs (← input.getObjValAs? Nat "octet")
  | "host", input => do return hostVerdict (← input.getObjValAs? String "host")
  | "resolve", input => do
    let addrs ← (← input.getObjValAs? (Array Json) "addrs").toList.mapM parseAddr
    return ((resolve addrs).map fun safe => Json.arr (safe.map showAddr).toArray).getD Json.null
  | "registry", _ => pure registry
  | op, _ => throw s!"unknown op: {op}"

/-- Answers one request line `{"op": ..., "input": ...}` with `{"ok": ...}` or `{"error": ...}`. -/
def respond (line : String) : Json :=
  let result : Except String Json := do
    let req ← Json.parse line
    let op ← req.getObjValAs? String "op"
    handle op ((req.getObjVal? "input").toOption.getD Json.null)
  match result with
  | .ok out => Json.mkObj [("ok", out)]
  | .error err => Json.mkObj [("error", Json.str err)]

partial def serve (stdin stdout : IO.FS.Stream) : IO Unit := do
  let line ← stdin.getLine
  if line.isEmpty then return
  stdout.putStrLn (respond line).compress
  stdout.flush
  serve stdin stdout

def main : IO Unit := do
  serve (← IO.getStdin) (← IO.getStdout)
