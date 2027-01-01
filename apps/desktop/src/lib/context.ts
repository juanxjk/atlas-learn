import { getContext, setContext } from "svelte";
import { apiFor, type Api } from "./api";

const KEY = Symbol("api");

/** Gives every component below the data calls of one profile. */
export function provideApi(profile: string): Api {
  return setContext(KEY, apiFor(profile));
}

export const useApi = () => getContext<Api>(KEY);
