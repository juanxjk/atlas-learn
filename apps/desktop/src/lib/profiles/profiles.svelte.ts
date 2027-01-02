// The profiles, shared by the app and the settings screen.
import { failure, profilesApi, type ProfileList } from "../api";
import { closeTreeUi } from "../topics/tree-ui.svelte";
import { leave } from "../unsaved.svelte";

export const profiles = $state({
  list: null as ProfileList | null,
  switching: false,
  error: "",
});

export async function loadProfiles() {
  try {
    profiles.list = await profilesApi.list();
  } catch (e) {
    profiles.error = failure(e).message;
  }
}

/** Opens another profile, after the user agrees to discard unsaved changes. */
export function switchProfile(id: string) {
  if (id === profiles.list?.active) return;
  leave(() => void open(id));
}

// While `switching`, the app shows no workspace, so nothing of the old profile
// stays on screen. A failed switch comes back to a fresh view of the old one.
async function open(id: string) {
  profiles.switching = true;
  profiles.error = "";
  closeTreeUi();
  try {
    await profilesApi.switch(id);
  } catch (e) {
    profiles.error = failure(e).message;
  }
  await loadProfiles();
  profiles.switching = false;
}

/** Rejects with the reason if the name is refused. */
export async function createProfile(name: string, folder: string | null = null) {
  const id = await profilesApi.create(name, folder);
  await loadProfiles();
  switchProfile(id);
}

export async function renameProfile(id: string, name: string) {
  await profilesApi.rename(id, name);
  await loadProfiles();
}
