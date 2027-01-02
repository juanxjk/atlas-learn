// One run of the user's code at a time, as the scratchpad, the challenge page and code items all need it:
// the state of the button, the text of a refusal, and not leaving a script behind when the screen is left.
import { failure, runnerApi, type Language, type Outcome } from "../api";
import { t } from "../i18n.svelte";

/** The runner's own English messages that mean the same everywhere, in the interface's language. Any other text is the user's code speaking. */
export function runnerError(error: string): string {
  if (error === "stopped") return t("run.stopped");
  if (error === "took too long and was stopped") return t("run.timedOut");
  if (error === "the script is too long") return t("run.tooLong");
  if (error === "the script ran out of memory inside a promise") return t("run.promiseMemory");
  if (error === "the script ran out of memory") return t("run.outOfMemory");
  if (error === "an error was thrown inside a promise") return t("run.promiseThrew");
  if (error === "too many promises failed") return t("run.promiseMany");
  const unhandled = "a promise failed and nothing caught it: ";
  // The reason is the user's code speaking, and stays as it is.
  if (error.startsWith(unhandled)) return `${t("run.promiseUnhandled")} ${error.slice(unhandled.length)}`;
  return error;
}

/** A run shorter than this never shows as running, so a quick one swaps only the output and nothing flickers. */
export const SLOW_RUN_MS = 200;

/** Call from `onDestroy` (see `dispose`). `start` is for a Run or Submit button only: nothing here runs by itself. */
export function createRunSession() {
  let running = $state(false);
  let slow = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let error = $state("");
  let closed = false;

  /** Runs `call` unless one is already running. Returns its result, or nothing if it was refused, failed or the screen was left. `onSlow` is told when the run lasts long enough to show as running: the old output goes then. */
  async function start<T>(call: () => Promise<T>, onSlow?: () => void): Promise<T | undefined> {
    if (running || closed) return undefined;
    running = true;
    timer = setTimeout(() => {
      slow = true;
      error = "";
      onSlow?.();
    }, SLOW_RUN_MS);
    try {
      const result = await call();
      if (closed) return undefined;
      error = "";
      return result;
    } catch (e) {
      if (!closed) error = failure(e).message;
      return undefined;
    } finally {
      clearTimeout(timer);
      if (!closed) running = slow = false;
    }
  }

  return {
    get running() {
      return running;
    },
    /** True once the run has lasted long enough to be shown. */
    get slow() {
      return slow;
    },
    /** The text of a refused or failed run, empty when there is none. */
    get error() {
      return error;
    },
    start,
    /** Runs a script in the scratchpad's runner. The outcome comes back with the runner's own messages translated. */
    async script(language: Language, source: string, onSlow?: () => void): Promise<Outcome | undefined> {
      const outcome = await start(() => runnerApi.run(language, source), onSlow);
      return outcome && { ...outcome, error: outcome.error === null ? null : runnerError(outcome.error) };
    },
    /** Stops the running script. It does nothing when this session has none: a script that another screen runs is not ours to stop. */
    stop() {
      if (running) void runnerApi.stop();
    },
    clearError() {
      error = "";
    },
    /** Leaving the screen: a running script stops, and a result that arrives late is dropped. */
    dispose() {
      if (running) void runnerApi.stop();
      closed = true;
      clearTimeout(timer);
    },
  };
}
