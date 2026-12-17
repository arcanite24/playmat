import { useRef, type ReactNode } from 'react';
import { TableLightContext, useCardStyleFxMode, useLivingTableLight } from './TableLightContext';

/**
 * Lightweight scope provider that gives any screen (MatchStage, Deck Builder, Career, Wardrobe,
 * Capsules, PackReveal, AppShell) demand-driven living overhead table light with zero per-frame
 * React re-renders and zero ancestor DOM style mutations.
 */
export function TableLightScope({
  children,
  className,
  trackWindow = true,
}: {
  children: ReactNode;
  className?: string;
  trackWindow?: boolean;
}) {
  const hostRef = useRef<HTMLDivElement>(null);
  const mode = useCardStyleFxMode();
  const light = useLivingTableLight(hostRef, mode, { trackWindow });

  if (trackWindow && !className) {
    return (
      <TableLightContext.Provider value={light}>
        {children}
      </TableLightContext.Provider>
    );
  }

  return (
    <TableLightContext.Provider value={light}>
      <div ref={hostRef} className={className}>
        {children}
      </div>
    </TableLightContext.Provider>
  );
}
