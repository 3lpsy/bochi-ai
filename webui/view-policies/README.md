# view-policies

The Policies pages of the console: one team policy per team, with the request, token and concurrency limits and the retry and fallback switches the gateway applies to every key of that team. A policy's ID is its team's ID.

| Page | Path |
| --- | --- |
| list | `/policies` |
| create | `/policies/new`: pick a team that has no policy yet |
| detail | `/policies/<team>` |
| edit | `/policies/<team>/edit` |

[routes](../routes) mounts `Policies { page }`. Data comes from `client_records::policies` and team names from `client_records::lookups`. The pages use the [kit](../kit-core) like [view-keys](../view-keys).
