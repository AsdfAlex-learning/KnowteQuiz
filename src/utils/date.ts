/**
 * Parse a date-only value (`YYYY-MM-DD`) as local midnight.
 *
 * `new Date('2026-01-09')` is parsed as UTC midnight, which displays as
 * January 8 in timezones west of UTC. Review dates are calendar dates, not
 * instants, so they must stay on the same local day.
 */
export function parseLocalDateOnly(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(year, month - 1, day);
  if (date.getFullYear() !== year || date.getMonth() !== month - 1 || date.getDate() !== day) {
    return null;
  }
  return date;
}

/**
 * True when a review date is today or already past.
 *
 * Review dates are written by the Rust backend in UTC and its `due_only` filter
 * compares them against the UTC calendar day, so this has to use the same day.
 * A local-day comparison disagrees with the server list for hours around
 * midnight in every timezone that is not UTC.
 */
export function isDueOnOrBefore(value: string, today = new Date()): boolean {
  if (!parseLocalDateOnly(value)) return false;
  return value.trim() <= today.toISOString().slice(0, 10);
}
