import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";

// The design mocks must use the markup the console ships, so the operator reviews the real UI.
const root = new URL("../../design/", import.meta.url);
const pages = readdirSync(root, { recursive: true })
  .filter(path => path.endsWith(".html"))
  .map(path => [path, readFileSync(new URL(path, root), "utf8")]);

test("mocks use the kit dropdown, never a native select", () => {
  for (const [path, html] of pages) assert.doesNotMatch(html, /<select\b/i, path);
});

test("on/off settings are switches; checkboxes appear only in pick lists", () => {
  for (const [path, html] of pages) {
    for (const match of html.matchAll(/<input\b[^>]*type="?checkbox[^>]*>/gi)) {
      const before = html.slice(Math.max(0, match.index - 80), match.index);
      const allowed = /role="?switch/.test(match[0]) || /<label class="check"[^>]*>\s*$/.test(before);
      assert.ok(allowed, `${path}: ${match[0]}`);
    }
  }
});

test("dates, files and disclosures use the kit, never browser chrome", () => {
  for (const [path, html] of pages) {
    assert.doesNotMatch(html, /<input\b[^>]*type="?(date|file)\b/i, `${path}: use the kit DatePicker or FileDrop`);
    for (const [tag] of html.matchAll(/<details\b[^>]*>/gi)) {
      assert.match(tag, /class="[^"]*\bdisclosure\b/, `${path}: ${tag} needs the kit Disclosure`);
    }
    for (const match of html.matchAll(/<summary\b/gi)) {
      const opener = html.slice(0, match.index).match(/<details\b[^>]*>\s*$/);
      assert.ok(opener && /\bdisclosure\b/.test(opener[0]), `${path}: a summary outside a kit Disclosure`);
    }
  }
});

test("mocks carry no internal provenance", () => {
  for (const [path, html] of pages) {
    assert.doesNotMatch(html, /claude-api skill|\/mnt\/host|homelab checkout/i, path);
  }
});

// Every mock tells one story: rows and pagers must agree with `design/pages/sample-data.json`.
test("mocks agree with the sample data", () => {
  const data = JSON.parse(readFileSync(new URL("pages/sample-data.json", root), "utf8"));
  const usd = n => (n == null ? "No limit" : `$${n.toFixed(2)}`);
  const caps = new Map([
    ...data.keys.map(k => [k.alias, [k.spent, k.cap]]),
    ...data.teams.map(t => [t.name, [t.spent, t.cap]]),
  ]);
  const budgets = new Map(data.budgets.map(b => [b.name, b]));
  const users = new Set(data.users.map(u => u.name));
  for (const [path, html] of pages) {
    for (const [row] of html.matchAll(/<tr\b[\s\S]*?<\/tr>/g)) {
      const title = row.match(/class="row-title"[^>]*>([^<]+)</)?.[1];
      const spend = row.match(/<span>(\$[\d.,]+)<span class="muted"> \/ ([^<]+)<\/span>/);
      if (caps.has(title) && spend) {
        const [spent, cap] = caps.get(title);
        assert.deepEqual([spend[1], spend[2]], [usd(spent), usd(cap)], `${path}: ${title}`);
      }
      const budget = budgets.get(title);
      if (budget && /<td class="end">\$/.test(row)) {
        const amounts = [...row.matchAll(/<td class="end">(\$[\d.,]+)<\/td>/g)].map(m => m[1]);
        // A Recent alerts row starts with its month and shows the alert amount, not the cap.
        const want = /<td>\d{4}-\d{2}<\/td>/.test(row) ? [usd(budget.alert)] : [usd(budget.cap), usd(budget.alert)];
        assert.deepEqual(amounts.slice(0, want.length), want, `${path}: ${title}`);
      }
    }
    for (const pager of html.matchAll(/<nav class="pager"[^>]*><span>(\d+)–(\d+) of ([\d,]+)<\/span>/g)) {
      const [from, to, total] = [pager[1], pager[2], pager[3].replace(/,/g, "")].map(Number);
      const rows = html.slice(0, pager.index).split("<tbody>").at(-1).match(/<tr\b/g)?.length ?? 0;
      assert.ok(from <= to && to <= total && rows <= total, `${path}: pager ${pager[0]}`);
      if (to === total) assert.equal(to - from + 1, rows, `${path}: the last page shows every row`);
    }
  }
  const shell = readFileSync(new URL("system/shell.js", root), "utf8");
  for (const [, name] of shell.matchAll(/session-name"><strong>([^<]+)</g)) assert.ok(users.has(name), name);
});
