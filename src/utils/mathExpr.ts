/**
 * Safe arithmetic expression evaluator for function-plot whiteboards.
 *
 * Deliberately NOT eval/new Function: expressions come from LLM output. Only
 * numbers, declared variable names, the operators + - * / ^ and parentheses,
 * plus a fixed whitelist of functions are accepted; anything else throws.
 * Grammar (standard precedence, right-associative ^):
 *
 *   expr   := term (('+' | '-') term)*
 *   term   := power (('*' | '/') power)*
 *   power  := unary ('^' power)?
 *   unary  := ('+' | '-') unary | primary
 *   primary := number | ident | ident '(' args ')' | '(' expr ')'
 */

type Token =
  | { type: 'number'; value: number }
  | { type: 'ident'; value: string }
  | { type: 'op'; value: '+' | '-' | '*' | '/' | '^' }
  | { type: 'paren'; value: '(' | ')' }
  | { type: 'comma' };

export class ExpressionError extends Error {}

const FUNCTIONS: Record<string, (...args: number[]) => number> = {
  sin: Math.sin,
  cos: Math.cos,
  tan: Math.tan,
  exp: Math.exp,
  ln: Math.log,
  log: Math.log10,
  sqrt: Math.sqrt,
  abs: Math.abs,
  pow: Math.pow,
  min: Math.min,
  max: Math.max,
};

const MAX_EXPRESSION_LENGTH = 200;

function tokenize(input: string): Token[] {
  if (input.length > MAX_EXPRESSION_LENGTH) {
    throw new ExpressionError('expression too long');
  }
  const tokens: Token[] = [];
  let i = 0;
  while (i < input.length) {
    const c = input[i];
    if (c === ' ' || c === '\t') {
      i++;
      continue;
    }
    if (/[0-9.]/.test(c)) {
      let j = i;
      while (j < input.length && /[0-9.]/.test(input[j])) j++;
      const raw = input.slice(i, j);
      const value = Number(raw);
      if (!Number.isFinite(value) || raw === '.') throw new ExpressionError(`bad number: ${raw}`);
      tokens.push({ type: 'number', value });
      i = j;
      continue;
    }
    if (/[a-zA-Z_]/.test(c)) {
      let j = i;
      while (j < input.length && /[a-zA-Z0-9_]/.test(input[j])) j++;
      tokens.push({ type: 'ident', value: input.slice(i, j) });
      i = j;
      continue;
    }
    if (c === '+' || c === '-' || c === '*' || c === '/' || c === '^') {
      tokens.push({ type: 'op', value: c });
      i++;
      continue;
    }
    if (c === '(' || c === ')') {
      tokens.push({ type: 'paren', value: c });
      i++;
      continue;
    }
    if (c === ',') {
      tokens.push({ type: 'comma' });
      i++;
      continue;
    }
    throw new ExpressionError(`character not allowed: ${c}`);
  }
  return tokens;
}

/**
 * Parses `expression` and returns a function of the variable bindings.
 * Throws ExpressionError on any syntax/semantic violation.
 */
export function compileExpression(
  expression: string,
  variableNames: readonly string[]
): (vars: Record<string, number>) => number {
  const tokens = tokenize(expression);
  let pos = 0;
  const names = new Set(variableNames);

  const peek = (): Token | undefined => tokens[pos];
  const next = (): Token => {
    const token = tokens[pos];
    if (!token) throw new ExpressionError('unexpected end of expression');
    pos++;
    return token;
  };
  const expectParen = (value: '(' | ')') => {
    const token = next();
    if (token.type !== 'paren' || token.value !== value) {
      throw new ExpressionError(`expected ${value}`);
    }
  };

  function parseExpr(): (vars: Record<string, number>) => number {
    let left = parseTerm();
    for (;;) {
      const token = peek();
      if (token?.type === 'op' && (token.value === '+' || token.value === '-')) {
        next();
        const right = parseTerm();
        const op = token.value;
        const l = left;
        left = (vars) => (op === '+' ? l(vars) + right(vars) : l(vars) - right(vars));
      } else {
        return left;
      }
    }
  }

  function parseTerm(): (vars: Record<string, number>) => number {
    let left = parsePower();
    for (;;) {
      const token = peek();
      if (token?.type === 'op' && (token.value === '*' || token.value === '/')) {
        next();
        const right = parsePower();
        const op = token.value;
        const l = left;
        left = (vars) => (op === '*' ? l(vars) * right(vars) : l(vars) / right(vars));
      } else {
        return left;
      }
    }
  }

  function parsePower(): (vars: Record<string, number>) => number {
    const base = parseUnary();
    const token = peek();
    if (token?.type === 'op' && token.value === '^') {
      next();
      const exponent = parsePower();
      return (vars) => Math.pow(base(vars), exponent(vars));
    }
    return base;
  }

  function parseUnary(): (vars: Record<string, number>) => number {
    const token = peek();
    if (token?.type === 'op' && (token.value === '+' || token.value === '-')) {
      next();
      const operand = parseUnary();
      return token.value === '-' ? (vars) => -operand(vars) : operand;
    }
    return parsePrimary();
  }

  function parsePrimary(): (vars: Record<string, number>) => number {
    const token = next();
    if (token.type === 'number') {
      const value = token.value;
      return () => value;
    }
    if (token.type === 'paren' && token.value === '(') {
      const inner = parseExpr();
      expectParen(')');
      return inner;
    }
    if (token.type === 'ident') {
      const name = token.value;
      const after = peek();
      if (after?.type === 'paren' && after.value === '(') {
        if (!(name in FUNCTIONS)) {
          throw new ExpressionError(`unknown function: ${name}`);
        }
        next();
        const args: Array<(vars: Record<string, number>) => number> = [];
        if (!(peek()?.type === 'paren' && (peek() as { value: string }).value === ')')) {
          args.push(parseExpr());
          while (peek()?.type === 'comma') {
            next();
            args.push(parseExpr());
          }
        }
        expectParen(')');
        const fn = FUNCTIONS[name];
        return (vars) => fn(...args.map((arg) => arg(vars)));
      }
      if (!names.has(name)) {
        throw new ExpressionError(`unknown variable: ${name}`);
      }
      return (vars) => {
        const value = vars[name];
        if (typeof value !== 'number' || !Number.isFinite(value)) {
          throw new ExpressionError(`variable ${name} is not a finite number`);
        }
        return value;
      };
    }
    throw new ExpressionError('unexpected token');
  }

  const evaluate = parseExpr();
  if (pos !== tokens.length) throw new ExpressionError('trailing tokens in expression');
  return evaluate;
}

/** Convenience wrapper: evaluate once with the given bindings. */
export function evaluateExpression(
  expression: string,
  variableNames: readonly string[],
  vars: Record<string, number>
): number {
  return compileExpression(expression, variableNames)(vars);
}

/** Sample a compiled expression over an x range, skipping non-finite points.
 * Returns [x, y] pairs suitable for an SVG polyline. */
export function sampleCurve(
  expression: string,
  variableNames: readonly string[],
  vars: Record<string, number>,
  xRange: [number, number],
  samples = 160
): Array<[number, number]> {
  const evaluate = compileExpression(expression, variableNames);
  const [start, end] = xRange;
  const points: Array<[number, number]> = [];
  for (let i = 0; i <= samples; i++) {
    const x = start + ((end - start) * i) / samples;
    try {
      const y = evaluate({ ...vars, x });
      if (Number.isFinite(y)) points.push([x, y]);
    } catch {
      // A single bad sample (e.g. ln of a negative) must not kill the curve.
    }
  }
  return points;
}
