# bochi-ai-model-presets

The checked-in model presets (`presets.toml`) behind `GET /api/admin/model-presets`. Each entry
holds a model's limits, list prices in µUSD per million tokens, capabilities and the source of
those figures, so the Add Model form starts from known values.

Callers: `bochi-ai-handlers-deployments` serves them.

Add a model only with figures from its vendor's public model card, docs or pricing page, and
cite that page in `source` and `source_url`. `routes` lists the provider catalog entries that
serve it, best first.
