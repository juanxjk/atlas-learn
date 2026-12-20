// What the user agreed to in this session. It lives in memory only: a new start asks again.
import { profiles } from "./profiles.svelte";

export type Consent = "player" | "fetch";

const given = new Set<string>();

const keyOf = (kind: Consent, itemId: number) => `${profiles.list?.active ?? ""}:${kind}:${itemId}`;

/** Whether this note's `kind` was already agreed to in this session, in this profile. */
export const hasConsent = (kind: Consent, itemId: number) => given.has(keyOf(kind, itemId));

export const giveConsent = (kind: Consent, itemId: number) => void given.add(keyOf(kind, itemId));

/** Forgets everything, for tests. */
export const forgetConsent = () => given.clear();
