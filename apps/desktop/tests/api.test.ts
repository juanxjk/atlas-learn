import { beforeEach, describe, expect, it, vi } from "vitest";
import backup from "../src-tauri/src/backup.rs?raw";
import main from "../src-tauri/src/main.rs?raw";
import { apiFor, appApi, backupsApi, foldersApi, profilesApi, runnerApi } from "$lib/api";

const calls = vi.hoisted(() => [] as [string, Record<string, unknown>][]);
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args = {}) => {
    calls.push([command, args]);
    return Promise.resolve();
  },
}));

// `main.rs` registers the commands; `commands/` and `backup.rs` hold them.
const areas = import.meta.glob("../src-tauri/src/commands/*.rs", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;
const rust = [main, backup, ...Object.values(areas)].join("\n");

const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());

/** Commands of the app with the argument names the webview must send. */
const commands = new Map(
  [...rust.matchAll(/#\[tauri::command(?:\(async\))?\]\s*(?:pub )?(?:async )?fn (\w+)\(([^)]*)\)/g)].map(
    ([, name, list]) => [
      name,
      [...list.matchAll(/(\w+):(?!:)\s*([\w:<>]+)/g)]
        .filter(([, , type]) => !type.startsWith("State<") && type !== "AppHandle")
        .map(([, argument]) => camel(argument))
        .sort(),
    ],
  ),
);

function callEverything(profile: string) {
  for (const group of [apiFor(profile), appApi, foldersApi, profilesApi, runnerApi, backupsApi]) {
    for (const call of Object.values(group)) (call as (...args: string[]) => unknown)("a", "b", "c", "d", "e");
  }
}

describe("api", () => {
  beforeEach(() => {
    calls.length = 0;
  });

  it("matches the command and argument names in the Rust code", () => {
    callEverything("p");
    const sent = new Map(calls.map(([command, args]) => [command, Object.keys(args).sort()]));
    expect(sent).toEqual(commands);
  });

  it("never imports a paste without the seal of a check", () => {
    expect(rust).toMatch(/fn import_content\([^)]*\bseal: String,/);
    expect(rust).not.toMatch(/fn import_content\([^)]*seal: Option/);
  });

  it("registers every command", () => {
    const handler = main.match(/generate_handler!\[([^\]]*)\]/)![1];
    const registered = handler
      .split(",")
      .map((name) => name.trim().replace(/^(?:\w+::)+/, ""))
      .filter(Boolean);
    expect(registered.sort()).toEqual([...commands.keys()].sort());
  });

  it("names its profile in every data call", () => {
    callEverything("ana");
    const unbound = [
      "import_prompt",
      "agent_setup",
      "agent_access",
      "set_agent_access",
      "agent_batches",
      "undo_batch",
      "github_preview",
      "github_import",
      "github_cancel",
      "video_preview",
      "open_video",
      "profiles",
      "profile_stats",
      "create_profile",
      "rename_profile",
      "switch_profile",
      "run_script",
      "stop_script",
      "open_link",
      "pick_folder",
      "app_version",
      "add_profile_folder",
      "set_default_profile",
      "forget_profile",
      "backup_profile",
      "backup_cancel",
      "restore_preview",
      "restore_profile",
      "restore_cancel",
    ];
    for (const [command, args] of calls.filter(([command]) => !unbound.includes(command))) {
      expect(args.profile, command).toBe("ana");
    }
  });
});
