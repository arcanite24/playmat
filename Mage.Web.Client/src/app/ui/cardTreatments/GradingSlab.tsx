import { type ReactNode } from 'react';
import styles from './GradingSlab.module.css';

export interface GradingSlabProps {
  /** Whether the display case is snapped around the card. */
  active?: boolean;
  /** Optional header kicker (default "PLAYMAT ATELIER"). */
  authority?: string;
  /** Card title printed in the recessed label plate. */
  cardName: string;
  /** Treatment + finish subtitle (e.g. "BORDERLESS · RADIAL PRISM"). */
  subtitle?: string;
  /** Optional collector tag shown on the right. */
  serial?: string;
  children: ReactNode;
}

/**
 * Playmat beveled acrylic collector display case with brushed header bar and independent front glass specular sweep.
 * Inherits --px, --py, --fx, --fy, --mx, --my from its parent 3D tilt container.
 */
export function GradingSlab({
  active = true,
  authority = 'PLAYMAT ATELIER',
  cardName,
  subtitle,
  serial,
  children,
}: GradingSlabProps) {
  if (!active) return <>{children}</>;

  return (
    <div className={styles.slab} data-slab="active">
      <div className={styles.shell}>
        <header className={styles.labelPlate}>
          <div className={styles.labelLeft}>
            <span className={styles.authority}>{authority}</span>
            <span className={styles.cardLine}>{cardName}</span>
            {subtitle && <span className={styles.subLine}>{subtitle}</span>}
          </div>
          {serial && (
            <div className={styles.labelRight}>
              <span className={styles.serial}>{serial}</span>
            </div>
          )}
        </header>

        <div className={styles.cardWell}>
          {children}
        </div>

        <span className={styles.bevelInner} aria-hidden="true" />
        <span className={styles.glassSweep} aria-hidden="true" />
        <span className={styles.edgeFlash} aria-hidden="true" />
      </div>
    </div>
  );
}
