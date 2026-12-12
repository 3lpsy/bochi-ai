# routes

`Route` maps every console URL to a view. Static pages (`/`, `/playground`, `/oidc`, `/usage`, `/audit`, `/settings`, `/reference`) match first. Filterable pages and detail tabs preserve their query parameters on reload and browser navigation. Model and provider creation use `/models/new/<preset>` and `/providers/new/<preset>` after a catalog choice. Resource addresses follow the [paths](../paths) scheme: `/:resource`, `/:resource/new`, `/:resource/:id` and `/:resource/:id/edit`, where the first segment parses into a `Resource`. `resource_page` hands that resource a `Page` and mounts its view, so adding a resource is one `Resource` variant and one match arm here.

Full request search lives at `/requests/full`. A conversation has its own `/requests/conversations/<id>` route. The two views share their search workspace while navigating between them.

Everything except `/signin` and `/signin/recovery` renders inside the [page-app](../page-app) console shell, which checks the session and sends a signed-out visitor to `/signin`. An unknown address shows the not-found page inside the shell.
