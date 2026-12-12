# provider-playground

The signed-in console mounts one `PlaygroundProvider` per gateway administrator. It owns the active chat and inference request while the user moves between pages. The key detail action can select a catalog key ID through this context.

The provider checkpoints the transcript, draft, settings and gateway conversation ID in tab-scoped browser session storage. A reload restores the same account's chat. An interrupted stream retains the text received so far. New session cancels the active request, clears the conversation and assigns a fresh ID. Sign-out clears the saved chat. The saved selection contains the key's catalog ID. The gateway checks access on each request.
