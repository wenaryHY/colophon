import { useId, type ReactNode } from 'react';
import { IconX } from './Icons';
import { DialogSurface } from './DialogSurface';
import { useI18n } from '../i18n';

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  children: ReactNode;
  actions?: ReactNode;
  width?: string;
}

export function Modal({ open, onClose, title, children, actions, width = '560px' }: ModalProps) {
  const titleId = useId();
  const { t } = useI18n();
  if (!open) return null;
  return (
    <DialogSurface className="studio-modal" labelledBy={titleId} style={{ width }}
      onClose={onClose}>
      <div className="studio-modal-panel">
        <div className="studio-modal-header">
          <h2 id={titleId}>{title}</h2>
          <button type="button" className="studio-icon" onClick={onClose} aria-label={t('close')}>
            <IconX size={18} />
          </button>
        </div>
        <div className="studio-modal-body">{children}</div>
        {actions && <div className="studio-modal-actions">{actions}</div>}
      </div>
    </DialogSurface>
  );
}
