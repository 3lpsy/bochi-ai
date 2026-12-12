# bochi-ai-guards

Pure authorization checks shared by the administration API and inference path. `is_administrator` checks the console role. `effective_models` intersects the key and team grants, and `is_model_allowed` recognizes the wildcard on the resulting grant.

The access service loads the current key and team before calling these checks. It repeats the grant check inside the SQLite transaction that reserves spend. A cached login or an already-open WebSocket cannot override a revoked grant.
