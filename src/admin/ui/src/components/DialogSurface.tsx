import { useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { DialogContainer } from './dialogContext';

export function DialogSurface({ labelledBy, className, style, children, onClose }: {
  labelledBy: string;
  className?: string;
  style?: CSSProperties;
  children: ReactNode;
  onClose: () => void;
}) {
  const [dialog, setDialog] = useState<HTMLDialogElement | null>(null);
  const startedOutside = useRef(false);

  useLayoutEffect(() => {
    if (!dialog) return;
    const trigger = document.activeElement;
    dialog.showModal();
    const initial = dialog.querySelector<HTMLElement>('[data-initial-focus]') ??
      [...dialog.querySelectorAll<HTMLElement>('input:not([type=hidden]):not([type=checkbox]):not([type=file]):enabled, textarea:enabled')]
        .find(field => field.getClientRects().length > 0);
    initial?.focus({ preventScroll: true });
    return () => {
      dialog.close();
      if (trigger instanceof HTMLElement && trigger.isConnected) {
        trigger.focus({ preventScroll: true });
      }
    };
  }, [dialog]);

  return (
    <dialog
      ref={setDialog}
      className={className}
      style={style}
      aria-modal="true"
      aria-labelledby={labelledBy}
      onCancel={(event) => { event.preventDefault(); onClose(); }}
      onPointerDown={(event) => { startedOutside.current = event.target === event.currentTarget; }}
      onClick={(event) => {
        if (startedOutside.current && event.target === event.currentTarget) onClose();
        startedOutside.current = false;
      }}
    >
      <DialogContainer.Provider value={dialog}>{children}</DialogContainer.Provider>
    </dialog>
  );
}
