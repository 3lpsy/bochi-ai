# Virtual-key API contracts

The [Bochi key contracts](src/native/) identify a key by `key_id`. Issuance and rotation return its ID, version and one-time `secret`. The console reads key metadata and current-month spend in microdollars. A change, rotation or revocation supplies the version the operator observed.

Every key read carries a derived `status` (`active`, `disabled`, `expired`, `revoked`; revocation wins, then expiry, then disable) and a `secret_hint` such as `sk-…91c2`, recorded whenever a bearer is minted. `GET /api/admin/keys` returns [list rows](src/native/list.rs) with current-month `spend_micros`, the effective `budget_limit_micros` and `last_used_at`, and filters by `team_id` and `status`.

`POST /api/admin/keys` requires an existing team and explicit model grants. An empty list grants no models. An explicit wildcard grants the owning team’s allowed models. Optional limits use integer microdollars. Omitting a field on update keeps its value. Team, model grants, alias and blocked status reject null. Send an empty array to revoke every model grant. Sending null clears an optional limit, budget, owner or expiration.

### Managed credentials

An administrator can reconcile a key using `PUT /api/admin/keys/{key_id}/credential`. Before issuing it, a caller stores the ID and bearer in its secret manager. Generate each independently from 32 cryptographically random bytes encoded as unpadded base64url. Prefix the ID with `vk-` and the bearer with `sk-`. The gateway checks the canonical encoding and rejects an all-zero value. The caller supplies the cryptographic randomness.

| Operation | Body | Successful status |
| --- | --- | --- |
| Create | `{"version":0,"secret":"<new bearer>","data":{"team_id":"ops","models":["chat"]}}` | 201 |
| Rotate | `{"version":17,"secret":"<new bearer>"}` | 200 |
| Transfer an existing key and rotate | `{"version":17,"secret":"<new bearer>","previous_secret":"<current bearer>"}` | 200 |

A successful response contains `key_id`, `version` and `credential_fingerprint`. The individual key's admin GET returns the same fingerprint alongside its metadata, or null for a legacy key without a binding. Compute it as lowercase hexadecimal SHA-256 over the ASCII string `bochi:virtual-key:v1:` followed by the lowercase hexadecimal SHA-256 of the entire bearer, including its prefix.

After an uncertain response, retry the same request. While its committed revision is current, the gateway returns 200 with that revision. A collision, conflicting edit, failed custody check or revoked key returns 409. Inspect the key and its fingerprint before deciding how to reconcile a conflict. Transferring an existing key preserves its ID, grants and spend history. A revoked key keeps its ID permanently.

The [compatibility routes](../../routes/src/access.rs) accept the LiteLLM key reference and duration formats. A legacy issue or rotation includes the credential hash under both historical field names. Bochi never returns a bearer on lookup.
