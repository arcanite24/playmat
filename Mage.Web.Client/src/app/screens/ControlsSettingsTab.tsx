import { useEffect, useRef, useState } from 'react';
import {
  ACTION_META,
  GAMEPAD_BUTTON_OPTIONS,
  KEYBIND_ACTIONS,
  bindFromKeyboardEvent,
  bindFromMouseEvent,
  formatBind,
  formatGamepadButton,
  isSameBind,
  modifierChordFromEvent,
  type BindActionId,
  type BindCategory,
  type ModifierChordBind,
} from '../../core/input/keybinds';
import { useT, type MessageKey } from '../i18n';
import { setKeybindCapturing, suppressMouseGesture, useKeybinds } from '../stores/keybinds';
import { Button } from '../ui/Button';
import { setGamepadCapture } from '../ui/gamepad';
import styles from './ControlsSettingsTab.module.css';

type CaptureTarget =
  | { kind: 'pointerOrKey'; actionId: BindActionId; slot: 'primary' | 'secondary' }
  | { kind: 'gamepad'; actionId: BindActionId };

const CATEGORY_ORDER: readonly BindCategory[] = ['match', 'passAhead', 'view', 'navigation'];

const CATEGORY_LABELS: Record<BindCategory, MessageKey> = {
  match: 'settings.controls.cat.match',
  passAhead: 'settings.controls.cat.passAhead',
  view: 'settings.controls.cat.view',
  navigation: 'settings.controls.cat.navigation',
};

const ACTION_DETAILS: Partial<Record<BindActionId, MessageKey>> = {
  primary: 'settings.controls.action.primary.detail',
  secondary1: 'settings.controls.action.secondary1.detail',
  cancel: 'settings.controls.action.cancel.detail',
  undo: 'settings.controls.action.undo.detail',
  passTurn: 'settings.controls.action.passTurn.detail',
  fullControl: 'settings.controls.action.fullControl.detail',
  inspect: 'settings.controls.action.inspect.detail',
};

function actionLabelKey(actionId: BindActionId): MessageKey {
  return `settings.controls.action.${actionId}` as MessageKey;
}

const MODIFIER_KEY_NAMES = new Set(['Control', 'Shift', 'Alt', 'Meta']);

export function ControlsSettingsTab() {
  const t = useT();
  const binds = useKeybinds((state) => state.binds);
  const setBinding = useKeybinds((state) => state.setBinding);
  const setGamepadBinding = useKeybinds((state) => state.setGamepadBinding);
  const resetAction = useKeybinds((state) => state.resetAction);
  const resetAll = useKeybinds((state) => state.resetAll);

  const [capture, setCapture] = useState<CaptureTarget | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const activeCaptureRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    setKeybindCapturing(capture !== null);
    return () => setKeybindCapturing(false);
  }, [capture]);

  useEffect(() => {
    if (!capture || capture.kind !== 'pointerOrKey') return;
    const { actionId, slot } = capture;
    let armedChord: ModifierChordBind | null = null;

    const finish = (displaced: BindActionId | null) => {
      setNotice(displaced ? t('settings.controls.displaced', { action: t(actionLabelKey(displaced)) }) : null);
      setCapture(null);
    };

    const onKeyDown = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === 'Escape' && !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey) {
        armedChord = null;
        setCapture(null);
        return;
      }
      const next = bindFromKeyboardEvent(event);
      if (next) {
        armedChord = null;
        finish(setBinding(actionId, slot, next));
        return;
      }
      const chord = modifierChordFromEvent(event);
      if (chord) armedChord = chord;
    };

    const onKeyUp = (event: KeyboardEvent) => {
      if (!armedChord || !MODIFIER_KEY_NAMES.has(event.key)) return;
      const chord = armedChord;
      armedChord = null;
      event.preventDefault();
      event.stopPropagation();
      finish(setBinding(actionId, slot, chord));
    };

    const onMouseDown = (event: MouseEvent) => {
      const next = bindFromMouseEvent(event);
      if (!next) {
        if (event.button === 0) {
          if (activeCaptureRef.current?.contains(event.target as Node)) {
            event.preventDefault();
            event.stopPropagation();
            suppressMouseGesture(0);
          }
          setCapture(null);
        }
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      suppressMouseGesture(event.button);
      finish(setBinding(actionId, slot, next));
    };

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('mousedown', onMouseDown, true);
    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('mousedown', onMouseDown, true);
    };
  }, [capture, setBinding, t]);

  useEffect(() => {
    if (!capture || capture.kind !== 'gamepad') {
      setGamepadCapture(null);
      return;
    }
    const { actionId } = capture;
    setGamepadCapture((buttonIndex) => {
      const displaced = setGamepadBinding(actionId, buttonIndex);
      setNotice(displaced ? t('settings.controls.displaced', { action: t(actionLabelKey(displaced)) }) : null);
      setCapture(null);
    });
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      event.stopPropagation();
      setCapture(null);
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => {
      setGamepadCapture(null);
      window.removeEventListener('keydown', onKeyDown, true);
    };
  }, [capture, setGamepadBinding, t]);

  return (
    <div>
      <div className={styles.header}>
        <p className={styles.intro}>{t('settings.controls.intro')}</p>
        <Button
          variant="quiet"
          size="sm"
          onClick={() => {
            resetAll();
            setCapture(null);
            setNotice(null);
          }}
        >
          {t('settings.controls.resetAll')}
        </Button>
      </div>

      {notice && (
        <p className={styles.notice} role="status">
          {notice}
        </p>
      )}

      {CATEGORY_ORDER.map((category) => (
        <section key={category} className={styles.group} aria-labelledby={`controls-cat-${category}`}>
          <h3 id={`controls-cat-${category}`} className={styles.groupTitle}>
            {t(CATEGORY_LABELS[category])}
          </h3>
          {KEYBIND_ACTIONS.filter((meta) => meta.category === category).map((meta) => {
            const actionLabel = t(actionLabelKey(meta.id));
            const detailKey = ACTION_DETAILS[meta.id];
            const binding = binds[meta.id];
            const defaults = ACTION_META[meta.id].defaults;
            const isPrimaryCapturing = capture?.kind === 'pointerOrKey' && capture.actionId === meta.id && capture.slot === 'primary';
            const isSecondaryCapturing = capture?.kind === 'pointerOrKey' && capture.actionId === meta.id && capture.slot === 'secondary';
            const isPadCapturing = capture?.kind === 'gamepad' && capture.actionId === meta.id;
            const modified =
              !isSameBind(binding.primary, defaults.primary)
              || (meta.hasSecondary && !isSameBind(binding.secondary ?? null, defaults.secondary ?? null))
              || binding.gamepad !== defaults.gamepad;

            const primaryText = formatBind(binding.primary);
            const secondaryText = formatBind(binding.secondary);
            const padText = formatGamepadButton(binding.gamepad);

            return (
              <div key={meta.id} className={styles.row}>
                <div className={styles.meta}>
                  <div className={styles.label}>{actionLabel}</div>
                  {detailKey && <div className={styles.detail}>{t(detailKey)}</div>}
                </div>
                <div className={styles.slots}>
                  <div className={styles.slotGroup}>
                    <button
                      ref={isPrimaryCapturing ? activeCaptureRef : undefined}
                      type="button"
                      className={[
                        styles.bindButton,
                        !primaryText && !isPrimaryCapturing ? styles.bindButtonUnbound : '',
                        isPrimaryCapturing ? styles.capturing : '',
                      ].filter(Boolean).join(' ')}
                      aria-label={`${actionLabel}: ${t('settings.controls.primarySlot')} (${primaryText || t('settings.controls.unbound')})`}
                      onClick={() =>
                        setCapture(isPrimaryCapturing ? null : { kind: 'pointerOrKey', actionId: meta.id, slot: 'primary' })
                      }
                    >
                      {isPrimaryCapturing ? t('settings.controls.listeningKey') : primaryText || t('settings.controls.unbound')}
                    </button>
                    {binding.primary && (
                      <button
                        type="button"
                        className={styles.miniButton}
                        aria-label={`${t('settings.controls.clear')} ${actionLabel} (${t('settings.controls.primarySlot')})`}
                        onClick={() => {
                          setBinding(meta.id, 'primary', null);
                          setCapture(null);
                        }}
                      >
                        ×
                      </button>
                    )}
                  </div>

                  {meta.hasSecondary && (
                    <div className={styles.slotGroup}>
                      <button
                        ref={isSecondaryCapturing ? activeCaptureRef : undefined}
                        type="button"
                        className={[
                          styles.bindButton,
                          !secondaryText && !isSecondaryCapturing ? styles.bindButtonUnbound : '',
                          isSecondaryCapturing ? styles.capturing : '',
                        ].filter(Boolean).join(' ')}
                        aria-label={`${actionLabel}: ${t('settings.controls.secondarySlot')} (${secondaryText || t('settings.controls.unbound')})`}
                        onClick={() =>
                          setCapture(isSecondaryCapturing ? null : { kind: 'pointerOrKey', actionId: meta.id, slot: 'secondary' })
                        }
                      >
                        {isSecondaryCapturing ? t('settings.controls.listeningKey') : secondaryText || t('settings.controls.unbound')}
                      </button>
                      {binding.secondary && (
                        <button
                          type="button"
                          className={styles.miniButton}
                          aria-label={`${t('settings.controls.clear')} ${actionLabel} (${t('settings.controls.secondarySlot')})`}
                          onClick={() => {
                            setBinding(meta.id, 'secondary', null);
                            setCapture(null);
                          }}
                        >
                          ×
                        </button>
                      )}
                    </div>
                  )}

                  <div className={styles.slotGroup}>
                    <button
                      type="button"
                      className={[
                        styles.bindButton,
                        !padText && !isPadCapturing ? styles.bindButtonUnbound : '',
                        isPadCapturing ? styles.capturing : '',
                      ].filter(Boolean).join(' ')}
                      aria-label={`${actionLabel}: ${t('settings.controls.gamepadCapture')} (${padText || t('settings.controls.unbound')})`}
                      onClick={() => setCapture(isPadCapturing ? null : { kind: 'gamepad', actionId: meta.id })}
                    >
                      {isPadCapturing ? t('settings.controls.listeningPad') : padText || t('settings.controls.unbound')}
                    </button>
                    <select
                      className={styles.select}
                      aria-label={`${actionLabel}: ${t('settings.controls.gamepadSelect')}`}
                      value={binding.gamepad === null || binding.gamepad === undefined ? '' : String(binding.gamepad)}
                      onChange={(event) => {
                        const raw = event.target.value;
                        const displaced = setGamepadBinding(meta.id, raw === '' ? null : Number(raw));
                        setNotice(displaced ? t('settings.controls.displaced', { action: t(actionLabelKey(displaced)) }) : null);
                        setCapture(null);
                      }}
                    >
                      <option value="">{t('settings.controls.unbound')}</option>
                      {GAMEPAD_BUTTON_OPTIONS.map((opt) => (
                        <option key={opt.index} value={String(opt.index)}>
                          {opt.label}
                        </option>
                      ))}
                    </select>
                  </div>

                  <button
                    type="button"
                    className={styles.miniButton}
                    disabled={!modified}
                    aria-label={`${t('settings.controls.reset')} ${actionLabel}`}
                    onClick={() => {
                      resetAction(meta.id);
                      setCapture(null);
                      setNotice(null);
                    }}
                  >
                    {t('settings.controls.reset')}
                  </button>
                </div>
              </div>
            );
          })}
        </section>
      ))}
    </div>
  );
}
