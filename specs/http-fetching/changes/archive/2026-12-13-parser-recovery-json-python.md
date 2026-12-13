---
tags:
  - sdd
  - delta
created: 2026-12-13
status: permanent
related:
  - "[[http-fetching/spec]]"
---

# Delta: parser-recovery-json-python (http-fetching)

> [!info]
> Merged into the spec. Change set: #681.

## ADDED

(none)

## MODIFIED

### TLS

Old:

~~~text
TLS uses `rustls`.
~~~

New:

~~~text
TLS uses `rustls` (0.23.48 or newer in the lock file) with `aws-lc-rs`, which offers the hybrid
`X25519MLKEM768` key exchange first (#681). Classical peers and Web PKI signatures remain a recorded
post-quantum risk (#692).
~~~

## REMOVED

(none)

## Deviations

(none)
