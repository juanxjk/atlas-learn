// Drawing previews are costly to render, so they wait in line and run one at a time.

/** The reason a job that was cancelled before it started did not run. */
export class Cancelled extends Error {
  constructor() {
    super("cancelled");
  }
}

export type Ticket<T> = { done: Promise<T>; cancel(): void };

/** A line of jobs run one at a time, in order. A failed job does not hold up the next one. */
export function createQueue() {
  let tail: Promise<unknown> = Promise.resolve();
  return function enqueue<T>(job: () => Promise<T>): Ticket<T> {
    let cancelled = false;
    const done = tail.then(() => {
      if (cancelled) throw new Cancelled();
      return job();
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
