# app

The `bochi-ai-webui-app` binary launches Dioxus in the browser. Its `main` installs the Rust panic hook from [rum](../rum) before mounting [Route](../routes).

`assets/index.html` provides the mount point. `assets/boot.js` loads the wasm-bindgen module and displays a recovery message if it fails to load. The web build packages these files, the console styles, sidebar icons, WASM and RUM SDK for the gateway to serve.
