import { beforeEach, describe, expect, it, vi } from "vitest";
import main from "../../src-tauri/src/main.rs?raw";
import { apiFor, appApi, dataFolderApi, profilesApi, runnerApi } from "./api";

const calls = vi.hoisted(() => [] as [string, Record<string, unknown>][]);
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args = {}) => {
    calls.push([command, args]);
    return Promise.resolve();
  },
}));

const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());

/** Commands in `main.rs` with the argument names the webview must send. */
const commands = new Map(
  [...main.matchAll(/#\[tauri::command(?:\(async\))?\]\s*(?:async )?fn (\w+)\(([^)]*)\)/g)].map(([, name, list]) => [
    name,
    [...list.matchAll(/(\w+):(?!:)\s*([\w:<>]+)/g)]
      .filter(([, , type]) => !type.startsWith("State<") && type !== "AppHandle")
      .map(([, argument]) => camel(argument))
      .sort(),
  ]),
);

function callEverything(profile: string) {
  for (const group of [apiFor(profile), appApi, dataFolderApi, profilesApi, runnerApi]) {
    for (const call of Object.values(group)) (call as (...args: string[]) => unknown)("a", "b", "c", "d", "e");
  }
}

describe("api", () => {
  beforeEach(() => {
    calls.length = 0;
  });

  it("matches the command and argument names in main.rs", () => {
    callEverything("p");
    const sent = new Map(calls.map(([command, args]) => [command, Object.keys(args).sort()]));
    expect(sent).toEqual(commands);
  });

  it("registers every command", () => {
    const handler = main.match(/generate_handler!\[([^\]]*)\]/)![1];
    const registered = handler.split(",").map((name) => name.trim()).filter(Boolean);
    expect(registered.sort()).toEqual([...commands.keys()].sort());
  });

  it("names its profile in every data call", () => {
    callEverything("ana");
    const unbound = ["agent_prompt", "challenge_prompt", "profiles", "profile_stats", "create_profile", "rename_profile", "switch_profile", "run_script", "stop_script", "open_link", "data_folder", "data_folders", "open_data_folder", "forget_data_folder", "pick_data_folder", "check_data_folder", "set_data_folder", "use_default_data_folder", "restart_app"];
    for (const [command, args] of calls.filter(([command]) => !unbound.includes(command))) {
      expect(args.profile, command).toBe("ana");
    }
  });
});
