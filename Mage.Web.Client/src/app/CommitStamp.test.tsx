import { render, screen } from '@testing-library/react';
import { describe, expect, test } from 'vitest';
import { CommitStamp } from './CommitStamp';
import { displayBaseVersion, extractCommit } from './brand';

describe('brand commit helpers', () => {
  test('extractCommit reads raw SHAs and version suffixes', () => {
    expect(extractCommit('62dc7bcfe454193b27779a1e7a28a0ddaf81d6aa', 'v0.4.0')).toBe('62dc7bcfe454193b27779a1e7a28a0ddaf81d6aa');
    expect(extractCommit('', 'v0.4.0+62dc7bc')).toBe('62dc7bc');
    expect(extractCommit(null, 'sha-62dc7bc')).toBe('62dc7bc');
    expect(extractCommit(null, 'dev')).toBeNull();
  });

  test('displayBaseVersion strips trailing commit suffixes', () => {
    expect(displayBaseVersion('v0.4.0+62dc7bc')).toBe('v0.4.0');
    expect(displayBaseVersion('sha-62dc7bc')).toBe('');
    expect(displayBaseVersion('v0.4.0')).toBe('v0.4.0');
  });
});

describe('CommitStamp (#619)', () => {
  test('renders version and a GitHub link to the running commit', () => {
    render(<CommitStamp prefix="Playmat" version="v0.4.0+62dc7bc" commit="62dc7bcfe454193b27779a1e7a28a0ddaf81d6aa" />);
    expect(screen.getByText('Playmat v0.4.0')).toBeTruthy();
    const link = screen.getByRole('link', { name: 'Running commit 62dc7bc' });
    expect(link.getAttribute('href')).toBe('https://github.com/arcanite24/playmat/commit/62dc7bcfe454193b27779a1e7a28a0ddaf81d6aa');
    expect(link.textContent).toBe('62dc7bc');
  });

  test('falls back to serverCommit when the client build has no commit', () => {
    render(<CommitStamp compact version="dev" commit={null} serverCommit="0f72efb2453473a643f06ade9e6282a8d23f94f3" />);
    const link = screen.getByRole('link', { name: 'Running commit 0f72efb' });
    expect(link.getAttribute('href')).toBe('https://github.com/arcanite24/playmat/commit/0f72efb2453473a643f06ade9e6282a8d23f94f3');
  });

  test('shows server commit separately when client and server commits differ', () => {
    render(
      <CommitStamp
        version="v0.4.0+62dc7bc"
        commit="62dc7bcfe454193b27779a1e7a28a0ddaf81d6aa"
        serverCommit="0f72efb2453473a643f06ade9e6282a8d23f94f3"
      />,
    );
    expect(screen.getByRole('link', { name: 'Running commit 62dc7bc' })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Server commit 0f72efb' })).toBeTruthy();
  });
});
