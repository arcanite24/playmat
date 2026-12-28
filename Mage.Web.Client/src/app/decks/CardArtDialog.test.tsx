import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import * as files from '../../core/images/cardArtFile';
import { api } from '../connection';
import { useCardArt } from '../stores/cardArt';
import { useSession } from '../stores/session';
import { CardArtDialog } from './CardArtDialog';

const target = { name: 'Sol Ring' };

beforeEach(() => {
  useSession.setState({ phase: 'signedIn', userName: 'Alice', serverUrl: 'wss://cards.example.test/ws' });
  useCardArt.setState({ players: {} });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const picture = (width: number, height: number) => vi.stubGlobal('createImageBitmap', vi.fn(async () => ({ width, height, close: () => {} })));
const choose = () => fireEvent.change(screen.getByLabelText('Choose a picture', { selector: 'input' }), {
  target: { files: [new File(['x'], 'ring.png', { type: 'image/png' })] },
});

describe('CardArtDialog', () => {
  test('uploads the picture as what the player says it is', async () => {
    picture(745, 1040);
    vi.spyOn(files, 'cardPicture').mockResolvedValue(new Blob(['abc'], { type: 'image/webp' }));
    const upload = vi.spyOn(api, 'cardArtUpload').mockResolvedValue({ card: 'Sol Ring', picture: 'aa', fullCard: true });
    const onClose = vi.fn();
    render(<CardArtDialog target={target} onClose={onClose} />);
    expect(screen.queryByText('Use this picture')).toBeNull();
    choose();
    fireEvent.click(await screen.findByRole('radio', { name: /A finished card/ }));
    fireEvent.click(screen.getByText('Use this picture'));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(upload).toHaveBeenCalledWith('Sol Ring', btoa('abc'), true);
    expect(useCardArt.getState().players.alice['Sol Ring'].picture).toBe('aa');
  });

  test('says why a picture can’t be used', async () => {
    picture(100, 100);
    render(<CardArtDialog target={target} onClose={vi.fn()} />);
    choose();
    expect((await screen.findByRole('alert')).textContent).toContain('too small');
    vi.stubGlobal('createImageBitmap', vi.fn(async () => { throw new Error('no'); }));
    choose();
    await waitFor(() => expect((screen.getByRole('alert')).textContent).toContain('can’t be read'));
  });

  test('takes the picture off, and keeps the dialog open when the server refuses', async () => {
    useCardArt.setState({ players: { alice: { 'Sol Ring': { card: 'Sol Ring', picture: 'aa' } } } });
    const remove = vi.spyOn(api, 'cardArtRemove').mockRejectedValueOnce(new Error('Try later'));
    const onClose = vi.fn();
    render(<CardArtDialog target={target} onClose={onClose} />);
    fireEvent.click(screen.getByText('Remove your picture'));
    expect((await screen.findByRole('alert')).textContent).toContain('Try later');
    expect(onClose).not.toHaveBeenCalled();
    remove.mockResolvedValue(true);
    fireEvent.click(screen.getByText('Remove your picture'));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(useCardArt.getState().players.alice).toEqual({});
  });
});
