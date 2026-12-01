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

/** True when a review date is today or already past in the local timezone. */
export function isDueOnOrBefore(value: string, today = new Date()): boolean {
  const next = parseLocalDateOnly(value);
  if (!next) return false;
  const startOfToday = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  return next.getTime() <= startOfToday.getTime();
}
