import { render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { api } from '../connection';
import { queryClient } from '../queries';
import { CardArtContext, usePeek } from '../ui/cardStyles';
import { CardFace } from '../ui/CardFace';
import { cardArtUrl, loadCardArt, removeCardArt, uploadCardArt, useCardArt } from './cardArt';
import { useSession } from './session';
import { useSettings } from './settings';

vi.mock('../../core/images/useCardImage', () => ({ useCardImage: (card: unknown) => (card ? 'https://printed.test/card.jpg' : null) }));

const ring = { card: 'Sol Ring', picture: 'aa', fullCard: false, size: 1, updatedAt: 1 };

beforeEach(() => {
  useSession.setState({ phase: 'signedIn', userName: 'Alice', serverUrl: 'wss://cards.example.test/ws' });
  useSettings.getState().update({ paintedArt: true, cardStyles: 'all' });
  queryClient.setQueryData(['serverInfo'], { accounts: true, cardArt: true });
  useCardArt.setState({ players: {} });
});

afterEach(() => {
  vi.restoreAllMocks();
  usePeek.setState({ on: false });
  queryClient.clear();
});

describe('the art store', () => {
  test('keeps lists by player and remembers who has none', async () => {
    const ask = vi.spyOn(api, 'cardArtOf').mockResolvedValue([{ name: 'BOB', art: [ring] }]);
    await loadCardArt(['Bob', 'Cleo', 'bob', '']);
    expect(ask).toHaveBeenCalledTimes(1);
    expect(useCardArt.getState().players).toEqual({ bob: { 'Sol Ring': ring }, cleo: {} });

    // the same answer again keeps the same objects, so cards don't redraw
    const before = useCardArt.getState().players;
    vi.mocked(api.cardArtOf).mockResolvedValue([{ name: 'BOB', art: [{ ...ring }] }]);
    await loadCardArt(['Bob', 'Cleo']);
    expect(useCardArt.getState().players).toBe(before);
  });

  test('does not ask a server without card art', async () => {
    const ask = vi.spyOn(api, 'cardArtOf');
    queryClient.setQueryData(['serverInfo'], { accounts: true });
    await loadCardArt(['Bob']);
    expect(ask).not.toHaveBeenCalled();
  });

  test('an upload shows at once, and an older answer does not undo it', async () => {
    let answer: (value: []) => void = () => {};
    vi.spyOn(api, 'cardArtOf').mockReturnValue(new Promise((resolve) => { answer = resolve; }));
    vi.spyOn(api, 'cardArtUpload').mockResolvedValue(ring);
    vi.spyOn(api, 'cardArtRemove').mockResolvedValue(true);
    const asking = loadCardArt(['Alice']);
    await uploadCardArt('Sol Ring', 'data', false);
    answer([]);
    await asking;
    expect(useCardArt.getState().players.alice).toEqual({ 'Sol Ring': ring });
    await removeCardArt('Sol Ring');
    expect(useCardArt.getState().players.alice).toEqual({});
  });

  test('another account starts with nothing', () => {
    useCardArt.setState({ players: { alice: { 'Sol Ring': ring } } });
    useSession.setState({ userName: 'Bob' });
    expect(useCardArt.getState().players).toEqual({});
  });

  test('pictures are beside the server the player is signed in to', () => {
    expect(cardArtUrl('aa', 'wss://cards.test/ws', 'cards.test')).toBe('/card-art/aa');
    expect(cardArtUrl('aa', 'wss://cards.test/ws', 'localhost')).toBe('https://cards.test/card-art/aa');
    expect(cardArtUrl('aa', 'ws://10.0.0.2:17180', 'localhost:5173')).toBe('http://10.0.0.2:17180/card-art/aa');
    expect(cardArtUrl('aa', 'ws://localhost:17172', 'localhost:5173')).toBe('http://localhost:17174/card-art/aa');
  });
});

describe('a card with uploaded art', () => {
  const src = () => document.querySelector('img')?.getAttribute('src');
  const url = 'https://cards.example.test/card-art/aa';

  test('shows my picture with its name over it, and the printed card on Alt', () => {
    useCardArt.setState({ players: { alice: { 'Sol Ring': ring } } });
    const { rerender } = render(<CardFace card={{ name: 'Sol Ring', cardTypes: ['ARTIFACT'] }} />);
    expect(src()).toBe(url);
    expect(screen.getByText('Artifact').className).toContain('styleType');
    rerender(<CardFace card={{ name: 'Sol Ring' }} printed />);
    expect(src()).toBe('https://printed.test/card.jpg');
  });

  test('is not shown for a token, a hidden card, or with card styles off', () => {
    useCardArt.setState({ players: { alice: { 'Sol Ring': ring } } });
    const token = render(<CardFace card={{ name: 'Sol Ring', isToken: true }} />);
    expect(src()).toBe('https://printed.test/card.jpg');
    token.unmount();
    const hidden = render(<CardFace card={{ name: 'Sol Ring' }} hidden />);
    expect(src()).not.toBe(url);
    hidden.unmount();
    useSettings.getState().update({ cardStyles: 'off' });
    render(<CardFace card={{ name: 'Sol Ring' }} />);
    expect(src()).toBe('https://printed.test/card.jpg');
  });

  test('at a table each card shows its own player’s picture', () => {
    useCardArt.setState({ players: { alice: { 'Sol Ring': ring } } });
    const theirs = { ...ring, picture: 'bb', fullCard: true };
    const artOf = (id: string) => (id === 'p2' ? { 'Sol Ring': theirs } : undefined);
    const { rerender } = render(
      <CardArtContext.Provider value={artOf}><CardFace card={{ name: 'Sol Ring', ownerId: 'p2', controllerId: 'p1' }} /></CardArtContext.Provider>,
    );
    expect(src()).toBe('https://cards.example.test/card-art/bb');
    rerender(<CardArtContext.Provider value={artOf}><CardFace card={{ name: 'Sol Ring', ownerId: 'p1' }} /></CardArtContext.Provider>);
    expect(src()).toBe('https://printed.test/card.jpg');
  });
});
