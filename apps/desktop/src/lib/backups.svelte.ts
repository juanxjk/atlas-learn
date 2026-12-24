// Backups being made. Kept here and not in the Profiles screen, so a slow one still shows its
// result after the user left the screen and came back.
import { backupsApi, failure, type BackupForm } from "./api";
import { t } from "./i18n.svelte";

export type BackupState = { busy: boolean; path: string | null; error: string };

export const backups = $state({ of: {} as Record<string, BackupState | undefined> });

export async function backUp(id: string, form: BackupForm) {
  if (backups.of[id]?.busy) return;
  backups.of[id] = { busy: true, path: null, error: "" };
  try {
    const made = await backupsApi.backUp(id, form, t("backup.pickDestination"));
    backups.of[id] = made ? { busy: false, path: made.path, error: "" } : undefined;
  } catch (e) {
    backups.of[id] = { busy: false, path: null, error: failure(e).message };
  }
}
