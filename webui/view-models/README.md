# view-models

[Routes](../routes) mounts `Models` at `/models`. A model is the alias clients send as `model`, routed to one provider or a subscription pool.

- **List:** target, context, max output, prices per 1M tokens, capabilities and a status from the target's health: "No ready account" when a pool has none, or a paused or missing provider or pool.
- **Add:** starts from the preset picker (`GET /api/admin/model-presets`), then a form in four sections: route, limits, pricing and access, plus Advanced. The upstream field suggests names from `GET /api/admin/providers/{id}/models` and takes the listing's limits where they are smaller, as ChatGPT sign-in's are for Codex models. A link naming an upstream model skips the picker and takes that model's preset, or Blank. Pool targets keep their prices: the plan covers pool traffic, but a metered fallback bills at them, and the gateway refuses a $0 model whose pool has one. Long-prompt pricing can be added, changed or removed. With no provider or pool yet, a drawer creates one and returns to the draft.
- **Detail:** route and health, limits, prices with the long-prompt band, capabilities and the last 24 hours of requests and failures. Open in playground and Edit lead; the ⋯ menu holds a test drawer that sends one short chat request as a chosen virtual key, pause and delete.

Prices are typed in USD per million tokens and stored as micro-USD. [draft.rs](src/draft.rs) checks the form and names each problem by its wire field, so client and server errors land under the same field.

The model form inherits the gateway body-capture settings. A model can disable capture or shorten its archive and deletion intervals. A model's action menu opens its captured requests.

Preset forms have addresses under `/models/new/<preset-id>`. The empty form uses `/models/new/blank`. Both keep the originating provider or pool selection on reload.
