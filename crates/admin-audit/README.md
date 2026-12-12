# bochi-ai-admin-audit

The administrator guard binds one operation to the current request. Each visible edit appends its resource ID and revision using the same transaction as the write. The operation records its start and HTTP outcome separately so interrupted requests and rolled-back edits can be distinguished. The ledger never stores request bodies, headers, query strings or record values.

Reading or restoring a request capture records the administrator and capture ID before content is disclosed. The finished operation carries the HTTP outcome. Capture access has no configuration revision.
