# Model deployment contracts

`ModelDeploymentStoreData` carries the new alias ID and configuration. [`ModelDeploymentUpdateData`](src/model_deployment_update.rs) carries the expected version and complete replacement configuration. Reads and successful writes return `ModelDeploymentData`, including the alias ID, incarnation and assigned version. The [console](../../webui/client-records/src/models.rs) uses these [record types](src/model_deployment.rs) on the management API.

[ModelDeploymentConfigData](src/model_deployment_config.rs) defines the model served behind the alias, its target (`provider:<id>` or `pool:<id>`), optional dedicated team, token limits, price, an optional long-context price band and timeout. The server validates these fields and checks the referenced target inside its write transaction. An omitted input limit defaults to 128,000 tokens, an omitted timeout to 120 seconds and omitted prices to zero.

The [compatibility payloads](src/litellm.rs) serve the common [model management routes](../handlers-deployments/README.md). The native catalog and console use the versioned record types above.

A deployment inherits the gateway's full request capture policy. It can opt out or shorten the archive and prune intervals. The gateway's capture switch applies to every model.
