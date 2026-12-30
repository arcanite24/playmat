import { formatActionKeyboard, formatBind, formatGamepadButton } from '../../core/input/keybinds';
import { useT, type MessageKey } from '../i18n';
import { useKeybinds } from '../stores/keybinds';
import { useShellUi } from '../stores/shellUi';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import './matchMessages';
import styles from './KeyboardShortcuts.module.css';

function withPad(keys: string, pad: number | null | undefined, unbound: string): string {
  const padLabel = formatGamepadButton(pad);
  if (!keys && !padLabel) return unbound;
  if (!padLabel) return keys;
  if (!keys) return padLabel;
  return `${keys} · ${padLabel}`;
}

export function KeyboardShortcuts({ open, onOpenChange }: { open: boolean; onOpenChange(open: boolean): void }) {
  const t = useT();
  const binds = useKeybinds((state) => state.binds);
  const openSettingsTab = useShellUi((state) => state.openSettingsTab);
  const unbound = t('match.shortcuts.unbound');

  const primaryHold = binds.primary.primary?.kind === 'key' && binds.primary.primary.code !== 'Space'
    ? t('match.shortcuts.holdPrimary', { key: formatBind(binds.primary.primary) })
    : t('match.shortcuts.holdSpaceKeys');

  const rows: { keys: string; label: MessageKey }[] = [
    { keys: withPad(formatActionKeyboard(binds.primary), binds.primary.gamepad, unbound), label: 'match.shortcuts.primary' },
    { keys: primaryHold, label: 'match.shortcuts.holdSpace' },
    { keys: '1–9 / 0', label: 'match.shortcuts.hand' },
    { keys: withPad(formatActionKeyboard(binds.secondary1), binds.secondary1.gamepad, unbound), label: 'match.shortcuts.secondary' },
    { keys: 'Alt+1–9 / Alt+0', label: 'match.shortcuts.secondaryNumber' },
    { keys: 'Alt', label: 'match.shortcuts.hints' },
    {
      keys: [
        formatActionKeyboard(binds.navNext),
        formatActionKeyboard(binds.navPrev),
        formatGamepadButton(binds.navNext.gamepad),
        formatGamepadButton(binds.navPrev.gamepad),
      ].filter(Boolean).join(' / ') || unbound,
      label: 'match.shortcuts.focus',
    },
    { keys: '↑ ↓ ← → / 1–9 / 0', label: 'match.shortcuts.choices' },
    { keys: withPad(formatActionKeyboard(binds.cancel), binds.cancel.gamepad, unbound), label: 'match.shortcuts.cancel' },
    { keys: 'Esc', label: 'match.shortcuts.menu' },
    { keys: withPad(formatActionKeyboard(binds.undo), binds.undo.gamepad, unbound), label: 'match.shortcuts.undo' },
    { keys: withPad(formatActionKeyboard(binds.fullControl), binds.fullControl.gamepad, unbound), label: 'match.shortcuts.control' },
    { keys: withPad(formatActionKeyboard(binds.passTurn), binds.passTurn.gamepad, unbound), label: 'match.shortcuts.passTurn' },
    {
      keys: [binds.passEndTurn, binds.passNextTurn, binds.passMyTurn, binds.resolveStack, binds.cancelSkip]
        .map((b) => formatActionKeyboard(b))
        .filter(Boolean)
        .join(' / ') || unbound,
      label: 'match.shortcuts.ahead',
    },
    { keys: withPad(formatActionKeyboard(binds.inspect), binds.inspect.gamepad, unbound), label: 'match.shortcuts.inspect' },
    { keys: withPad(formatActionKeyboard(binds.mute), binds.mute.gamepad, unbound), label: 'match.shortcuts.mute' },
    {
      keys: [binds.zoomIn, binds.zoomOut, binds.zoomReset]
        .map((b) => formatActionKeyboard(b))
        .filter(Boolean)
        .join(' / ') || unbound,
      label: 'match.shortcuts.zoom',
    },
    { keys: 'Controller', label: 'match.shortcuts.controller' },
  ];

  return (
    <Dialog
      width="lg"
      open={open}
      onOpenChange={onOpenChange}
      title={t('match.shortcuts.title')}
      description={t('match.shortcuts.note')}
      footer={(
        <Button
          variant="print"
          onClick={() => {
            onOpenChange(false);
            openSettingsTab('controls');
          }}
        >
          {t('match.shortcuts.customize')}
        </Button>
      )}
    >
      <dl className={styles.shortcuts}>
        {rows.map(({ keys, label }) => (
          <div key={label}>
            <dt><kbd>{keys}</kbd></dt>
            <dd>{t(label)}</dd>
          </div>
        ))}
      </dl>
    </Dialog>
  );
}
