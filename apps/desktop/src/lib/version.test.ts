import { describe, expect, it } from "vitest";
import cargo from "../../../../Cargo.toml?raw";
import lock from "../../../../Cargo.lock?raw";
import versionFile from "../../../../VERSION?raw";
import pkg from "../../package.json";
import tauri from "../../src-tauri/tauri.conf.json";

describe("the app version", () => {
  const version = versionFile.trim();
  const first = (text: string, re: RegExp) => text.match(re)?.[1];

  it("is plain M.m.p in VERSION, with no build id", () => {
    expect(version).toMatch(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/);
  });

  it("is the same in every copy (run `node scripts/version.mjs sync`)", () => {
    expect(first(cargo, /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/)).toBe(version);
    expect(pkg.version).toBe(version);
    expect(tauri.version).toBe(version);
    for (const name of [
      "atlas-archive",
      "atlas-core",
      "atlas-github",
      "atlas-learn",
      "atlas-mcp",
      "atlas-runner",
      "atlas-video",
    ]) {
      expect(first(lock, new RegExp(`name = "${name}"\\nversion = "([^"]+)"`)), name).toBe(version);
    }
  });
});
