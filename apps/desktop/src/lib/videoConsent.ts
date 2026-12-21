// Whether the user agreed to load the video player in this session. It is asked once for the whole profile, lives in
// memory only, and a new start asks again. Fetching needs no memory: its button says what it sends.
import { profiles } from "./profiles.svelte";

const given = new Set<string>();

const profile = () => profiles.list?.active ?? "";

/** Whether the player was already agreed to in this session, in this profile. */
export const hasConsent = () => given.has(profile());

export const giveConsent = () => void given.add(profile());

/** Forgets everything, for tests. */
export const forgetConsent = () => given.clear();
