# kit-overlay

Dialogs for the console, built on the native `<dialog>` so focus stays inside and Escape works. Render an overlay only while it is open; it opens itself as a modal when mounted.

- `Modal`: title, body and an `actions` footer. Escape and the close button call `onclose`.
- `ConfirmModal`: names the consequence and the verb (`confirm: "Revoke key"`). `danger` paints the button red. `typed: Some(alias)` makes the operator type the name before a destructive action.
- `SecretModal`: shows a new credential once with Copy and an optional usage `snippet`. Escape is ignored and Done stays disabled until the operator copies the value or ticks "I stored this key".
- `Drawer`: a right-hand sheet for a row's detail or a simulation, so the list stays in place.

Toasts come from `use_toaster()` in [kit-core](../kit-core). The styles are in `webui/app/assets/kit.css`.
