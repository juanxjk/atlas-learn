// The captions being asked for, per profile and note, so every panel of a note (the list, the editor) says the
// same thing while the request runs and after it. In memory only.
import { SvelteMap } from "svelte/reactivity";
import { profiles } from "./profiles.svelte";

/** A request for one note's captions. `error` is what the backend said, kept raw so it is shown in the language of the moment. */
export type CaptionsJob = { busy: boolean; error: unknown };

const jobs = new SvelteMap<string, CaptionsJob>();

const keyOf = (itemId: number) => `${profiles.list?.active ?? ""}:${itemId}`;

export const captionsJob = (itemId: number) => jobs.get(keyOf(itemId));

/** Asks for the captions with `fetch`, unless they are already being asked for. */
export function getCaptions(itemId: number, fetch: () => Promise<void>) {
  const key = keyOf(itemId);
  if (jobs.get(key)?.busy) return;
  jobs.set(key, { busy: true, error: null });
  const mine = jobs.get(key);
  // A job forgotten meanwhile (the video was removed) says nothing when it ends.
  const end = (error: unknown) => {
    if (jobs.get(key) === mine) jobs.set(key, { busy: false, error });
  };
  void fetch().then(() => end(null), end);
}

export const forgetCaptions = (itemId: number) => void jobs.delete(keyOf(itemId));

/** Forgets everything, for tests. */
export const forgetAllCaptions = () => jobs.clear();
