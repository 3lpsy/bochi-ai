# view-gateway

[Routes](../routes) mounts `Settings` at `/settings`. The page edits the singleton `gateway` settings record through [client-records](../client-records) on the kit's form page: request-log and usage retention, optional body capture with archive and deletion ages, telemetry export, credential expiry warnings, quota polling and refresh-failure alerts. `SettingsDraft` checks each number against the server's ranges before saving.

Models live in [view-models](../view-models), providers in [view-providers](../view-providers) and policies in [view-policies](../view-policies).
