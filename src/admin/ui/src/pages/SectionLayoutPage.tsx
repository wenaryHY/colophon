import './themes.css';
import { useEffect, useRef, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { apiClient } from '../lib/api';
import { unwrapApiData } from '../api/client';
import type { components } from '../api/schema';
import { Link, useParams } from 'react-router-dom';
import { Button } from '../components/Button';
import { PageHeader } from '../components/PageHeader';
import { useToast } from '../contexts/ToastContext';
import { useI18n } from '../i18n';

type LayoutData = components['schemas']['LayoutEditorData'];
type Section = components['schemas']['SectionBlock'];
type EditableSection = Section & { editorId: number };

function LayoutForm({ layout, schema, pageId }: LayoutData & { pageId?: string }) {
  const { lang, t } = useI18n();
  const toast = useToast();
  const queryClient = useQueryClient();
  const zh = lang === 'zh';
  const queryKey = ['section-layout', pageId ?? 'home'];
  const [enabled, setEnabled] = useState(layout.enabled);
  const [blocks, setBlocks] = useState<EditableSection[]>(() =>
    layout.blocks.map((block, editorId) => ({ ...block, editorId }))
  );
  const nextId = useRef(layout.blocks.length);
  const dragId = useRef<number | null>(null);
  const [preview, setPreview] = useState('');
  const [previewError, setPreviewError] = useState('');

  const save = useMutation({
    mutationFn: async () => {
      const body = { enabled, blocks: blocks.map(({ type, props }) => ({ type, props })) };
      return pageId
        ? unwrapApiData(await apiClient.PUT('/api/v1/admin/layouts/pages/{id}', { params: { path: { id: pageId } }, body }))
        : unwrapApiData(await apiClient.PUT('/api/v1/admin/layouts/home', { body }));
    },
    onSuccess: (updated) => {
      queryClient.setQueryData<LayoutData>(queryKey, { layout: updated, schema });
      if (pageId) queryClient.removeQueries({ queryKey: ['post', pageId], exact: true });
      toast(t('saveSuccess'), 'success');
    },
    onError: (error) => toast(error.message, 'error'),
  });

  useEffect(() => {
    const controller = new AbortController();
    const timer = setTimeout(async () => {
      try {
        const result = await unwrapApiData(await apiClient.POST('/api/v1/admin/layouts/preview', {
          body: { enabled, blocks: blocks.map(({ type, props }) => ({ type, props })) },
          signal: controller.signal,
        }));
        if (!controller.signal.aborted) {
          setPreview(result.html);
          setPreviewError('');
        }
      } catch (error) {
        if (!controller.signal.aborted) {
          setPreviewError(error instanceof Error ? error.message : 'Preview failed');
        }
      }
    }, 300);
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [blocks, enabled]);

  function addBlock(type: string) {
    const definition = schema[type];
    if (!definition) return;
    const props = Object.fromEntries(Object.entries(definition.fields).map(([name, field]) => [
      name,
      field.type === 'post_limit' ? 6 : field.type === 'text_list' ? [] : field.type === 'url' ? '/' : '',
    ]));
    const editorId = nextId.current++;
    setBlocks(current => [...current, { type, props, editorId }]);
  }

  function moveBlock(editorId: number, position: number) {
    setBlocks(current => {
      const source = current.findIndex(item => item.editorId === editorId);
      if (source < 0 || source === position || position < 0 || position >= current.length) return current;
      const reordered = current.slice();
      const [block] = reordered.splice(source, 1);
      reordered.splice(position, 0, block);
      return reordered;
    });
  }

  function changeField(editorId: number, property: string, value: unknown) {
    setBlocks(current => current.map(block => block.editorId === editorId
      ? { ...block, props: { ...block.props, [property]: value } }
      : block));
  }

  return (
    <>
      <PageHeader
        title={pageId ? t('pageLayout') : t('homeLayout')}
        actions={<><Link className="collection-quiet" to={pageId ? '/posts/' + pageId + '/edit' : '/themes'}>{zh ? '返回' : 'Back'}</Link><Button onClick={() => save.mutate()} loading={save.isPending}>{t('save')}</Button></>}
      />
      <label className="collection-check">
        <input type="checkbox" checked={enabled} onChange={event => setEnabled(event.target.checked)} />
        {pageId ? t('usePageLayout') : zh ? '启用首页区块布局' : 'Use sections on the homepage'}
      </label>
      <div className="theme-workspace">
        <div className="section-edit">
          {Object.keys(schema).length === 0 && <p>{zh ? '当前主题没有可用区块。' : 'The active theme provides no sections.'}</p>}
          <label>
            {zh ? '添加区块' : 'Add section'}
            <select
              value=""
              disabled={blocks.length >= 24 || !Object.keys(schema).length}
              onChange={event => addBlock(event.target.value)}
            >
              <option value="" disabled>{zh ? '选择一种区块' : 'Choose a section'}</option>
              {Object.entries(schema).map(([type, item]) => <option value={type} key={type}>{item.label}</option>)}
            </select>
          </label>
          {blocks.map((block, position) => {
            const definition = schema[block.type];
            return (
              <fieldset
                key={block.editorId}
                onDragOver={event => event.preventDefault()}
                onDrop={event => {
                  event.preventDefault();
                  if (dragId.current !== null) moveBlock(dragId.current, position);
                  dragId.current = null;
                }}
              >
                <legend>{definition?.label ?? block.type}</legend>
                <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                  <span
                    draggable
                    onDragStart={event => {
                      dragId.current = block.editorId;
                      event.dataTransfer.setData('text/plain', String(block.editorId));
                    }}
                    onDragEnd={() => { dragId.current = null; }}
                    style={{ cursor: 'grab', alignSelf: 'center' }}
                  >{zh ? '拖动排序' : 'Drag to reorder'}</span>
                  <Button size="sm" variant="ghost" disabled={position === 0} onClick={() => moveBlock(block.editorId, position - 1)}>
                    {zh ? '上移' : 'Move up'}
                  </Button>
                  <Button size="sm" variant="ghost" disabled={position === blocks.length - 1} onClick={() => moveBlock(block.editorId, position + 1)}>
                    {zh ? '下移' : 'Move down'}
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setBlocks(current => current.filter(item => item.editorId !== block.editorId))}>
                    {zh ? '移除' : 'Remove'}
                  </Button>
                </div>
                {!definition && <p>{zh ? '当前主题不支持此区块。' : 'This section is unavailable in the active theme.'}</p>}
                {Object.entries(definition?.fields ?? {}).map(([name, field]) => {
                  const value = block.props?.[name];
                  return (
                    <label key={name} style={{ display: 'grid', gap: 4, marginTop: 10 }}>
                      {field.label}
                      {field.type === 'text_list' ? (
                        <textarea
                          rows={3}
                          value={Array.isArray(value) ? value.join('\n') : ''}
                          onChange={event => changeField(block.editorId, name, event.target.value.split('\n'))}
                        />
                      ) : field.type === 'post_limit' ? (
                        <input
                          type="number" min={1} max={20}
                          value={typeof value === 'number' ? value : ''}
                          onChange={event => changeField(block.editorId, name, event.target.valueAsNumber || null)}
                        />
                      ) : (
                        <input
                          value={typeof value === 'string' ? value : ''}
                          onChange={event => changeField(block.editorId, name, event.target.value)}
                        />
                      )}
                    </label>
                  );
                })}
              </fieldset>
            );
          })}
        </div>
        <div className="section-preview">
          <h2>{zh ? '实时预览' : 'Live preview'}</h2>
          {previewError && <p role="alert">{previewError}</p>}
          <iframe
            sandbox=""
            title={pageId ? t('pageLayoutPreview') : zh ? '首页区块实时预览' : 'Live homepage section preview'}
            srcDoc={`<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data: https:; style-src 'unsafe-inline'"><style>body{font:16px/1.7 system-ui;color:#202124;margin:0}section{padding:24px;border-bottom:1px solid #eee}a{color:#1967d2}img{max-width:100%}</style><body>${preview}</body>`}
          />
        </div>
      </div>
    </>
  );
}

export default function SectionLayoutPage() {
  const { id } = useParams<{ id: string }>();
  const { t } = useI18n();
  const { data, isPending, isError } = useQuery({
    queryKey: ['section-layout', id ?? 'home'],
    queryFn: async () => id
      ? unwrapApiData(await apiClient.GET('/api/v1/admin/layouts/pages/{id}', { params: { path: { id } } }))
      : unwrapApiData(await apiClient.GET('/api/v1/admin/layouts/home')),
  });
  if (isPending) return <p>{t('loading')}</p>;
  if (isError) return <p role="alert">{t('loadFailed')}</p>;
  return <LayoutForm key={id ?? 'home'} pageId={id} {...data} />;
}
