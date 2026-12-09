import type { ReactNode } from 'react';

interface CardProps {
  children: ReactNode;
  header?: ReactNode;
  className?: string;
  style?: React.CSSProperties;
}

/* ── 新设计：卡片白底 + 1px 浅边框，克制圆角 ── */
const s = {
  card: {
    background: 'var(--card)',
    border: '1px solid var(--border)',
    borderRadius: 'var(--radius-lg)',
    boxShadow: 'none',
    overflow: 'hidden' as const,
  },
  header: {
    display: 'flex',
    alignItems: 'center',
    justifyContent: 'space-between',
    padding: '16px 20px',
    borderBottom: '1px solid var(--border)',
  },
  body: {},
};

export function Card({ children, header, className, style }: CardProps) {
  return (
    <div style={{ ...s.card, ...style }} className={className}>
      {header && <div style={s.header}>{header}</div>}
      <div>{children}</div>
    </div>
  );
}
