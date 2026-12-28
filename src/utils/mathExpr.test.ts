import { describe, expect, it } from 'vitest';
import { ExpressionError, compileExpression, evaluateExpression, sampleCurve } from './mathExpr';

describe('mathExpr', () => {
  it('evaluates arithmetic with correct precedence', () => {
    expect(evaluateExpression('1 + 2 * 3', [], {})).toBe(7);
    expect(evaluateExpression('(1 + 2) * 3', [], {})).toBe(9);
    expect(evaluateExpression('2 ^ 3 ^ 2', [], {})).toBe(512);
    expect(evaluateExpression('-3 + 1', [], {})).toBe(-2);
  });

  it('evaluates whitelisted functions', () => {
    expect(evaluateExpression('sin(0)', [], {})).toBe(0);
    expect(evaluateExpression('max(2, 5) + min(1, -1)', [], {})).toBe(4);
    expect(evaluateExpression('pow(2, 10)', [], {})).toBe(1024);
  });

  it('binds declared variables', () => {
    expect(evaluateExpression('A * sin(w * x)', ['A', 'w', 'x'], { A: 2, w: 1, x: 0 })).toBe(0);
    expect(evaluateExpression('a * x + b', ['a', 'b', 'x'], { a: 2, b: 1, x: 3 })).toBe(7);
  });

  it('rejects injection attempts and unknown identifiers', () => {
    for (const hostile of [
      'alert(1)',
      'x; fetch("http://evil")',
      'window.location',
      'constructor("return 1")()',
      'x = 1',
      '`${process.env}`',
    ]) {
      expect(() => compileExpression(hostile, ['x'])).toThrow(ExpressionError);
    }
  });

  it('rejects undeclared variables and unknown functions', () => {
    expect(() => compileExpression('a * x', ['x'])).toThrow(ExpressionError);
    expect(() => compileExpression('foo(x)', ['x'])).toThrow(ExpressionError);
  });

  it('rejects malformed input', () => {
    expect(() => compileExpression('', [])).toThrow(ExpressionError);
    expect(() => compileExpression('1 +', [])).toThrow(ExpressionError);
    expect(() => compileExpression('(1 + 2', [])).toThrow(ExpressionError);
    expect(() => compileExpression('1 2', [])).toThrow(ExpressionError);
    expect(() => compileExpression('x'.repeat(201), ['x'])).toThrow(ExpressionError);
  });

  it('rejects non-finite variable values at evaluation time', () => {
    const evaluate = compileExpression('a * x', ['a', 'x']);
    expect(() => evaluate({ a: Number.NaN, x: 1 })).toThrow(ExpressionError);
  });

  it('samples a curve and skips non-finite points', () => {
    const points = sampleCurve('ln(x)', ['x'], {}, [1, Math.E], 4);
    expect(points.length).toBeGreaterThan(0);
    for (const [x, y] of points) {
      expect(Number.isFinite(x)).toBe(true);
      expect(Number.isFinite(y)).toBe(true);
    }
    // ln of negative samples would throw inside evaluation; they are skipped.
    const wide = sampleCurve('sqrt(x)', ['x'], {}, [-1, 1], 4);
    expect(wide.length).toBeGreaterThan(0);
    expect(wide.length).toBeLessThanOrEqual(5);
  });
});
