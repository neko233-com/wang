// Minimal OTLP/HTTP mock collector for the wang-otel lane.
//
// Receives POST /v1/metrics and POST /v1/traces (OTLP/JSON), asserts the
// payload shape, and appends every record to a captured JSON file. Used to
// verify real network export end-to-end without a full OTel collector.
//
// Usage:
//   node examples/embed/otlp_mock_collector.mjs [port]
//
// Env:
//   CAPTURE_FILE  path to write captured records (default .wang-tmp/otel_captured.json)
//   EXPECT_METRICS / EXPECT_TRACES  expected record counts; exit 0 when both
//   are reached, otherwise keep serving until SIGINT.

import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const port = Number(process.argv[2] || process.env.PORT || 4318);
const captureFile =
  process.env.CAPTURE_FILE || path.join('.wang-tmp', 'otel_captured.json');
const expectMetrics = Number(process.env.EXPECT_METRICS || 0);
const expectTraces = Number(process.env.EXPECT_TRACES || 0);

const captured = { metrics: [], traces: [] };
let metricsSeen = 0;
let tracesSeen = 0;

function respond(res, code, body) {
  res.writeHead(code, { 'content-type': 'application/json' });
  res.end(body);
}

function parseBody(req) {
  return new Promise((resolve, reject) => {
    let chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => resolve(Buffer.concat(chunks).toString('utf8')));
    req.on('error', reject);
  });
}

function assertMetrics(list) {
  if (!Array.isArray(list)) throw new Error('metrics payload is not a JSON array');
  for (const m of list) {
    if (typeof m.name !== 'string' || !m.name) throw new Error('metric missing name');
    if (m.type !== 'counter' && m.type !== 'gauge' && m.type !== 'histogram') {
      throw new Error(`metric ${m.name} has unknown type ${m.type}`);
    }
  }
}

function assertTraces(list) {
  if (!Array.isArray(list)) throw new Error('traces payload is not a JSON array');
  for (const s of list) {
    if (typeof s.name !== 'string' || !s.name) throw new Error('span missing name');
    if (typeof s.status !== 'string') throw new Error(`span ${s.name} missing status`);
  }
}

const server = http.createServer(async (req, res) => {
  const body = await parseBody(req);
  if (req.method === 'GET' && req.url === '/health') {
    return respond(res, 200, '{"ok":true}');
  }
  if (req.method !== 'POST') {
    return respond(res, 405, '{"error":"method not allowed"}');
  }

  try {
    const list = JSON.parse(body || '[]');
    if (req.url === '/v1/metrics') {
      assertMetrics(list);
      captured.metrics.push(...list);
      metricsSeen += list.length;
      console.log(`[mock] POST /v1/metrics records=${list.length} bytes=${body.length}`);
    } else if (req.url === '/v1/traces') {
      assertTraces(list);
      captured.traces.push(...list);
      tracesSeen += list.length;
      console.log(`[mock] POST /v1/traces records=${list.length} bytes=${body.length}`);
    } else {
      return respond(res, 404, `{"error":"unknown path ${req.url}"}`);
    }

    fs.mkdirSync(path.dirname(captureFile), { recursive: true });
    fs.writeFileSync(captureFile, JSON.stringify(captured, null, 2));

    if (
      expectMetrics > 0 &&
      expectTraces > 0 &&
      metricsSeen >= expectMetrics &&
      tracesSeen >= expectTraces
    ) {
      console.log('[mock] expected counts reached, flushing and exiting');
      setTimeout(() => process.exit(0), 100);
    }
    respond(res, 200, '{"ok":true}');
  } catch (err) {
    console.error(`[mock] reject ${req.url}: ${err.message}`);
    respond(res, 500, JSON.stringify({ error: err.message }));
  }
});

server.listen(port, '127.0.0.1', () => {
  console.log(`[mock] OTLP collector listening on 127.0.0.1:${port}`);
  console.log(`[mock] capture file: ${captureFile}`);
});
