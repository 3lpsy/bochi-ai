# Directory contracts

The [native contracts](src/native.rs) define the console’s team, user, budget and membership data. Native writes use integer microdollars. Users carry an optional `email` and `name`, filled from the identity provider at sign-in; budgets carry an optional `name` and a read-only `period` (`monthly`). Creating a team requires its model grants. An empty grant list denies access to every model.

Directory pages contain records with IDs, incarnations and revisions. Teams, users and budgets accept one-based `page`, `page_size` from 1 through 100, and a search term up to 128 bytes. Updates and archives take the observed revision. Membership writes take both the team and user revisions. [Page](src/native/page.rs) · [Membership writes](src/native/membership.rs) · [HTTP routes](../../routes/src/directory.rs)

The root exports describe the common management routes. Team, user and budget creation can request a generated ID. Their update fields preserve omission and explicit nulls. Delete requests accept a single ID or a batch. Membership writes accept nested and flat user IDs and LiteLLM role aliases. [Team](src/team) · [User](src/user) · [Budget](src/budget) · [Membership](src/membership)
