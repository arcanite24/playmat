/** Turns a picture from the player's device into a card's: cut to a card's shape, sized down and packed small. */

export const CARD_WIDTH = 745;
export const CARD_HEIGHT = 1040;
/** as the server's limit (PictureCheck.java, card_art.rs) */
export const MAX_UPLOAD_BYTES = 512 * 1024;
/** what a browser can be asked to open without the tab running out of memory */
export const MAX_FILE_BYTES = 40 * 1024 * 1024;
/** the least a picture needs across after the cut, to be worth looking at */
export const MIN_WIDTH = 200;
export const PICTURE_TYPES = 'image/png,image/jpeg,image/webp,image/avif,image/gif';

export interface Crop {
  x: number;
  y: number;
  width: number;
  height: number;
  /** which way the picture is longer than a card, so where it can slide */
  slides: 'x' | 'y' | null;
}

/** The largest card-shaped part of a picture; `position` (0 to 1) slides it along the side that is too long. */
export function cardCrop(width: number, height: number, position = 0.5): Crop {
  const shape = CARD_WIDTH / CARD_HEIGHT;
  const at = Math.min(1, Math.max(0, position));
  const wide = height * shape;
  if (width - wide > 1) return { x: (width - wide) * at, y: 0, width: wide, height, slides: 'x' };
  const tall = width / shape;
  if (height - tall > 1) return { x: 0, y: (height - tall) * at, width, height: tall, slides: 'y' };
  return { x: 0, y: 0, width, height, slides: null };
}

/** The picture's size on the card: a card's own, or less for a small picture (never blown up). */
export function outputSize(crop: Crop): { width: number; height: number } {
  const scale = Math.min(1, crop.width / CARD_WIDTH);
  return { width: Math.round(CARD_WIDTH * scale), height: Math.round(CARD_HEIGHT * scale) };
}

function encode(canvas: HTMLCanvasElement, type: string, quality: number): Promise<Blob | null> {
  return new Promise((resolve) => canvas.toBlob(resolve, type, quality));
}

/** WebP, or JPEG where the browser can't write WebP (Safari), at the best quality that fits the server's limit. */
export async function packPicture(canvas: HTMLCanvasElement): Promise<Blob | null> {
  for (const quality of [0.9, 0.82, 0.72, 0.6, 0.45]) {
    let blob = await encode(canvas, 'image/webp', quality);
    // a browser that can't write a type hands back a PNG instead
    if (blob?.type !== 'image/webp') blob = await encode(canvas, 'image/jpeg', quality);
    if (blob && blob.size <= MAX_UPLOAD_BYTES) return blob;
  }
  return null;
}

/** The picture as it goes on the card; null when it can't be made small enough. */
export async function cardPicture(source: ImageBitmap, position: number): Promise<Blob | null> {
  const crop = cardCrop(source.width, source.height, position);
  const canvas = document.createElement('canvas');
  const size = outputSize(crop);
  canvas.width = size.width;
  canvas.height = size.height;
  const context = canvas.getContext('2d');
  if (!context) return null;
  // see-through parts (a card cut out with round corners) are dark like a card's border, not whatever lies below
  context.fillStyle = '#171310';
  context.fillRect(0, 0, size.width, size.height);
  context.imageSmoothingQuality = 'high';
  context.drawImage(source, crop.x, crop.y, crop.width, crop.height, 0, 0, size.width, size.height);
  return packPicture(canvas);
}

export async function toBase64(blob: Blob): Promise<string> {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let text = '';
  for (let start = 0; start < bytes.length; start += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(start, start + 0x8000));
  }
  return btoa(text);
}
