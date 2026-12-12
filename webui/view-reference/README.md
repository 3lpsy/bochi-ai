# view-reference

[Routes](../routes) mounts `Reference` at `/reference`. The screen combines the native Bochi, OpenAI, provider-native and management compatibility operation tables from the [gateway route catalog](../../routes/catalog).

Search, API family, resource and method filter the catalog in browser memory, and they live in the URL query with the page. The kit table lists each operation's method, path and name; a row opens a drawer with its request line. The `operation` query field opens the same drawer after reload and Back restores the list. The playground link opens the separate surface that sends model requests.
