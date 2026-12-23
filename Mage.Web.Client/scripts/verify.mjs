#!/usr/bin/env node
// Runs Web Client checks concurrently so single-threaded tsc, eslint, and a11y overlap with Vitest.
// Usage: node scripts/verify.mjs [--build]
import { spawn } from 'node:child_process';

const withBuild = process.argv.includes('--build');
const npmCmd = process.platform === 'win32' ? 'npm.cmd' : 'npm';

function runStep(label, args) {
  const start = Date.now();
  return new Promise((resolve) => {
    const child = spawn(npmCmd, args, {
      stdio: ['ignore', 'pipe', 'pipe'],
      env: process.env,
    });
    const chunks = [];
    child.stdout.on('data', (chunk) => chunks.push(chunk));
    child.stderr.on('data', (chunk) => chunks.push(chunk));
    child.on('error', (err) => {
      const secs = ((Date.now() - start) / 1000).toFixed(1);
      resolve({ label, status: 1, secs, output: `${err.message}\n` });
    });
    child.on('close', (code) => {
      const secs = ((Date.now() - start) / 1000).toFixed(1);
      const status = code ?? 1;
      const output = Buffer.concat(chunks).toString('utf8');
      resolve({ label, status, secs, output });
    });
  });
}

function report(result) {
  const tag = result.status === 0 ? 'ok  ' : 'FAIL';
  process.stdout.write(`  ${tag} [web] ${result.label} (${result.secs}s)\n`);
  if (result.status !== 0 && result.output.trim().length > 0) {
    process.stdout.write(`\n--- [web] ${result.label} output ---\n${result.output}\n--- end [web] ${result.label} ---\n\n`);
  }
}

async function main() {
  const wallStart = Date.now();
  const parallelSteps = [
    ['typecheck', ['run', 'typecheck']],
    ['lint', ['run', 'lint']],
    ['test:a11y', ['run', 'test:a11y']],
    ['test:unit', ['run', 'test:unit']],
  ];

  const results = await Promise.all(
    parallelSteps.map(([label, args]) => runStep(label, args).then((res) => {
      report(res);
      return res;
    })),
  );

  let failed = results.some((r) => r.status !== 0);

  if (!failed && withBuild) {
    for (const [label, args] of [
      ['build:vite', ['run', 'build:vite']],
      ['size', ['run', 'size']],
    ]) {
      const res = await runStep(label, args);
      report(res);
      if (res.status !== 0) {
        failed = true;
        break;
      }
    }
  }

  const totalSecs = ((Date.now() - wallStart) / 1000).toFixed(1);
  process.stdout.write(`[web] verify ${failed ? 'FAILED' : 'passed'} in ${totalSecs}s\n`);
  process.exit(failed ? 1 : 0);
}

main();
