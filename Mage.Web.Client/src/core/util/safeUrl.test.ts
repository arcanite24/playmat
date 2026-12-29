import { afterEach, describe, expect, it, vi } from 'vitest';
import { assertSafeRedirectUrl } from './safeUrl';

afterEach(() => {
  vi.unstubAllGlobals();
});

function stubLocation(protocol: string, hostname: string) {
  vi.stubGlobal('window', { location: { protocol, hostname } });
}

describe('assertSafeRedirectUrl', () => {
  it('allows https URLs regardless of page origin', () => {
    stubLocation('https:', 'play.example.com');
    expect(assertSafeRedirectUrl('https://id.example.test/logout?state=xyz')).toBe(
      'https://id.example.test/logout?state=xyz',
    );
    expect(assertSafeRedirectUrl('https://github.com/login/oauth/authorize?client_id=1&state=abc')).toBe(
      'https://github.com/login/oauth/authorize?client_id=1&state=abc',
    );
  });

  it('allows https URLs when window is undefined', () => {
    vi.stubGlobal('window', undefined);
    expect(assertSafeRedirectUrl('https://id.example.test/auth')).toBe('https://id.example.test/auth');
  });

  it('allows http URLs targeting localhost or 127.0.0.1 even on https origin', () => {
    stubLocation('https:', 'play.example.com');
    expect(assertSafeRedirectUrl('http://localhost:8080/auth?state=1')).toBe('http://localhost:8080/auth?state=1');
    expect(assertSafeRedirectUrl('http://127.0.0.1:9000/callback')).toBe('http://127.0.0.1:9000/callback');
  });

  it('allows http URLs targeting localhost or 127.0.0.1 when window is undefined', () => {
    vi.stubGlobal('window', undefined);
    expect(assertSafeRedirectUrl('http://localhost:8080/auth')).toBe('http://localhost:8080/auth');
    expect(assertSafeRedirectUrl('http://127.0.0.1/logout')).toBe('http://127.0.0.1/logout');
  });

  it('allows http URLs when the current page is served over http', () => {
    stubLocation('http:', '192.168.1.50');
    expect(assertSafeRedirectUrl('http://id.lan:8080/auth')).toBe('http://id.lan:8080/auth');
  });

  it('allows http URLs when the current page hostname is localhost or 127.0.0.1', () => {
    stubLocation('https:', 'localhost');
    expect(assertSafeRedirectUrl('http://id.dev/auth')).toBe('http://id.dev/auth');

    stubLocation('https:', '127.0.0.1');
    expect(assertSafeRedirectUrl('http://id.dev/auth')).toBe('http://id.dev/auth');
  });

  it('rejects non-local http URLs on an https origin', () => {
    stubLocation('https:', 'play.example.com');
    expect(() => assertSafeRedirectUrl('http://evil.example/phish')).toThrow(/HTTP/i);
    expect(() => assertSafeRedirectUrl('http://localhost.evil.example/phish')).toThrow(/HTTP/i);
  });

  it('rejects non-local http URLs when window is undefined', () => {
    vi.stubGlobal('window', undefined);
    expect(() => assertSafeRedirectUrl('http://evil.example/phish')).toThrow(/HTTP/i);
  });

  it('rejects dangerous protocols', () => {
    stubLocation('http:', 'localhost');
    expect(() => assertSafeRedirectUrl('javascript:alert(1)')).toThrow(/Unsafe redirect protocol/);
    expect(() => assertSafeRedirectUrl('JAVASCRIPT:alert(1)')).toThrow(/Unsafe redirect protocol/);
    expect(() => assertSafeRedirectUrl('  javascript:alert(1)')).toThrow(/Unsafe redirect protocol/);
    expect(() => assertSafeRedirectUrl('data:text/html,<script>alert(1)</script>')).toThrow(/Unsafe redirect protocol/);
    expect(() => assertSafeRedirectUrl('vbscript:msgbox(1)')).toThrow(/Unsafe redirect protocol/);
    expect(() => assertSafeRedirectUrl('file:///etc/passwd')).toThrow(/Unsafe redirect protocol/);
    expect(() => assertSafeRedirectUrl('ftp://example.com/file')).toThrow(/Unsafe redirect protocol/);
  });

  it('rejects invalid or relative URLs', () => {
    stubLocation('https:', 'play.example.com');
    expect(() => assertSafeRedirectUrl('')).toThrow(/Invalid redirect URL/);
    expect(() => assertSafeRedirectUrl('/relative/path')).toThrow(/Invalid redirect URL/);
    expect(() => assertSafeRedirectUrl('not a url')).toThrow(/Invalid redirect URL/);
  });
});
