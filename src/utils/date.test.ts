import { describe, expect, it } from 'vitest';
import { isDueOnOrBefore, parseLocalDateOnly } from './date';

describe('date-only parsing', () => {
  it('keeps the calendar day in the local timezone', () => {
    const parsed = parseLocalDateOnly('2026-01-09');

    expect(parsed?.getFullYear()).toBe(2026);
    expect(parsed?.getMonth()).toBe(0);
    expect(parsed?.getDate()).toBe(9);
  });

  it('rejects impossible or non-date-only values', () => {
    expect(parseLocalDateOnly('2026-02-30')).toBeNull();
    expect(parseLocalDateOnly('2026-01-09T00:00:00Z')).toBeNull();
  });

  it('treats today as due and a future day as not due', () => {
    const today = new Date('2026-01-09T12:00:00Z');

    expect(isDueOnOrBefore('2026-01-09', today)).toBe(true);
    expect(isDueOnOrBefore('2026-01-08', today)).toBe(true);
    expect(isDueOnOrBefore('2026-01-10', today)).toBe(false);
  });

  it('uses the UTC calendar day the backend filters with, not the local one', () => {
    // Still January 9 in UTC, already January 10 in timezones east of UTC.
    const beforeUtcMidnight = new Date('2026-01-09T20:30:00Z');
    // January 10 in UTC, still January 9 in timezones west of UTC.
    const afterUtcMidnight = new Date('2026-01-10T04:00:00Z');

    expect(isDueOnOrBefore('2026-01-10', beforeUtcMidnight)).toBe(false);
    expect(isDueOnOrBefore('2026-01-10', afterUtcMidnight)).toBe(true);
  });

  it('never treats an unparsable review date as due', () => {
    const today = new Date('2026-01-09T12:00:00Z');

    expect(isDueOnOrBefore('2026-02-30', today)).toBe(false);
    expect(isDueOnOrBefore('2026-01-09T00:00:00Z', today)).toBe(false);
    expect(isDueOnOrBefore('', today)).toBe(false);
  });
});
