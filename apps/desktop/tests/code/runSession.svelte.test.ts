// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { setLocale } from "$lib/i18n.svelte";
import { createRunSession, SLOW_RUN_MS, runnerError } from "$lib/code/runSession.svelte";

const ok = { output: "", error: null, truncated: false };
const stopCalls = () => invoke.mock.calls.filter(([cmd]) => cmd === "stop_script").length;
const runCalls = () => invoke.mock.calls.filter(([cmd]) => cmd === "run_script").length;
/** A run the test finishes by hand. */
function hold() {
  let finish!: (value: unknown) => void;
  let fail!: (reason: unknown) => void;
  invoke.mockImplementation((cmd: string) =>
    cmd === "run_script" ? new Promise((res, rej) => ((finish = res), (fail = rej))) : Promise.resolve(),
  );
  return { finish: (v: unknown) => finish(v), fail: (r: unknown) => fail(r) };
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(ok);
  setLocale("en");
});

describe("run session", () => {
  it("runs once for two quick presses", async () => {
    const held = hold();
    const session = createRunSession();
    const first = session.script("lua", "a");
    const second = session.script("lua", "a");
    held.finish(ok);
    await Promise.all([first, second]);
    expect(runCalls()).toBe(1);
  });

  it("stays busy after Stop until the run itself settles, so Run cannot start a second one", async () => {
    const held = hold();
    const session = createRunSession();
    const run = session.script("lua", "a");
    session.stop();
    expect(stopCalls()).toBe(1);
    expect(session.running).toBe(true);
    await session.script("lua", "b");
    expect(runCalls()).toBe(1);
    held.finish({ output: "", error: "stopped", truncated: false });
    expect((await run)?.error).toBe("Stopped");
    expect(session.running).toBe(false);
    invoke.mockResolvedValue(ok);
    await session.script("lua", "c");
    expect(runCalls()).toBe(2);
  });

  it("shows a refusal as text, becomes idle again, and never stops the other script when it is left", async () => {
    invoke.mockRejectedValue({ code: "script_busy", message: "A script is already running." });
    const session = createRunSession();
    expect(await session.script("lua", "a")).toBeUndefined();
    expect(session.error).toBe("A script is already running.");
    expect(session.running).toBe(false);
    session.stop();
    session.dispose();
    expect(stopCalls()).toBe(0);
  });

  it("stops its own running script when the screen is left, and drops a late result without throwing", async () => {
    const held = hold();
    const session = createRunSession();
    const run = session.script("lua", "a");
    session.dispose();
    expect(stopCalls()).toBe(1);
    held.finish({ output: "late", error: null, truncated: false });
    expect(await run).toBeUndefined();
    expect(session.error).toBe("");
  });

  it("drops a late failure after the screen is left", async () => {
    const held = hold();
    const session = createRunSession();
    const run = session.script("lua", "a");
    session.dispose();
    held.fail({ message: "boom" });
    expect(await run).toBeUndefined();
    expect(session.error).toBe("");
  });

  it("does not run after the screen is left", async () => {
    const session = createRunSession();
    session.dispose();
    expect(await session.script("lua", "a")).toBeUndefined();
    expect(runCalls()).toBe(0);
  });

  it("clears an earlier error when the next run starts", async () => {
    invoke.mockRejectedValueOnce({ message: "first failed" });
    const session = createRunSession();
    await session.script("lua", "a");
    expect(session.error).toBe("first failed");
    await session.script("lua", "a");
    expect(session.error).toBe("");
  });
});

describe("the runner's own messages", () => {
  const raw = ["stopped", "took too long and was stopped", "the script is too long"];
  it("are written in the interface language", () => {
    setLocale("pt-BR");
    expect(raw.map(runnerError)).toEqual([
      "Interrompido",
      "O script demorou demais e foi interrompido.",
      "O script é longo demais para executar.",
    ]);
    setLocale("es");
    expect(raw.map(runnerError)).toEqual([
      "Detenido",
      "El script tardó demasiado y se detuvo.",
      "El script es demasiado largo para ejecutarse.",
    ]);
    setLocale("en");
  });

  it("leave the user's own error text alone", () => {
    expect(runnerError("input:3: attempt to call a nil value")).toBe("input:3: attempt to call a nil value");
    expect(runnerError("Stopped")).toBe("Stopped");
    expect(runnerError("")).toBe("");
  });
});

describe("a quick run", () => {
  it("never shows as running and leaves the old output; a long one does both", async () => {
    vi.useFakeTimers();
    try {
      const session = createRunSession();
      const onSlow = vi.fn();
      await session.start(async () => 1, onSlow);
      expect(onSlow).not.toHaveBeenCalled();
      expect(session.slow).toBe(false);
      let finish!: () => void;
      const long = session.start(() => new Promise<void>((resolve) => (finish = resolve)), onSlow);
      vi.advanceTimersByTime(SLOW_RUN_MS);
      expect(onSlow).toHaveBeenCalledTimes(1);
      expect(session.slow).toBe(true);
      finish();
      await long;
      expect(session.slow).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });
});
