# Oracle protocol

`lake build` in `formal/` produces `formal/.lake/build/bin/oracle`. It reads one JSON request per
line on stdin and writes one reply per line on stdout, flushed, until EOF.

```
-> {"op": "<name>", "input": <value>}
<- {"ok": <value>}
<- {"error": "<text>"}          unknown op or malformed input
```

## Encodings

| Value | JSON |
|---|---|
| IPv4 address | number, `u32::from(ip)` |
| IPv6 address | string of exactly 32 lowercase hex digits, `format!("{:032x}", u128::from(ip))` |
| Address in a list | `{"v4": <number>}` or `{"v6": "<hex>"}` |

A **verdict** is `null` when the address is allowed, otherwise:

```json
{"block": "Private", "label": "Private IP address", "range": "RFC 1918", "embedded_v4": null}
```

- `block`: variant name. IPv4: `Private`, `Loopback`, `LinkLocal`, `Broadcast`, `Documentation`,
  `Multicast`, `Reserved`, `IetfProtocol`, `SixToFourRelay`, `Benchmarking`, `SharedAddress`,
  `As112`, `Amt`, `As112Direct`, `ThisNetwork`. Native IPv6: `Loopback`, `Unspecified`,
  `LinkLocal`, `SiteLocal`, `UniqueLocal`, `IetfProtocol`, `Documentation`, `DiscardOnly`, `DummyPrefix`,
  `Nat64Local`, `As112Direct`, `Documentation2`, `SegmentRouting`, `Multicast`.
- `label`, `range`: the texts of the Rust `SsrfRule`; `range` may be `null`.
- `embedded_v4`: for an IPv6 address judged by its embedded IPv4 address (mapped, compatible,
  translated (`::ffff:0:a.b.c.d`), NAT64, 6to4), that address as a number; `block`, `label`, `range` are then the IPv4 ones.

The `Display` text of the Rust rejection is
`"{label} not allowed: {ip}"` plus `" ({range})"` when `range` is not `null`, where `ip` is
`embedded_v4` when present, otherwise the input address.

## Ops

| Op | Input | `ok` value |
|---|---|---|
| `classify_v4` | `{"ip": <u32>}` | verdict |
| `classify_v6` | `{"ip": "<hex>"}` | verdict |
| `v4_runs` | `{"octet": 0..255}` | `[[<length>, <block or null>], ...]`, maximal runs of equal `block` over `octet.0.0.0` to `octet.255.255.255`, ascending; lengths sum to 16777216 |
| `host` | `{"host": "<ASCII host>"}` | `null`, or `{"block": "Localhost" \| "InternalTld" \| "Metadata", "label": "..."}` |
| `resolve` | `{"addrs": [<address>, ...]}` | `null` when no address is allowed (`NoPublicAddress`), otherwise the allowed addresses in input order |
| `registry` | `null` | `{"v4": [{"prefix": <u32>, "len": n, "reach": "yes" \| "no" \| "na"}], "v6": [{"prefix": "<hex>", ...}]}`, the IANA rows of `Ssrf/Spec/Registry.lean` |

`v4_runs` takes about 3.5 s of CPU per octet (about 15 minutes for the whole range on one core);
run several oracle processes.

`host` expects the string of `url::Host::Domain` (already ASCII); the model folds ASCII case only.
An IP literal in a URL reaches Rust as `Ipv4`/`Ipv6`, not as a host name.
