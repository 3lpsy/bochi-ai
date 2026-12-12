# Virtual-key handlers

The [native endpoints](src/native.rs) serve the operator console. They require a gateway administrator and separate a key ID, observed version and one-time bearer. The [key table](src/list.rs) joins each page with spend, budget caps and the last retained request. Issuance requires an existing team. Key changes verify ownership and budgets before committing.

[Managed credential writes](src/credential.rs) accept an administrator-supplied bearer for automation. They return a public fingerprint and the committed revision. The [wire reference](../wire-keys/README.md#managed-credentials) covers replay and ownership transfer.

[LiteLLM key handlers](src/keys.rs) translate legacy references, nullable fields, default-team provisioning and duplicated digest fields. Both APIs call the [key service](../access/src/key_management.rs), which writes the hashed binding and version in one transaction. Revocation keeps the key record for historical spend.
