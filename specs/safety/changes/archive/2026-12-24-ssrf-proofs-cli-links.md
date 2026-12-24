---
tags:
  - sdd
  - delta
created: 2026-12-24
status: permanent
related:
  - "[[safety/spec]]"
---

# Delta: ssrf-proofs-cli-links (safety)

> [!info]
> Merged into the spec. Change set: #748, #759, #760.

## ADDED

### FR-019

WHEN an IP address is validated (URL literal or resolved address) THE SYSTEM SHALL judge it against
the IANA IPv4 and IPv6 Special-Purpose Address Registries (retrieved 2026-12-23) by the most
specific row that contains it, and return the reason of a rejection (`SsrfRule`):

1. An address whose row is not globally reachable, any multicast address and any site-local address
   (`fec0::/10`), is rejected, except IPv4-mapped addresses, which clause 3 judges.
2. An address whose row is `N/A` or empty is rejected, or is 6to4 and judged by clause 3.
3. An IPv4-mapped, IPv4-compatible (except `::` and `::1`), IPv4-translated (`::ffff:0:0:0/96`),
   NAT64 (`64:ff9b::/96`) or 6to4 (`2002::/16`) address is rejected exactly when the embedded IPv4
   address is, with that address and its reason.
4. Every address of the following globally reachable rows is rejected, and nothing else beyond
   clauses 1 to 3 is: 192.0.0.9/32, 192.0.0.10/32,
   192.31.196.0/24, 192.52.193.0/24, 192.175.48.0/24, 2001:1::1/128, 2001:1::2/128,
   2001:1::3/128, 2001:3::/32, 2001:4:112::/48, 2001:20::/28, 2001:30::/28, 2620:4f:8000::/48.

**Priority**: must
**Formal**: policy
**Formal target**: L2

### FR-020

WHEN a host name is validated THE SYSTEM SHALL ignore ASCII case and trailing dots and reject it
exactly when the resulting name is `localhost`, `localhost.localdomain`, `127.0.0.1`, `::1`,
`[::1]`, `metadata.google.internal`, `169.254.169.254`, `metadata` or `metadata.azure.com`, or
ends in `.local`, `.localhost`, `.internal`, `.intranet`, `.corp`, `.home` or `.lan`.

**Priority**: must
**Formal**: policy
**Formal target**: L2

### FR-021

WHEN a host name is resolved for a connection THE SYSTEM SHALL pass on an address if and only if it
is a resolved address that FR-019 allows, keeping the resolution order, and SHALL fail with
`NoPublicAddress` when no address remains.

**Priority**: must
**Formal**: invariant
**Formal target**: L2

## MODIFIED

### FR-008 (address ranges)

Old:

~~~text
IPv4-mapped, IPv4-compatible and NAT64 embeddings and other IANA special-purpose blocks. The
reason is a typed `SsrfRejection` (rule enum `SsrfRule`)
~~~

New:

~~~text
site-local `fec0::/10`, IPv4-mapped, IPv4-compatible, IPv4-translated, NAT64 and 6to4 embeddings
and other IANA special-purpose blocks, exactly as in FR-019; host names as in FR-020. The
reason is a typed `SsrfRejection` (rule struct `SsrfRule`)
~~~

### FR-010 (inherited authors)

Old:

~~~text
Entries with their own authors are unaffected. `skipdays`
~~~

New:

~~~text
Entries with their own authors are unaffected. JSON Feed author URLs are resolved first, so the cap
counts resolved bytes. `skipdays`
~~~

### Section 9

Old:

~~~text
6to4 `2002::/16` embedded IPv4 is not unwrapped (documented in `util/ssrf.rs`).
~~~

New:

~~~text
FR-019 to FR-021 are formalized in `formal/` (Lean model, statements, proofs, `trace.yaml`);
  `formal/Extracted/` adds the L3 proof that `classify_v4` and `classify_v6`, extracted with Charon
  and Aeneas, equal the model.
~~~

## Deviations

- Site-local `fec0::/10` and IPv4-translated addresses were added to FR-019 after the first statement approval; the statements were approved again.
