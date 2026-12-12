# view-teams

The Teams pages of the console, mounted by [routes](../routes) under `/teams`.

- List: name over ID, members, model grants, this month's spend against the monthly limit and status, with search and an Active/Archived filter run on the server.
- Detail: status, Edit, Archive or Restore, then tabs. Members adds people by name or email and changes or removes their role. Keys reuses the key table from [view-keys](../view-keys), scoped to the team. Spend lists the team's recent charges. Settings shows what the form edits.
- Create and edit: name, ID (create only), model grants, monthly limit and budget policy.

A user belongs to at most one team, so the member picker offers only people with no team.
