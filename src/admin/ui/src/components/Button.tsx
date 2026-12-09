import type { ReactNode, ButtonHTMLAttributes } from 'react';
import { Spinner } from './Icons';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'danger' | 'success' | 'ghost' | 'warning';
  size?: 'sm' | 'md' | 'lg';
  children: ReactNode;
  loading?: boolean;
}

/* ── 语义色 + 克制圆角（新设计：扁平、4/6px 圆角，非 pill） ── */
const VARIANTS = {
  primary: {
    bg:       'var(--primary)',
    color:    'var(--primary-foreground)',
    hoverBg:  'var(--primary-dim)',
  },
  danger: {
    bg:       'var(--destructive)',
    color:    'var(--destructive-foreground)',
    hoverBg:  'var(--danger-600)',
  },
  success: {
    bg:       'var(--success)',
    color:    'var(--success-foreground)',
    hoverBg:  'var(--success-600)',
  },
  warning: {
    bg:       'var(--warning)',
    color:    'var(--warning-foreground)',
    hoverBg:  'var(--warning-600)',
  },
  /* Ghost → Tonal: 次级色调 */
  ghost: {
    bg:       'var(--secondary)',
    color:    'var(--secondary-foreground)',
    hoverBg:  'var(--md-surface-container-highest)',
  },
};

/* ── 新设计：克制圆角（sm 4px，md/lg 6px） ── */
const SIZES = {
  sm: { height: '30px', padding: '0 12px', fontSize: '12px', radius: 'var(--radius-sm)' },
  md: { height: '36px', padding: '0 16px', fontSize: '13px', radius: 'var(--radius-md)' },
  lg: { height: '42px', padding: '0 20px', fontSize: '14px', radius: 'var(--radius-md)' },
};

export function Button({
  variant = 'primary', size = 'md', loading = false,
  children, disabled, style,
  className,
  onMouseEnter, onMouseLeave,
  ...props
}: ButtonProps) {
  const v = VARIANTS[variant];
  const sz = SIZES[size];
  const isDisabled = disabled || loading;

  const baseStyle: React.CSSProperties = {
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    gap: '6px',
    height: sz.height,
    padding: sz.padding,
    border: 'none',
    borderRadius: sz.radius,
    fontSize: sz.fontSize,
    fontWeight: 600,
    color: v.color,
    background: v.bg,
    boxShadow: 'none',
    cursor: isDisabled ? 'not-allowed' : 'pointer',
    opacity: isDisabled ? 0.45 : 1,
    transition: 'all 0.2s cubic-bezier(0.4, 0, 0.2, 1)',
    whiteSpace: 'nowrap' as const,
    fontFamily: 'inherit',
    letterSpacing: '0.01em',
    ...style,
  };

  return (
    <button
      className={className}
      disabled={isDisabled}
      style={baseStyle}
      onMouseEnter={(e) => {
        if (!isDisabled) {
          e.currentTarget.style.background = v.hoverBg;
          e.currentTarget.style.transform = 'scale(0.97)';
        }
        onMouseEnter?.(e);
      }}
      onMouseLeave={(e) => {
        if (!isDisabled) {
          e.currentTarget.style.background = v.bg;
          e.currentTarget.style.transform = 'scale(1)';
        }
        onMouseLeave?.(e);
      }}
      onMouseDown={(e) => {
        if (!isDisabled) {
          e.currentTarget.style.transform = 'scale(0.95)';
        }
      }}
      onMouseUp={(e) => {
        if (!isDisabled) {
          e.currentTarget.style.transform = 'scale(0.97)';
        }
      }}
      {...props}
    >
      {loading && <Spinner size={size === 'sm' ? 14 : 16} />}
      {children}
    </button>
  );
}
