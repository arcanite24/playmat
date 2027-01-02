// @vitest-environment happy-dom
import { beforeEach, expect, test, vi } from 'vitest';
import { createFakeConnection } from '../../test/fakeConnection';

beforeEach(() => {
  vi.resetModules();
  vi.doMock('../connection', () => createFakeConnection());
  localStorage.clear();
});

test.each([true, false])('floating mana can pay independently of automatic land tapping (%s)', async (tapLands) => {
  const { DEFAULT_SETTINGS, toUserData } = await import('./settings');
  expect(toUserData({ ...DEFAULT_SETTINGS, autoPayMana: tapLands, autoPayRestricted: false })).toMatchObject({
    manaPoolAutomatic: true, manaPoolAutomaticRestricted: false,
  });
  expect(toUserData({ ...DEFAULT_SETTINGS, autoPayMana: tapLands, autoPayRestricted: true })).toMatchObject({
    manaPoolAutomatic: tapLands, manaPoolAutomaticRestricted: true,
  });
});

test('preserves defaults and saved floating mana preferences without migration', async () => {
  localStorage.setItem('playmat.settings', JSON.stringify({ autoPayMana: false, autoPayRestricted: false }));
  const { DEFAULT_SETTINGS, useSettings, toUserData } = await import('./settings');
  expect(toUserData(DEFAULT_SETTINGS)).toMatchObject({ manaPoolAutomatic: true, manaPoolAutomaticRestricted: true });
  expect(toUserData(useSettings.getState().settings)).toMatchObject({ manaPoolAutomatic: true, manaPoolAutomaticRestricted: false });
  useSettings.getState().update({ autoPayRestricted: true });
  expect(JSON.parse(localStorage.getItem('playmat.settings')!)).toMatchObject({ autoPayRestricted: true });
});

test('full control pauses floating mana payments and the preset disables them', async () => {
  const { DEFAULT_SETTINGS, FULL_CONTROL, toUserData } = await import('./settings');
  const settings = { ...DEFAULT_SETTINGS, autoPayRestricted: false };
  expect(toUserData(settings, true).manaPoolAutomatic).toBe(false);
  expect(toUserData(settings).manaPoolAutomatic).toBe(true);
  expect(toUserData({ ...settings, ...FULL_CONTROL })).toMatchObject({ manaPoolAutomatic: false, manaPoolAutomaticRestricted: true });
});

test.each([true, false])('targets are confirmed by default where the main pointer is a finger (%s)', async (touch) => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: touch && query === '(pointer: coarse)', addEventListener: vi.fn(), removeEventListener: vi.fn() }));
  try {
    const { useSettings } = await import('./settings');
    expect(useSettings.getState().settings.confirmTargets).toBe(touch);
    // the player's own choice stays
    localStorage.setItem('playmat.settings', JSON.stringify({ confirmTargets: !touch }));
    vi.resetModules();
    expect((await import('./settings')).useSettings.getState().settings.confirmTargets).toBe(!touch);
  } finally {
    vi.unstubAllGlobals();
  }
});

test('fastResolveStack defaults to on and full control disables it', async () => {
  const { DEFAULT_SETTINGS, FULL_CONTROL, STREAMLINED, toUserData } = await import('./settings');
  expect(DEFAULT_SETTINGS.fastResolveStack).toBe(true);
  expect(STREAMLINED.fastResolveStack).toBe(true);
  expect(FULL_CONTROL.fastResolveStack).toBe(false);
  expect(toUserData(DEFAULT_SETTINGS).fastResolveStack).toBe(true);
  expect(toUserData(DEFAULT_SETTINGS, true).fastResolveStack).toBe(false);
  expect(toUserData({ ...DEFAULT_SETTINGS, fastResolveStack: false }).fastResolveStack).toBe(false);
});

test('holdUnreactableStack defaults to on and stackScale clamps to 0.8..1.6 in 0.1 steps', async () => {
  const { clampStackScale, DEFAULT_SETTINGS, useSettings } = await import('./settings');
  expect(DEFAULT_SETTINGS.holdUnreactableStack).toBe(true);
  expect(DEFAULT_SETTINGS.stackScale).toBe(1);
  expect(clampStackScale(0.2)).toBe(0.8);
  expect(clampStackScale(2.5)).toBe(1.6);
  expect(clampStackScale(1.24)).toBe(1.2);
  expect(clampStackScale(Number.NaN)).toBe(1);

  useSettings.getState().update({ stackScale: 1.9, holdUnreactableStack: false });
  expect(useSettings.getState().settings.stackScale).toBe(1.6);
  expect(useSettings.getState().settings.holdUnreactableStack).toBe(false);
});
