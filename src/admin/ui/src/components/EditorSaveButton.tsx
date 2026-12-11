import { useState } from 'react';
import { Button } from './Button';
import { ConfirmDialog } from './ConfirmDialog';
import { useI18n } from '../i18n';
import type { usePostEditor } from '../hooks/usePostEditor';

export function EditorSaveButton({ editor }: { editor: ReturnType<typeof usePostEditor> }) {
  const { t, lang } = useI18n();
  const [confirm, setConfirm] = useState(false);
  const { status, post, saving, handleSave, renderModeChoice } = editor;
  const zh = lang === 'zh';
  const published = post?.status === 'published';
  const withdrawing = published && status === 'draft';
  const withdrawLabel = zh ? '撤回发布' : 'Unpublish';
  const label = withdrawing ? withdrawLabel : published ? (zh ? '更新' : 'Update')
    : status === 'published' ? (zh ? '发布' : 'Publish') : t('save');

  return (
    <>
      <Button disabled={saving || !!renderModeChoice} loading={saving}
        onClick={() => { if (withdrawing) setConfirm(true); else void handleSave(); }}>
        {label}
      </Button>
      <ConfirmDialog open={confirm} onClose={() => setConfirm(false)} onConfirm={() => void handleSave()}
        title={withdrawLabel} confirmText={withdrawLabel}
        message={zh ? '内容将转为草稿，访客将无法通过原来的链接阅读。' : 'This content will become a draft and its public URL will no longer be available.'} />
    </>
  );
}
