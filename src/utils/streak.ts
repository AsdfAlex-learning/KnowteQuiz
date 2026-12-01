import type { WorkspaceState } from '@/types/settings';
import { parseLocalDateOnly } from './date';

/**
 * Update the daily activity streak in workspace state.
 *
 * Rules:
 * - If last_active_date is today → no change.
 * - If last_active_date is yesterday → streak + 1.
 * - If last_active_date is older or null → streak = 1.
 * - Always sets last_active_date to today.
 */
export function updateStreak(workspace: WorkspaceState): void {
  const today = localDateKey();
  const last = workspace.last_active_date;

  if (last === today) return;

  if (last) {
    const diff = daysBetween(last, today);
    workspace.streak_days = diff === 1 ? (workspace.streak_days ?? 0) + 1 : 1;
  } else {
    workspace.streak_days = 1;
  }

  workspace.last_active_date = today;
}

function localDateKey(date = new Date()): string {
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
}

function daysBetween(a: string, b: string): number {
  const da = parseLocalDateOnly(a);
  const db = parseLocalDateOnly(b);
  if (!da || !db) return 0;
  return Math.round((db.getTime() - da.getTime()) / 86_400_000);
}
