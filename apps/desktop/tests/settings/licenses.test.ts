import { describe, expect, it } from "vitest";
import pkg from "../../package.json";
import extra from "$lib/settings/licenses.extra.json";
import generated from "$lib/settings/licenses.generated.json";
import texts from "$lib/settings/licenses.texts.generated.txt?raw";
import { filter, groups, normalize } from "$lib/settings/licenses";

describe("the generated list", () => {
  it("has every runtime dependency, so a stale list fails here (run `pnpm licenses:gen`)", () => {
    const names = new Set(generated.npm.map((p) => p.name));
    for (const name of Object.keys(pkg.dependencies)) expect(names.has(name), name).toBe(true);
  });

  it("names a license for every package and crate", () => {
    for (const item of [...generated.npm, ...generated.crates]) {
      expect(item.license, `${item.name}@${item.version}`).not.toMatch(/^(unknown|)$/i);
    }
  });

  it("has no control characters or huge fields", () => {
    for (const item of [...generated.npm, ...generated.crates]) {
      for (const text of [item.name, item.version, item.license]) {
        expect(text.length).toBeLessThanOrEqual(200);
        expect(text).not.toMatch(/[\u0000-\u001f\u007f-\u009f]/);
      }
    }
  });
});

describe("the license texts", () => {
  const heads = new Set([...texts.matchAll(/^={72}\n([\s\S]*?)\n={72}$/gm)].flatMap((m) => m[1].split("\n")));

  it("has the app's own license first", () => {
    expect(texts.split("\n")[1]).toBe("Atlas Learn (AGPL-3.0-or-later)");
    expect(texts).toContain("GNU AFFERO GENERAL PUBLIC LICENSE");
  });

  it("has a text for every package, crate, font and vendored part (run `pnpm licenses:gen`)", () => {
    const ids = [
      ...[...generated.npm, ...generated.crates].map((p) => `${p.name} ${p.version}`),
      ...extra.map((a) => `${a.name} (${a.version})`),
    ];
    expect(ids.filter((id) => !heads.has(id))).toEqual([]);
  });

  it("gives each of them a full text, not only a pointer to one", () => {
    const full =
      /Permission is (hereby )?granted|Permission to use, copy|Redistribution and use|TERMS AND CONDITIONS|Mozilla Public License Version|free and unencumbered|disclaims copyright|CC0 1\.0|Creative Commons|COPYRIGHT AND PERMISSION|Community Data License|GNU (GENERAL|AFFERO)/i;
    const covered = new Set(
      [...texts.matchAll(/^={72}\n([\s\S]*?)\n={72}\n\n([\s\S]*?)(?=\n={72}$|(?![\s\S]))/gm)]
        .filter((m) => full.test(m[2]))
        .flatMap((m) => m[1].split("\n")),
    );
    expect([...heads].filter((id) => !covered.has(id))).toEqual([]);
  });

  it("has no control or direction characters", () => {
    expect(texts).not.toMatch(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069]/);
  });
});

describe("groups", () => {
  it("treats `/` as OR and groups equal licenses together", () => {
    expect(normalize("MIT/Apache-2.0")).toBe("MIT OR Apache-2.0");
    expect(normalize("Apache-2.0 / MIT")).toBe("Apache-2.0 OR MIT");
    const all = groups(
      {
        npm: [{ name: "a", version: "1", license: "MIT" }],
        crates: [{ name: "b", version: "2", license: "MIT" }],
      } as never,
      [],
    );
    expect(all).toHaveLength(1);
    expect(all[0].entries.map((e) => e.kind)).toEqual(["npm", "crate"]);
  });

  it("keeps assets marked as unverified, and puts the biggest group first", () => {
    const all = groups(
      {
        npm: [
          { name: "a", version: "1", license: "MIT" },
          { name: "c", version: "1", license: "MIT" },
        ],
        crates: [],
      } as never,
      [{ name: "Font", version: "x", license: "OFL-1.1", verified: false }],
    );
    expect(all[0].license).toBe("MIT");
    expect(all[1].entries[0]).toMatchObject({ name: "Font", kind: "asset", verified: false });
  });

  it("filters by name or license and treats hostile text as plain data", () => {
    const all = groups(
      { npm: [{ name: "<img src=x onerror=alert(1)>", version: "1", license: "MIT" }], crates: [] } as never,
      [],
    );
    expect(filter(all, "onerror")[0].entries[0].name).toBe("<img src=x onerror=alert(1)>");
    expect(filter(all, "mit")).toHaveLength(1);
    expect(filter(all, "nothing")).toHaveLength(0);
  });
});
