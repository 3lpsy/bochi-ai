import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const root = new URL("../../../", import.meta.url);
const read = path => readFileSync(new URL(path, root), "utf8");

test("the example configuration ships with browser collection disabled", () => {
  const config = read("config.example.toml");
  const section = config.match(/^\[rum\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m)?.[1] ?? "";
  assert.doesNotMatch(section, /^enabled\s*=\s*true/m);
  assert.doesNotMatch(section, /^(?:client_token|organization)\s*=\s*"[^"]+"/m);
});

test("the shipped loader matches the shared credential-redaction contract", () => {
  const loader = read("webui/rum/src/rum.js");
  assert.equal(createHash("sha256").update(loader).digest("hex"), "ba329e96523b1b8f26d817313e349f4ac220549fe432452307a85f49648631ff");
});
