// Deterministic OpenAI-compatible stub used by the E2E suite.
//
// The quiz engine accepts a single non-streaming completion body even when the
// request asks for `stream: true` (see `extract_completion` in quiz_engine.rs),
// so this server always answers with one fixed quiz. The answers are stable:
// both questions are single-choice with "A" as the correct answer, which lets
// the specs deliberately pick a wrong option.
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
    // Drain the request body; its content is intentionally ignored because the
    // stub always returns the same two questions regardless of note, count or
    // language.
    req.on('end', () => {
      sendJson(res, 200, {
        id: 'chatcmpl-stub',
        object: 'chat.completion',
        created: Math.floor(Date.now() / 1000),
        model: 'stub-model',
        choices: [
          {
            index: 0,
            message: { role: 'assistant', content: JSON.stringify(QUIZ) },
            finish_reason: 'stop',
          },
        ],
        usage: { prompt_tokens: 10, completion_tokens: 20, total_tokens: 30 },
      });
    });
    req.resume();
    return;
  }

  res.writeHead(404, { 'Content-Type': 'text/plain' });
  res.end('not found');
});

server.listen(PORT, '127.0.0.1', () => {
  console.log(`stub llm listening on http://127.0.0.1:${PORT}`);
});
