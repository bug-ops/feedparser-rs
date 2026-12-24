/-!
Executable model of the SSRF classifier (`util/ssrf.rs`) and of the resolver filter
(`http/resolver.rs`). Every function returns the reason of a rejection, `none` meaning allowed.
The order of the checks is the order of the code.
-/
namespace Ssrf

/-- Why an IPv4 address is rejected. -/
inductive V4Block where
  | privateUse | loopback | linkLocal | broadcast | documentation | multicast | reserved
  | ietfProtocol | sixToFourRelay | benchmarking | sharedAddress | as112 | amt | as112Direct
  | thisNetwork
deriving DecidableEq, Repr

/-- Why an IPv6 address is rejected. `embedded` carries the IPv4 address that decided. -/
inductive V6Block where
  | embedded (v4 : BitVec 32) (block : V4Block)
  | loopback | unspecified | linkLocal | siteLocal | uniqueLocal | ietfProtocol | documentation
  | discardOnly | dummyPrefix | nat64Local | as112Direct | documentation2 | segmentRouting
  | multicast
deriving DecidableEq, Repr

def v4In (ip pfx : BitVec 32) (len : Nat) : Bool := (ip ^^^ pfx) >>> (32 - len) == 0

def v6In (ip pfx : BitVec 128) (len : Nat) : Bool := (ip ^^^ pfx) >>> (128 - len) == 0

def classifyV4 (ip : BitVec 32) : Option V4Block :=
  if v4In ip 0x0A000000 8 then some .privateUse
  else if v4In ip 0xAC100000 12 then some .privateUse
  else if v4In ip 0xC0A80000 16 then some .privateUse
  else if v4In ip 0x7F000000 8 then some .loopback
  else if v4In ip 0xA9FE0000 16 then some .linkLocal
  else if ip == 0xFFFFFFFF then some .broadcast
  else if v4In ip 0xC0000200 24 then some .documentation
  else if v4In ip 0xC6336400 24 then some .documentation
  else if v4In ip 0xCB007100 24 then some .documentation
  else if v4In ip 0xE0000000 4 then some .multicast
  else if v4In ip 0xF0000000 4 then some .reserved
  else if v4In ip 0xC0000000 24 then some .ietfProtocol
  else if v4In ip 0xC0586300 24 then some .sixToFourRelay
  else if v4In ip 0xC6120000 15 then some .benchmarking
  else if v4In ip 0x64400000 10 then some .sharedAddress
  else if v4In ip 0xC01FC400 24 then some .as112
  else if v4In ip 0xC034C100 24 then some .amt
  else if v4In ip 0xC0AF3000 24 then some .as112Direct
  else if v4In ip 0x00000000 8 then some .thisNetwork
  else none

/-- The IPv4 address that decides for `ip`: compatible, mapped, translated, NAT64 and 6to4 forms. -/
def embeddedV4 (ip : BitVec 128) : Option (BitVec 32) :=
  if ip == 0 || ip == 1 then none
  else if v6In ip 0 96 then some (ip.extractLsb' 0 32)
  else if v6In ip 0xFFFF00000000 96 then some (ip.extractLsb' 0 32)
  else if v6In ip 0xFFFF000000000000 96 then some (ip.extractLsb' 0 32)
  else if v6In ip (0x0064FF9B#128 <<< 96) 96 then some (ip.extractLsb' 0 32)
  else if v6In ip (0x2002#128 <<< 112) 16 then some (ip.extractLsb' 80 32)
  else none

def classifyNativeV6 (ip : BitVec 128) : Option V6Block :=
  if ip == 1 then some .loopback
  else if ip == 0 then some .unspecified
  else if v6In ip (0xFE80#128 <<< 112) 10 then some .linkLocal
  else if v6In ip (0xFEC0#128 <<< 112) 10 then some .siteLocal
  else if v6In ip (0xFC00#128 <<< 112) 7 then some .uniqueLocal
  else if v6In ip (0x2001#128 <<< 112) 23 then some .ietfProtocol
  else if v6In ip (0x20010DB8#128 <<< 96) 32 then some .documentation
  else if v6In ip (0x0100#128 <<< 112) 64 then some .discardOnly
  else if v6In ip (0x0100000000000001#128 <<< 64) 64 then some .dummyPrefix
  else if v6In ip (0x0064FF9B0001#128 <<< 80) 48 then some .nat64Local
  else if v6In ip (0x2620004F8000#128 <<< 80) 48 then some .as112Direct
  else if v6In ip (0x3FFF#128 <<< 112) 20 then some .documentation2
  else if v6In ip (0x5F00#128 <<< 112) 16 then some .segmentRouting
  else if v6In ip (0xFF00#128 <<< 112) 8 then some .multicast
  else none

def classifyV6 (ip : BitVec 128) : Option V6Block :=
  match embeddedV4 ip with
  | some v4 => (classifyV4 v4).map (.embedded v4)
  | none => classifyNativeV6 ip

/-- A resolved address. -/
inductive Addr where
  | v4 (ip : BitVec 32)
  | v6 (ip : BitVec 128)
deriving DecidableEq, Repr

def Addr.allowed : Addr → Bool
  | .v4 ip => (classifyV4 ip).isNone
  | .v6 ip => (classifyV6 ip).isNone

def filterSafe (addrs : List Addr) : List Addr := addrs.filter Addr.allowed

/-- The resolver: `none` is the `NoPublicAddress` error. -/
def resolve (addrs : List Addr) : Option (List Addr) :=
  let safe := filterSafe addrs
  if safe.isEmpty then none else some safe

/-- Why a host name is rejected. -/
inductive HostBlock where
  | localhost | internalTld | metadata
deriving DecidableEq, Repr

def localhostVariants : List (List Char) :=
  ["localhost", "localhost.localdomain", "127.0.0.1", "::1", "[::1]"].map String.toList

def internalTlds : List (List Char) :=
  [".local", ".localhost", ".internal", ".intranet", ".corp", ".home", ".lan"].map String.toList

def metadataDomains : List (List Char) :=
  ["metadata.google.internal", "169.254.169.254", "metadata", "metadata.azure.com"].map
    String.toList

/-- ASCII lower case, then every trailing dot removed. -/
def normalizeHost (host : List Char) : List Char :=
  ((host.map Char.toLower).reverse.dropWhile (· == '.')).reverse

def classifyHost (host : List Char) : Option HostBlock :=
  let name := normalizeHost host
  if localhostVariants.contains name then some .localhost
  else if internalTlds.any (·.isSuffixOf name) then some .internalTld
  else if metadataDomains.contains name then some .metadata
  else none

end Ssrf
