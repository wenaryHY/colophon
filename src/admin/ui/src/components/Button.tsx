import type { ReactNode, ButtonHTMLAttributes } from 'react';
import { Spinner } from './Icons';

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: 'primary' | 'danger' | 'success' | 'ghost' | 'warning';
  size?: 'sm' | 'md' | 'lg';
  children: ReactNode;
  loading?: boolean;
}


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


const SIZES = {
  sm: { height: '30px', padding: '0 12px', fontSize: '12px', radius: 'var(--radius-full)' },
  md: { height: '40px', padding: '0 16px', fontSize: '13px', radius: 'var(--radius-full)' },
  lg: { height: '44px', padding: '0 20px', fontSize: '14px', radius: 'var(--radius-full)' },
};

export function Button({
  variant = 'primary', size = 'md', loading = false,
  children, disabled, style,
  className,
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
    transition: 'background var(--transition-fast)',
    whiteSpace: 'nowrap' as const,
    fontFamily: 'inherit',
    letterSpacing: '0.01em',
    ...style,
  };

  return (
    <button
      className={['studio-button', className].filter(Boolean).join(' ')}
      aria-busy={loading || undefined}
      disabled={isDisabled}
      {...props}
      style={{ ...baseStyle, '--button-hover': v.hoverBg } as React.CSSProperties}
    >
      {loading && <Spinner size={size === 'sm' ? 14 : 16} />}
      {children}
    </button>
  );
}
