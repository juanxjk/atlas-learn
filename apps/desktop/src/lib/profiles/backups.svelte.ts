// Backups being made. Kept here and not in the Profiles screen, so a slow one still shows its
// result after the user left the screen and came back.
import { backupsApi, failure, type BackupForm } from "../api";
import { t } from "../i18n.svelte";

export type BackupState = {
  busy: boolean;
  /** Cancel was chosen and the work has not ended yet. */
  stopping: boolean;
  /** It was stopped by Cancel, so nothing was saved. */
  cancelled: boolean;
  path: string | null;
  error: string;
};

export const backups = $state({ of: {} as Record<string, BackupState | undefined> });

const idle = { busy: false, stopping: false, cancelled: false, path: null, error: "" };

export async function backUp(id: string, form: BackupForm) {
  if (backups.of[id]?.busy) return;
  backups.of[id] = { ...idle, busy: true };
  try {
    const made = await backupsApi.backUp(id, form, t("backup.pickDestination"));
    // The answer decides: a backup that finished before the cancel reached it is shown as saved.
    if (made) backups.of[id] = { ...idle, path: made.path };
    else backups.of[id] = backups.of[id]?.stopping ? { ...idle, cancelled: true } : undefined;
  } catch (e) {
    backups.of[id] = { ...idle, error: failure(e).message };
  }
}

export async function cancelBackUp(id: string) {
  const running = backups.of[id];
  if (!running?.busy || running.stopping) return;
  running.stopping = true;
  try {
    await backupsApi.cancelBackUp(id);
  } catch (e) {
    running.stopping = false;
    running.error = failure(e).message;
  }
}
