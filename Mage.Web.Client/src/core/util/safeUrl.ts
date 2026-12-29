const LOCAL_HOSTS = new Set(['localhost', '127.0.0.1']);

/**
 * Validates that a redirect URL uses a safe scheme before passing it to window.location.assign.
 * Allows https: always. Allows http: only when the current page is served over http: or from
 * localhost/127.0.0.1, or when the target hostname itself is localhost/127.0.0.1.
 */
export function assertSafeRedirectUrl(raw: string): string {
  let parsed: URL;
  try {
    parsed = new URL(raw);
  } catch {
    throw new Error('Invalid redirect URL');
  }

  if (parsed.protocol === 'https:') {
    return parsed.href;
  }

  if (parsed.protocol === 'http:') {
    const targetIsLocal = LOCAL_HOSTS.has(parsed.hostname);
    const pageAllowsHttp =
      typeof window !== 'undefined' &&
      (window.location.protocol === 'http:' || LOCAL_HOSTS.has(window.location.hostname));
    if (targetIsLocal || pageAllowsHttp) {
      return parsed.href;
    }
    throw new Error('Insecure HTTP redirect URL is not allowed');
  }

  throw new Error(`Unsafe redirect protocol: ${parsed.protocol}`);
}
