import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  DEFAULT_BROWSER_MODELS,
  findModel,
  formatBytes,
  HF_MANIFEST_URL,
  resolveVariant,
} from './catalog';
import { parsePmWebHeader } from './webgpuRuntime';

describe('browser AI catalog and format parser', () => {
  it('ships 5 versioned non-WotC models ordered from tiny to flagship', () => {
    expect(DEFAULT_BROWSER_MODELS).toHaveLength(5);
    expect(DEFAULT_BROWSER_MODELS.map((m) => m.id)).toEqual([
      'sparkthopter-v1',
      'spellweaver-v1',
      'riftmage-v1',
      'grand-artificer-v1',
      'astral-wyrm-v1',
    ]);
    for (let i = 1; i < DEFAULT_BROWSER_MODELS.length; i++) {
      expect(DEFAULT_BROWSER_MODELS[i].paramsM).toBeGreaterThan(DEFAULT_BROWSER_MODELS[i - 1].paramsM);
    }
    expect(HF_MANIFEST_URL).toContain('huggingface.co/nerijs/playmat-ai-checkpoints/resolve/main/browser/manifest.json');
  });

  it('resolves q4_0 compact variants on larger models and falls back to default quant on tiny models', () => {
    const wyrm = findModel(DEFAULT_BROWSER_MODELS, 'astral-wyrm-v1')!;
    expect(resolveVariant(wyrm, 'q4_0')?.quant).toBe('q4_0');
    expect(resolveVariant(wyrm, 'q8_0')?.quant).toBe('q8_0');

    const thopter = findModel(DEFAULT_BROWSER_MODELS, 'sparkthopter-v1')!;
    expect(resolveVariant(thopter, 'q4_0')?.quant).toBe('q8_0');
  });

  it('formats byte counts cleanly', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1024)).toBe('1.0 KB');
    expect(formatBytes(36_700_000)).toBe('35.0 MB');
  });

  it('parses PMWB v1 headers with 16-byte prefix and aligned data offsets', () => {
    const headerJson = JSON.stringify({ arch: 'txv2', quant: 'q8_0', cfg: { d: 384 }, tensors: [] });
    const hBytes = new TextEncoder().encode(headerJson);
    const pad = (16 - ((16 + hBytes.byteLength) % 16)) % 16;
    const buf = new Uint8Array(16 + hBytes.byteLength + pad);
    buf.set([0x50, 0x4d, 0x57, 0x42], 0);
    const dv = new DataView(buf.buffer);
    dv.setUint32(4, 1, true);
    dv.setUint32(8, hBytes.byteLength, true);
    dv.setUint32(12, 0, true);
    buf.set(hBytes, 16);

    const parsed = parsePmWebHeader(buf);
    expect(parsed.header.arch).toBe('txv2');
    expect(parsed.header.quant).toBe('q8_0');
    expect(parsed.dataOffset).toBe(16 + hBytes.byteLength + pad);
    expect(parsed.dataOffset % 16).toBe(0);
  });

  it('parses a real Rust-exported PMWB v1 fixture file', () => {
    const fixturePath = resolve(__dirname, '../../../../rust/crates/playmat-infer/tests/fixtures/txv2_q8_0.pmweb');
    const bytes = new Uint8Array(readFileSync(fixturePath));
    const parsed = parsePmWebHeader(bytes);
    expect(parsed.header.arch).toBe('txv2');
    expect(parsed.header.quant).toBe('q8_0');
    expect(parsed.header.tensors.length).toBeGreaterThan(10);
    expect(parsed.dataOffset % 16).toBe(0);
  });
});
