# bochi-ai-route-catalog

The inference router and [API reference](../../webui/view-reference) share the [OpenAI](src/openai.rs) and [provider-native](src/native.rs) method, path and operation tables. The [Bochi table](src/bochi.rs) lists first-party console, configuration and monitoring operations. The [management table](src/management.rs) lists the LiteLLM-compatible key, team, user, budget, spend and deployment endpoints registered by the [gateway router](../src).

The OpenAI routes follow the [v2.3.0 OpenAPI catalog](https://github.com/openai/openai-openapi/blob/11c1e5d921f658e4f2b31e769b01cf043df9cf57/openapi.yaml). Its [license](OPENAI-LICENSE.txt) ships with the server and browser app. Provider capabilities determine which operations a configured deployment can serve.
