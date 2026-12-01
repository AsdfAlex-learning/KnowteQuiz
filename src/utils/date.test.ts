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

  it('treats today as due and a future local day as not due', () => {
    const today = new Date(2026, 0, 9, 18, 30);

    expect(isDueOnOrBefore('2026-01-09', today)).toBe(true);
    expect(isDueOnOrBefore('2026-01-08', today)).toBe(true);
    expect(isDueOnOrBefore('2026-01-10', today)).toBe(false);
  });
});
