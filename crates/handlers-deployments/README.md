# Model management compatibility routes

`POST /model/new`, `/model/update` and `/model/delete` translate external deployment requests into [Bochi catalog operations](../handlers-records/src/models.rs). A model alias is the name used for inference. Clients can also assign a distinct deployment ID in `model_info.id`.

With an explicit `litellm_params.target`, the adapter preserves the entire `model` string. For example, `target: "provider:edge"` and `model: "org/chat"` route to the upstream model `org/chat`. A create without a target can use `model: "edge/org/chat"` if exactly one provider or pool is named `edge`. Updates default to the saved target and keep omitted model fields.

Register the provider, its authentication mode and its metering setting through `/api/admin/records/providers`. Set its secret through `/api/admin/providers/{id}/credential`. Requests containing `api_base` or `api_key` on the model routes return HTTP 400. Token prices supplied here are in USD per token and apply only to the model.

Deletion accepts the alias or deployment ID. Both address the same model incarnation and release all its deployment IDs in one transaction. Replacing an alias or retrying a deletion also repairs stale IDs from an earlier deletion. A legacy managed provider and its encrypted credential are removed only when the recorded provider incarnation matches and no model, subscription or pool still uses it. A shared, replaced or explicitly configured provider stays in the provider catalog for the operator to manage.

`model_presets` serves the [checked-in presets](../model-presets) at `GET /api/admin/model-presets` for the Add Model form.
