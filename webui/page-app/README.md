# page-app

The console shell. [Routes](../routes) wraps each protected view in `Console { path, children }`, which reads `GET /api/session` through [client-session](../client-session) before mounting anything.

- A signed-out visitor is replaced to `/signin` at once; there is no intermediate "sign in required" page.
- Gateway admins get the sidebar from `nav.rs` in four groups (Observe, Models, Access, Settings) with inline `currentColor` icons. A link is current on its page and every page beneath it, such as `/keys/new`. Labels use each resource's one name from [paths](../paths).
- The rail footer is the session menu (`session_menu.rs`): avatar, user and role, and a popover with the team and Sign out. Signing out posts to `/api/auth/logout`, clears the RUM user and returns to `/signin`.
- Members and team admins get `MyAccess`: role, team and model grants, plus team requests from `/api/spend` for team admins.
- One `ToastRegion` from [kit-core](../kit-core) wraps the whole frame, so pages and the session menu can raise toasts.

For a gateway admin the shell loads `/api/admin/rum-config` and starts browser diagnostics when configured.
