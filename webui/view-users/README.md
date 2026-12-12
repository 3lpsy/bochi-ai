# view-users

The Users pages of the console, mounted by [routes](../routes) under `/users`.

- List: name over email, role, team and status, with search plus team and status filters run on the server.
- Detail: Disable or Enable and Edit, the user's facts with the month's spend of the keys they own, then those keys (the key table from [view-keys](../view-keys)) and their settings.
- Create and edit: ID (create only), name, email and console role. Sign-in fills name and email from the identity provider.

Team membership is managed on the team's Members tab, since a member's role there and the team list must change together.
