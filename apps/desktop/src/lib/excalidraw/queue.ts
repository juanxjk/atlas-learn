// Drawing previews are costly to render, so they wait in line and run one at a time.

/** The reason a job that was cancelled before it started did not run. */
export class Cancelled extends Error {
  constructor() {
    super("cancelled");
  }
}

/** The reason a job that ran too long was given up on. */
export class TimedOut extends Error {
  constructor() {
    super("timed out");
  }
}

/** How long one preview may take before the next one starts. */
export const JOB_TIMEOUT_MS = 10_000;

export type Ticket<T> = { done: Promise<T>; cancel(): void };

/** The job's result, or a `TimedOut` failure once `ms` have passed since it started. */
function withTimeout<T>(job: () => Promise<T>, ms: number): Promise<T> {
  // Started first, so a job that throws at once leaves no timer behind.
  const work = job();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new TimedOut()), ms);
  });
  return Promise.race([work, late]).finally(() => clearTimeout(timer));
}

/**
 * A line of jobs run one at a time, in order. A failed job does not hold up the next one, and
 * neither does one that is still waiting after `timeoutMs`: it fails and the line moves on. Its
 * work may still finish later, but nothing waits for it.
 */
export function createQueue(timeoutMs = JOB_TIMEOUT_MS) {
  let tail: Promise<unknown> = Promise.resolve();
  return function enqueue<T>(job: () => Promise<T>): Ticket<T> {
    let cancelled = false;
    const done = tail.then(() => {
      if (cancelled) throw new Cancelled();
      // The clock starts when the job does, so time spent waiting in line does not count.
      return withTimeout(job, timeoutMs);
    });
    tail = done.catch(() => undefined);
    return {
      done,
      cancel() {
        cancelled = true;
      },
    };
  };
}

/** The one line all drawing previews share. */
export const previewQueue = createQueue();
