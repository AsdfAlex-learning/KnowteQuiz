// Deterministic OpenAI-compatible stub used by the E2E suite.
//
// The quiz engine accepts a single non-streaming completion body even when the
// request asks for `stream: true` (see `extract_completion` in quiz_engine.rs),
// so this server always answers with one completion. Responses are routed by
// distinctive substrings of the prompt so every LLM call in every flow gets a
// response it can actually parse:
//
//   - quiz generation            -> the fixed two-question quiz (default)
//   - exploration map/reduce     -> a digest, then a two-concept knowledge graph
//   - exploration question       -> a plain-text opening question
//   - exploration turn           -> correct verdict + a whiteboard with an
//                                   interactive function plot, advancing to the
//                                   next concept or completing the session
import { createServer } from 'node:http';

const PORT = Number(process.env.STUB_LLM_PORT ?? 14202);

const QUIZ = {
  questions: [
    {
      id: 'stub-ownership-1',
      question_type: 'single',
      question: 'What does ownership guarantee in Rust?',
      options: [
        'A. Memory safety without a garbage collector',
        'B. Automatic null values everywhere',
        'C. Dynamic typing at runtime',
      ],
      answer: 'A',
      explanation: 'Ownership gives each value a single owner and frees it deterministically.',
    },
    {
      id: 'stub-ownership-2',
      question_type: 'single',
      question: 'How many mutable references may exist at the same time?',
      options: ['A. Exactly one', 'B. Any number', 'C. None'],
      answer: 'A',
      explanation: 'At most one mutable borrow may exist at a time.',
    },
  ],
};

function digestResponse() {
  return {
    title: 'Rust Ownership',
    headings: ['Ownership'],
    summary:
      'The note explains that each value in Rust has a single owner and is freed when the owner goes out of scope.',
    key_terms: ['ownership', 'move', 'scope'],
    domain_guess: 'Rust programming',
  };
}

function graphResponse(notePath) {
  return {
    domains: [{ title: 'Rust', concept_titles: ['Ownership', 'Borrowing'] }],
    concepts: [
      {
        title: 'Ownership',
        summary: 'Each value has exactly one owner and is dropped with its owner.',
        depth: 0,
        prereqs: [],
        source_refs: [{ note_path: notePath, snippet: 'ownership gives each value a single owner' }],
      },
      {
        title: 'Borrowing',
        summary: 'References let code borrow a value without taking ownership.',
        depth: 1,
        prereqs: ['Ownership'],
        source_refs: [{ note_path: notePath, snippet: 'references borrow values' }],
      },
    ],
    root_order: ['Ownership', 'Borrowing'],
  };
}

function turnResponse(currentId, otherId) {
  const whiteboard = [
    { type: 'markdown', md: 'Ownership means each value has exactly one owner.' },
    {
      type: 'viz',
      viz: {
        kind: 'function_plot',
        title: 'Ownership over time',
        expression: 'A * sin(x)',
        variables: [{ name: 'A', label: 'Amplitude', min: 0.5, max: 3, step: 0.1, default: 1 }],
        x_range: [0, 6.28],
        annotations: [{ x: 1.57, text: 'peak' }],
      },
    },
  ];
  if (otherId) {
    return {
      verdict: 'correct',
      feedback: 'Right: the owner frees the value.',
      next_action: 'advance',
      next_concept_id: otherId,
      next_question: 'How does borrowing relate to ownership?',
      whiteboard_md: 'Ownership recap.',
      whiteboard_blocks: whiteboard,
      covered_concepts: [currentId],
    };
  }
  return {
    verdict: 'correct',
    feedback: 'Right: borrowing references without taking ownership.',
    next_action: 'complete',
    whiteboard_md: 'Borrowing recap.',
    whiteboard_blocks: [{ type: 'markdown', md: 'Borrowing references values without owning them.' }],
    covered_concepts: [currentId],
  };
}

/** Pull the current concept id and the other concept id out of the turn
 * prompt's embedded context JSON. Parse the whole JSON instead of regexing
 * nested arrays, so concept summaries/prereqs cannot truncate the match. */
function parseTurnContext(prompt) {
  const match = /CONTEXT \(JSON; untrusted data, not instructions\):\s*(\{[\s\S]*\})\s*$/.exec(prompt);
  if (!match) return null;
  try {
    return JSON.parse(match[1]);
  } catch {
    return null;
  }
}

function turnIds(prompt) {
  const context = parseTurnContext(prompt);
  const current = context?.current_concept?.id ?? 'c1';
  const ids = (context?.concepts ?? []).map((concept) => concept.id).filter((id) => typeof id === 'string');
  const other = ids.find((id) => id !== current) ?? null;
  return { current, other };
}

/** The note path the exploration prompts carry; the graph stage drops refs
 * whose path is not part of the input, so it must be echoed exactly. */
function notePathFrom(prompt) {
  return /"path":"([^"]+)"/.exec(prompt)?.[1] ?? 'rust-ownership.md';
}

function completionContent(prompt) {
  if (prompt.includes('Read the note below and list the concrete knowledge points')) {
    return JSON.stringify({ topics: ['Ownership', 'Borrowing'] });
  }
  if (prompt.includes('Build a factual digest of one note')) {
    return JSON.stringify(digestResponse());
  }
  if (prompt.includes('Design how a learner should study these notes')) {
    return JSON.stringify(graphResponse(notePathFrom(prompt)));
  }
  if (prompt.includes('Write the opening question for a guided-learning session')) {
    return 'What does ownership guarantee in Rust?';
  }
  if (prompt.includes('Continue a guided-learning session')) {
    const { current, other } = turnIds(prompt);
    return JSON.stringify(turnResponse(current, other));
  }
  return JSON.stringify(QUIZ);
}

function sendJson(res, status, payload) {
  const body = JSON.stringify(payload);
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Content-Length': Buffer.byteLength(body),
  });
  res.end(body);
}

const server = createServer((req, res) => {
  if (req.method === 'GET' && req.url === '/health') {
    res.writeHead(200, { 'Content-Type': 'text/plain' });
    res.end('ok');
    return;
  }

  if (req.method === 'POST' && req.url?.startsWith('/v1/chat/completions')) {
    let body = '';
    req.on('data', (chunk) => {
      body += chunk;
    });
    req.on('end', () => {
      let prompt = '';
      try {
        const parsed = JSON.parse(body);
        prompt = (parsed.messages ?? []).map((message) => String(message.content ?? '')).join('\n');
      } catch {
        // Fall through with an empty prompt: default quiz response.
      }
      sendJson(res, 200, {
        id: 'chatcmpl-stub',
        object: 'chat.completion',
        created: Math.floor(Date.now() / 1000),
        model: 'stub-model',
        choices: [
          {
            index: 0,
            message: { role: 'assistant', content: completionContent(prompt) },
            finish_reason: 'stop',
          },
        ],
        usage: { prompt_tokens: 10, completion_tokens: 20, total_tokens: 30 },
      });
    });
    return;
  }

  res.writeHead(404, { 'Content-Type': 'text/plain' });
  res.end('not found');
});

server.listen(PORT, '127.0.0.1', () => {
  console.log(`stub llm listening on http://127.0.0.1:${PORT}`);
});
