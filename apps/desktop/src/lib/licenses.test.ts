import { describe, expect, it } from "vitest";
import pkg from "../../package.json";
import generated from "./licenses.generated.json";
import { filter, groups, normalize } from "./licenses";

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

describe("groups", () => {
  it("treats `/` as OR and groups equal licenses together", () => {
    expect(normalize("MIT/Apache-2.0")).toBe("MIT OR Apache-2.0");
    expect(normalize("Apache-2.0 / MIT")).toBe("Apache-2.0 OR MIT");
    const all = groups({ npm: [{ name: "a", version: "1", license: "MIT" }], crates: [{ name: "b", version: "2", license: "MIT" }] } as never, []);
    expect(all).toHaveLength(1);
    expect(all[0].entries.map((e) => e.kind)).toEqual(["npm", "crate"]);
  });

  it("keeps assets marked as unverified, and puts the biggest group first", () => {
    const all = groups(
      { npm: [{ name: "a", version: "1", license: "MIT" }, { name: "c", version: "1", license: "MIT" }], crates: [] } as never,
      [{ name: "Font", version: "x", license: "OFL-1.1", verified: false }],
    );
    expect(all[0].license).toBe("MIT");
    expect(all[1].entries[0]).toMatchObject({ name: "Font", kind: "asset", verified: false });
  });

  it("filters by name or license and treats hostile text as plain data", () => {
    const all = groups({ npm: [{ name: "<img src=x onerror=alert(1)>", version: "1", license: "MIT" }], crates: [] } as never, []);
    expect(filter(all, "onerror")[0].entries[0].name).toBe("<img src=x onerror=alert(1)>");
    expect(filter(all, "mit")).toHaveLength(1);
    expect(filter(all, "nothing")).toHaveLength(0);
  });
});
