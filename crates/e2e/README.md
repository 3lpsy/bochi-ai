# Browser journeys

The `it` suite runs the packaged Dioxus application against a fresh TLS gateway and SQLite database. It signs in, creates a team, changes request retention, and checks both after reloading. The request capture journey searches a response, restores an archived turn and reads the conversation on a phone-sized viewport.

Set `BOCHI_E2E_WEB_ROOT` to the built UI directory. The fixture starts the server entry point on loopback. The suite accepts an existing WebDriver URL in `BOCHI_E2E_WEBDRIVER` or launches `CHROMEDRIVER`. Set `CHROME_BIN` to select Chromium.
