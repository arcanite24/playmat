/**
 * Unified input bindings for keyboard, mouse buttons, and standard gamepads.
 * Pure data, matching, conflict resolution, and formatting live here so tests and UI stay framework-free.
 */

export type BindCategory = 'match' | 'passAhead' | 'view' | 'navigation';

export type BindActionId =
  | 'primary'
  | 'secondary1'
  | 'cancel'
  | 'undo'
  | 'passTurn'
  | 'fullControl'
  | 'inspect'
  | 'passEndTurn'
  | 'passNextTurn'
  | 'passMyTurn'
  | 'resolveStack'
  | 'cancelSkip'
  | 'mute'
  | 'zoomIn'
  | 'zoomOut'
  | 'zoomReset'
  | 'openSettings'
  | 'navUp'
  | 'navDown'
  | 'navLeft'
  | 'navRight'
  | 'navPrev'
  | 'navNext';

export interface KeyBind {
  kind: 'key';
  /** KeyboardEvent.code (e.g. 'Space', 'KeyM', 'F4', 'Equal') */
  code: string;
  /** KeyboardEvent.key fallback (e.g. ' ', 'm', 'F4', '=') */
  key: string;
  /** Cross-platform Ctrl (Win/Linux) or Cmd/Ctrl (macOS) */
  mod?: boolean;
  ctrl?: boolean;
  alt?: boolean;
  shift?: boolean;
  meta?: boolean;
}

export interface ModifierChordBind {
  kind: 'modifiers';
  ctrl?: boolean;
  alt?: boolean;
  shift?: boolean;
  meta?: boolean;
}

export interface MouseBind {
  kind: 'mouse';
  /** MouseEvent.button: 1 middle, 2 right, 3 back (Mouse 4), 4 forward (Mouse 5), or 0 with a modifier */
  button: number;
  mod?: boolean;
  ctrl?: boolean;
  alt?: boolean;
  shift?: boolean;
  meta?: boolean;
}

export type PointerOrKeyBind = KeyBind | ModifierChordBind | MouseBind;
export type GamepadButtonIndex = number;

export interface ActionBinding {
  primary: PointerOrKeyBind | null;
  secondary?: PointerOrKeyBind | null;
  gamepad: GamepadButtonIndex | null;
}

export type KeybindMap = Record<BindActionId, ActionBinding>;

export interface BindActionMeta {
  id: BindActionId;
  category: BindCategory;
  /** Allows holding a secondary/alt slot (e.g. Space and Enter for Primary) */
  hasSecondary?: boolean;
  /** Default bindings */
  defaults: ActionBinding;
}

export const KEYBIND_ACTIONS: readonly BindActionMeta[] = [
  {
    id: 'primary',
    category: 'match',
    hasSecondary: true,
    defaults: {
      primary: { kind: 'key', code: 'Space', key: ' ' },
      secondary: { kind: 'key', code: 'Enter', key: 'Enter' },
      gamepad: 0, // A
    },
  },
  {
    id: 'secondary1',
    category: 'match',
    defaults: {
      primary: { kind: 'key', code: 'Enter', key: 'Enter', alt: true },
      gamepad: 2, // X
    },
  },
  {
    id: 'cancel',
    category: 'match',
    defaults: {
      primary: { kind: 'key', code: 'Escape', key: 'Escape' },
      gamepad: 1, // B
    },
  },
  {
    id: 'undo',
    category: 'match',
    defaults: {
      primary: { kind: 'key', code: 'KeyZ', key: 'z', mod: true },
      gamepad: null,
    },
  },
  {
    id: 'passTurn',
    category: 'match',
    defaults: {
      primary: { kind: 'key', code: 'Enter', key: 'Enter', shift: true },
      gamepad: 3, // Y
    },
  },
  {
    id: 'fullControl',
    category: 'match',
    defaults: {
      primary: { kind: 'modifiers', ctrl: true, shift: true },
      gamepad: null,
    },
  },
  {
    id: 'inspect',
    category: 'match',
    hasSecondary: true,
    defaults: {
      primary: { kind: 'mouse', button: 2 },
      secondary: null,
      gamepad: 7, // RT
    },
  },
  {
    id: 'passEndTurn',
    category: 'passAhead',
    defaults: { primary: { kind: 'key', code: 'F4', key: 'F4' }, gamepad: null },
  },
  {
    id: 'passNextTurn',
    category: 'passAhead',
    defaults: { primary: { kind: 'key', code: 'F5', key: 'F5' }, gamepad: null },
  },
  {
    id: 'passMyTurn',
    category: 'passAhead',
    defaults: { primary: { kind: 'key', code: 'F9', key: 'F9' }, gamepad: null },
  },
  {
    id: 'resolveStack',
    category: 'passAhead',
    defaults: { primary: { kind: 'key', code: 'F10', key: 'F10' }, gamepad: null },
  },
  {
    id: 'cancelSkip',
    category: 'passAhead',
    defaults: { primary: { kind: 'key', code: 'F3', key: 'F3' }, gamepad: null },
  },
  {
    id: 'mute',
    category: 'view',
    defaults: { primary: { kind: 'key', code: 'KeyM', key: 'm' }, gamepad: null },
  },
  {
    id: 'zoomIn',
    category: 'view',
    defaults: { primary: { kind: 'key', code: 'Equal', key: '=', mod: true }, gamepad: null },
  },
  {
    id: 'zoomOut',
    category: 'view',
    defaults: { primary: { kind: 'key', code: 'Minus', key: '-', mod: true }, gamepad: null },
  },
  {
    id: 'zoomReset',
    category: 'view',
    defaults: { primary: { kind: 'key', code: 'Digit0', key: '0', mod: true }, gamepad: null },
  },
  {
    id: 'openSettings',
    category: 'view',
    defaults: { primary: null, gamepad: 9 }, // Start
  },
  {
    id: 'navUp',
    category: 'navigation',
    defaults: { primary: { kind: 'key', code: 'ArrowUp', key: 'ArrowUp' }, gamepad: 12 },
  },
  {
    id: 'navDown',
    category: 'navigation',
    defaults: { primary: { kind: 'key', code: 'ArrowDown', key: 'ArrowDown' }, gamepad: 13 },
  },
  {
    id: 'navLeft',
    category: 'navigation',
    defaults: { primary: { kind: 'key', code: 'ArrowLeft', key: 'ArrowLeft' }, gamepad: 14 },
  },
  {
    id: 'navRight',
    category: 'navigation',
    defaults: { primary: { kind: 'key', code: 'ArrowRight', key: 'ArrowRight' }, gamepad: 15 },
  },
  {
    id: 'navPrev',
    category: 'navigation',
    defaults: { primary: { kind: 'key', code: 'Tab', key: 'Tab', shift: true }, gamepad: 4 }, // LB
  },
  {
    id: 'navNext',
    category: 'navigation',
    defaults: { primary: { kind: 'key', code: 'Tab', key: 'Tab' }, gamepad: 5 }, // RB
  },
];

export const ACTION_META: Readonly<Record<BindActionId, BindActionMeta>> = Object.fromEntries(
  KEYBIND_ACTIONS.map((meta) => [meta.id, meta]),
) as Record<BindActionId, BindActionMeta>;

export function defaultKeybinds(): KeybindMap {
  const map = {} as KeybindMap;
  for (const meta of KEYBIND_ACTIONS) {
    map[meta.id] = {
      primary: meta.defaults.primary ? { ...meta.defaults.primary } : null,
      ...(meta.hasSecondary ? { secondary: meta.defaults.secondary ? { ...meta.defaults.secondary } : null } : {}),
      gamepad: meta.defaults.gamepad,
    };
  }
  return map;
}

export const GAMEPAD_BUTTON_OPTIONS: readonly { index: GamepadButtonIndex; label: string }[] = [
  { index: 0, label: 'A' },
  { index: 1, label: 'B' },
  { index: 2, label: 'X' },
  { index: 3, label: 'Y' },
  { index: 4, label: 'LB' },
  { index: 5, label: 'RB' },
  { index: 6, label: 'LT' },
  { index: 7, label: 'RT' },
  { index: 8, label: 'Back' },
  { index: 9, label: 'Start' },
  { index: 10, label: 'L3' },
  { index: 11, label: 'R3' },
  { index: 12, label: 'D-Pad ↑' },
  { index: 13, label: 'D-Pad ↓' },
  { index: 14, label: 'D-Pad ←' },
  { index: 15, label: 'D-Pad →' },
];

export function formatGamepadButton(button: GamepadButtonIndex | null | undefined): string {
  if (button === null || button === undefined) return '';
  return GAMEPAD_BUTTON_OPTIONS.find((item) => item.index === button)?.label ?? `Button ${button}`;
}

const KEY_LABELS: Readonly<Record<string, string>> = {
  ' ': 'Space',
  Space: 'Space',
  Enter: 'Enter',
  Escape: 'Esc',
  Tab: 'Tab',
  Backspace: 'Backspace',
  Delete: 'Del',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
  Equal: '+',
  Minus: '-',
};

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

function keyLabel(bind: KeyBind): string {
  const code = str(bind.code);
  const key = str(bind.key);
  if (KEY_LABELS[code]) return KEY_LABELS[code];
  if (KEY_LABELS[key]) return KEY_LABELS[key];
  const letter = /^Key([A-Z])$/.exec(code);
  if (letter) return letter[1];
  const digit = /^Digit(\d)$/.exec(code);
  if (digit) return digit[1];
  return key.length === 1 ? key.toUpperCase() : key;
}

function mouseLabel(button: number): string {
  switch (button) {
    case 0:
      return 'Left Click';
    case 1:
      return 'Middle Click';
    case 2:
      return 'Right Click';
    case 3:
      return 'Mouse 4';
    case 4:
      return 'Mouse 5';
    default:
      return `Mouse ${button + 1}`;
  }
}

export function formatBind(bind: PointerOrKeyBind | null | undefined, isMac = false): string {
  if (!bind) return '';
  const parts: string[] = [];
  if (bind.kind === 'modifiers') {
    if (bind.ctrl) parts.push('Ctrl');
    if (bind.alt) parts.push(isMac ? '⌥' : 'Alt');
    if (bind.shift) parts.push('Shift');
    if (bind.meta) parts.push(isMac ? '⌘' : 'Win');
    return parts.join('+');
  }
  if (bind.mod) parts.push(isMac ? '⌘' : 'Ctrl');
  else {
    if (bind.ctrl) parts.push('Ctrl');
    if (bind.meta) parts.push(isMac ? '⌘' : 'Win');
  }
  if (bind.alt) parts.push(isMac ? '⌥' : 'Alt');
  if (bind.shift) parts.push('Shift');
  parts.push(bind.kind === 'mouse' ? mouseLabel(bind.button) : keyLabel(bind));
  return parts.join('+');
}

export function formatActionKeyboard(binding: ActionBinding, isMac = false): string {
  const list = [formatBind(binding.primary, isMac), formatBind(binding.secondary, isMac)].filter(Boolean);
  return list.join(' / ');
}

function modifiersMatch(
  bind: { mod?: boolean; ctrl?: boolean; alt?: boolean; shift?: boolean; meta?: boolean },
  event: Partial<Pick<KeyboardEvent | MouseEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>>,
): boolean {
  const ctrl = Boolean(event.ctrlKey);
  const meta = Boolean(event.metaKey);
  const alt = Boolean(event.altKey);
  const shift = Boolean(event.shiftKey);
  if (bind.mod) {
    if (!(ctrl || meta)) return false;
  } else {
    if (Boolean(bind.ctrl) !== ctrl) return false;
    if (Boolean(bind.meta) !== meta) return false;
  }
  if (Boolean(bind.alt) !== alt) return false;
  if (Boolean(bind.shift) !== shift) return false;
  return true;
}

export function matchesKeyBind(
  bind: PointerOrKeyBind | null | undefined,
  event: Pick<KeyboardEvent, 'code' | 'key' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): boolean {
  if (!bind || bind.kind !== 'key') return false;
  if (!modifiersMatch(bind, event)) return false;
  const eventCode = typeof event.code === 'string' ? event.code : '';
  const eventKey = typeof event.key === 'string' ? event.key : '';
  const bindCode = typeof bind.code === 'string' ? bind.code : '';
  const bindKey = typeof bind.key === 'string' ? bind.key : '';
  if (bindCode && eventCode) {
    if (eventCode === bindCode) return true;
    // Allow matching '=' / '+' or '-' / '_' regardless of Shift when using shifted punctuation keys, and Space/Enter
    if (bindCode === 'Space' && (eventKey === ' ' || eventCode === 'Space')) return true;
  }
  if (!bindKey || !eventKey) return false;
  if (bindKey === '+' && eventKey === '=') return true;
  if (bindKey === '=' && eventKey === '+') return true;
  return eventKey.toLowerCase() === bindKey.toLowerCase();
}

export function matchesMouseBind(
  bind: PointerOrKeyBind | null | undefined,
  event: Pick<MouseEvent, 'button' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): boolean {
  if (!bind || bind.kind !== 'mouse') return false;
  return event.button === bind.button && modifiersMatch(bind, event);
}

export function matchesActionKey(
  binds: KeybindMap,
  actionId: BindActionId,
  event: Pick<KeyboardEvent, 'code' | 'key' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): boolean {
  const entry = binds[actionId];
  return matchesKeyBind(entry.primary, event) || matchesKeyBind(entry.secondary, event);
}

export function matchesActionMouse(
  binds: KeybindMap,
  actionId: BindActionId,
  event: Pick<MouseEvent, 'button' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): boolean {
  const entry = binds[actionId];
  return matchesMouseBind(entry.primary, event) || matchesMouseBind(entry.secondary, event);
}

export function isSameBind(a: PointerOrKeyBind | null | undefined, b: PointerOrKeyBind | null | undefined): boolean {
  if (!a || !b) return a === b;
  if (a.kind !== b.kind) return false;
  if (a.kind === 'modifiers' && b.kind === 'modifiers') {
    return Boolean(a.ctrl) === Boolean(b.ctrl)
      && Boolean(a.alt) === Boolean(b.alt)
      && Boolean(a.shift) === Boolean(b.shift)
      && Boolean(a.meta) === Boolean(b.meta);
  }
  if (a.kind === 'mouse' && b.kind === 'mouse') {
    return a.button === b.button
      && Boolean(a.mod) === Boolean(b.mod)
      && Boolean(a.ctrl) === Boolean(b.ctrl)
      && Boolean(a.alt) === Boolean(b.alt)
      && Boolean(a.shift) === Boolean(b.shift)
      && Boolean(a.meta) === Boolean(b.meta);
  }
  if (a.kind === 'key' && b.kind === 'key') {
    const aKey = typeof a.key === 'string' ? a.key.toLowerCase() : '';
    const bKey = typeof b.key === 'string' ? b.key.toLowerCase() : '';
    const codeMatch = a.code && b.code ? a.code === b.code : Boolean(aKey) && aKey === bKey;
    return codeMatch
      && Boolean(a.mod) === Boolean(b.mod)
      && Boolean(a.ctrl) === Boolean(b.ctrl)
      && Boolean(a.alt) === Boolean(b.alt)
      && Boolean(a.shift) === Boolean(b.shift)
      && Boolean(a.meta) === Boolean(b.meta);
  }
  return false;
}

const MODIFIER_KEYS = new Set(['Control', 'Shift', 'Alt', 'Meta']);

/** Builds a ModifierChordBind when at least two modifier keys are held together (e.g. Ctrl+Shift). */
export function modifierChordFromEvent(
  event: Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): ModifierChordBind | null {
  const count = Number(event.ctrlKey) + Number(event.altKey) + Number(event.shiftKey) + Number(event.metaKey);
  if (count < 2) return null;
  return {
    kind: 'modifiers',
    ...(event.ctrlKey ? { ctrl: true } : {}),
    ...(event.altKey ? { alt: true } : {}),
    ...(event.shiftKey ? { shift: true } : {}),
    ...(event.metaKey ? { meta: true } : {}),
  };
}

/** Builds a KeyBind from a KeyboardEvent, returning null for lone modifier keys. */
export function bindFromKeyboardEvent(
  event: Pick<KeyboardEvent, 'code' | 'key' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): KeyBind | null {
  if (typeof event.key !== 'string' || !event.key || MODIFIER_KEYS.has(event.key)) return null;
  const mod = event.ctrlKey || event.metaKey ? true : undefined;
  return {
    kind: 'key',
    code: event.code || event.key,
    key: event.key,
    ...(mod ? { mod } : {}),
    ...(event.altKey ? { alt: true } : {}),
    ...(event.shiftKey ? { shift: true } : {}),
  };
}

/** Builds a MouseBind from a MouseEvent; bare left-click is reserved for normal pointer interaction. */
export function bindFromMouseEvent(
  event: Pick<MouseEvent, 'button' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>,
): MouseBind | null {
  const hasModifier = event.ctrlKey || event.altKey || event.shiftKey || event.metaKey;
  if (event.button === 0 && !hasModifier) return null;
  if (event.button < 0 || event.button > 4) return null;
  const mod = event.ctrlKey || event.metaKey ? true : undefined;
  return {
    kind: 'mouse',
    button: event.button,
    ...(mod ? { mod } : {}),
    ...(event.altKey ? { alt: true } : {}),
    ...(event.shiftKey ? { shift: true } : {}),
  };
}

function cloneMap(binds: KeybindMap): KeybindMap {
  const next = {} as KeybindMap;
  for (const meta of KEYBIND_ACTIONS) {
    const entry = binds[meta.id];
    next[meta.id] = {
      primary: entry.primary ? { ...entry.primary } : null,
      ...(meta.hasSecondary ? { secondary: entry.secondary ? { ...entry.secondary } : null } : {}),
      gamepad: entry.gamepad,
    };
  }
  return next;
}

/** Updates a keyboard/mouse slot on `actionId`, clearing any duplicate on another action. */
export function assignPointerOrKeyBind(
  binds: KeybindMap,
  actionId: BindActionId,
  slot: 'primary' | 'secondary',
  value: PointerOrKeyBind | null,
): { next: KeybindMap; displaced: BindActionId | null } {
  const next = cloneMap(binds);
  let displaced: BindActionId | null = null;
  if (value) {
    for (const meta of KEYBIND_ACTIONS) {
      const entry = next[meta.id];
      if (isSameBind(entry.primary, value) && !(meta.id === actionId && slot === 'primary')) {
        entry.primary = null;
        if (meta.id !== actionId) displaced = meta.id;
      }
      if (meta.hasSecondary && isSameBind(entry.secondary, value) && !(meta.id === actionId && slot === 'secondary')) {
        entry.secondary = null;
        if (meta.id !== actionId) displaced = meta.id;
      }
    }
  }
  if (slot === 'secondary' && ACTION_META[actionId].hasSecondary) {
    next[actionId].secondary = value;
  } else {
    next[actionId].primary = value;
  }
  return { next, displaced };
}

/** Updates a gamepad button on `actionId`, clearing any duplicate on another action. */
export function assignGamepadBind(
  binds: KeybindMap,
  actionId: BindActionId,
  button: GamepadButtonIndex | null,
): { next: KeybindMap; displaced: BindActionId | null } {
  const next = cloneMap(binds);
  let displaced: BindActionId | null = null;
  if (button !== null) {
    for (const meta of KEYBIND_ACTIONS) {
      if (meta.id !== actionId && next[meta.id].gamepad === button) {
        next[meta.id].gamepad = null;
        displaced = meta.id;
      }
    }
  }
  next[actionId].gamepad = button;
  return { next, displaced };
}

/** Merges persisted user overrides onto defaults so new actions always receive defaults. */
export function normalizeKeybinds(stored: Partial<Record<BindActionId, Partial<ActionBinding>>> | null | undefined): KeybindMap {
  const base = defaultKeybinds();
  if (!stored || typeof stored !== 'object') return base;
  for (const meta of KEYBIND_ACTIONS) {
    const raw = stored[meta.id];
    if (!raw || typeof raw !== 'object') continue;
    if ('primary' in raw) base[meta.id].primary = raw.primary ?? null;
    if (meta.hasSecondary && 'secondary' in raw) base[meta.id].secondary = raw.secondary ?? null;
    if ('gamepad' in raw) base[meta.id].gamepad = typeof raw.gamepad === 'number' ? raw.gamepad : null;
  }
  return base;
}

/** Formats an `aria-keyshortcuts` string for a keyboard binding. */
export function ariaKeyShortcuts(binding: ActionBinding): string | undefined {
  const parts: string[] = [];
  for (const item of [binding.primary, binding.secondary]) {
    if (!item || item.kind !== 'key') continue;
    const mods: string[] = [];
    if (item.mod || item.ctrl) mods.push('Control');
    if (item.meta) mods.push('Meta');
    if (item.alt) mods.push('Alt');
    if (item.shift) mods.push('Shift');
    const keyRaw = typeof item.key === 'string' ? item.key : '';
    if (!keyRaw) continue;
    const key = keyRaw === ' ' ? 'Space' : keyRaw.length === 1 ? keyRaw.toUpperCase() : keyRaw;
    parts.push([...mods, key].join('+'));
  }
  return parts.length > 0 ? parts.join(' ') : undefined;
}
