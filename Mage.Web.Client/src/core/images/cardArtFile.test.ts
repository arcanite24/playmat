import { describe, expect, test } from 'vitest';
import { CARD_HEIGHT, CARD_WIDTH, cardCrop, MAX_UPLOAD_BYTES, outputSize, packPicture, toBase64 } from './cardArtFile';

const shape = CARD_WIDTH / CARD_HEIGHT;

describe('a picture cut to a card', () => {
  test('a wide picture loses its sides, and slides left and right', () => {
    const middle = cardCrop(2000, 1000);
    expect(middle.width / middle.height).toBeCloseTo(shape);
    expect(middle.slides).toBe('x');
    expect(middle.x).toBeCloseTo((2000 - middle.width) / 2);
    expect(cardCrop(2000, 1000, 0).x).toBe(0);
    expect(cardCrop(2000, 1000, 1).x + middle.width).toBeCloseTo(2000);
    expect(cardCrop(2000, 1000, 7).x).toBe(cardCrop(2000, 1000, 1).x);
  });

  test('a tall picture loses top and bottom; a card keeps everything', () => {
    expect(cardCrop(500, 3000, 1)).toMatchObject({ x: 0, width: 500, slides: 'y' });
    expect(cardCrop(CARD_WIDTH, CARD_HEIGHT)).toEqual({ x: 0, y: 0, width: CARD_WIDTH, height: CARD_HEIGHT, slides: null });
  });

  test('a large picture is made a card’s size, a small one is not blown up', () => {
    expect(outputSize(cardCrop(4000, 4000))).toEqual({ width: CARD_WIDTH, height: CARD_HEIGHT });
    const small = outputSize(cardCrop(300, 1000));
    expect(small.width).toBe(300);
    expect(small.width / small.height).toBeCloseTo(shape, 2);
  });
});

function canvasGiving(size: (type: string, quality: number) => { type: string; bytes: number }): HTMLCanvasElement {
  return {
    toBlob: (done: (blob: Blob | null) => void, type: string, quality: number) => {
      const made = size(type, quality);
      done(new Blob([new Uint8Array(made.bytes)], { type: made.type }));
    },
  } as unknown as HTMLCanvasElement;
}

describe('packing the picture', () => {
  test('lowers the quality until it fits', async () => {
    const blob = await packPicture(canvasGiving((type, quality) => ({ type, bytes: Math.round(quality * 700 * 1024) })));
    expect(blob?.type).toBe('image/webp');
    expect(blob!.size).toBeLessThanOrEqual(MAX_UPLOAD_BYTES);
    expect(blob!.size).toBeGreaterThan(400 * 1024);
  });

  test('a browser without WebP writes JPEG, never the PNG it falls back to', async () => {
    const blob = await packPicture(canvasGiving((type) => ({ type: type === 'image/webp' ? 'image/png' : type, bytes: 10 })));
    expect(blob?.type).toBe('image/jpeg');
  });

  test('gives up on a picture that never fits', async () => {
    expect(await packPicture(canvasGiving((type) => ({ type, bytes: MAX_UPLOAD_BYTES + 1 })))).toBeNull();
  });

  test('base64 of a picture longer than one piece', async () => {
    const bytes = Uint8Array.from({ length: 70_001 }, (_, i) => i % 251);
    const text = await toBase64(new Blob([bytes]));
    expect(Uint8Array.from(atob(text), (c) => c.charCodeAt(0))).toEqual(bytes);
  });
});
