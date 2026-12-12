# view-playground

[Routes](../routes) mounts the chat at `/playground`. The model and key pickers load catalog entries through [client-records](../client-records). A model link can preselect an enabled model with `?model=`. The key detail action selects a key through [provider-playground](../provider-playground).

The signed-in provider keeps the chat, settings and running request when the user navigates and restores the transcript and draft after a tab reload. New session starts a fresh conversation. Stop keeps the received portion of a reply.

The settings panel moves into a drawer on phones. Replies render through [markdown](../markdown). Their token counts and costs come from the request log using the gateway request ID.
