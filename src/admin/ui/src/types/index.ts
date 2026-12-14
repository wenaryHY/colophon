import type { components } from '../api/schema';

type Schemas = components['schemas'];

export interface ApiResponse<T = unknown> {
  code: number;
  message: string;
  data: T | null;
  request_id: string;
}

export type PaginationMeta = Schemas['PaginationMeta'];

export interface PaginatedResponse<T> {
  items: T[];
  pagination: PaginationMeta;
}

export type Category = Omit<Schemas['Category'], 'updated_at' | 'deleted_at'>;

export type Tag = Omit<Schemas['Tag'], 'updated_at' | 'deleted_at'>;

export type AdminPost = Omit<
  Schemas['AdminPostResponse'],
  'status' | 'page_render_mode' | 'scheduled_at' | 'deleted_at'
> & {
  status: 'draft' | 'published' | 'trashed';
  page_render_mode: 'editor' | 'custom_html' | 'sections';
};

/** 修订历史列表项（不含正文全文） */
export type RevisionSummary = Schemas['RevisionSummary'];

/** 修订详情（含完整正文） */
export type Revision = Schemas['Revision'];

export type PublicPostSummary = Omit<Schemas['PublicPostSummary'], 'category_id'>;

export type Comment = Omit<Schemas['AdminCommentItem'], 'status' | 'post_title' | 'post_slug' | 'post_content_type'> & {
  status: 'pending' | 'approved' | 'rejected' | 'deleted';
  post_title?: string;
  post_slug?: string;
  post_content_type?: Schemas['ContentType'];
};

export type Setting = Schemas['SettingItem'];

export type SetupStage = Schemas['SetupStage'];

export type SetupStatusResponse = Schemas['SetupStatusResponse'];

export type SetupInitializeResponse = Schemas['SetupInitializeResponse'];

export type MediaCategory = Omit<Schemas['MediaCategory'], 'updated_at' | 'deleted_at'>;

export type CreateMediaCategoryRequest = Schemas['CreateMediaCategoryRequest'];

export type UpdateMediaCategoryRequest = Schemas['UpdateMediaCategoryCrudRequest'];

export type MediaItem = Omit<
  Schemas['MediaItem'],
  'kind' | 'updated_at' | 'conversion_status' | 'conversion_retries' | 'conversion_error' | 'deleted_at'
> & {
  kind: 'image' | 'audio' | 'video' | 'file';
};

export type SelectOption = Schemas['SelectOption'];

export type ThemeConfigField = Schemas['ThemeConfigField'];

export type ThemeManifest = Omit<Schemas['ThemeManifest'], 'min_colophon_version'> & {
  min_colophon_version?: string;
};

export type ThemeSummary = {
  manifest: ThemeManifest;
  active: boolean;
};

export type ThemeDetailResponse = {
  manifest: ThemeManifest;
  config: Record<string, unknown>;
  schema: Record<string, ThemeConfigField>;
};

export type SaveThemeConfigRequest = {
  config: Record<string, unknown>;
};

export type ThemeUploadResponse = Schemas['ThemeUploadResponse'];

export type CurrentUser = Omit<
  Schemas['CurrentUser'],
  'theme_preference' | 'language' | 'deleted_at'
> & {
  theme_preference: 'system' | 'light' | 'dark';
  language: 'zh' | 'en';
};

export type BackupListResponse = Schemas['BackupListResponse'];

export type BackupScheduleResponse = Schemas['BackupScheduleResponse'];

export type BackupScheduleRequest = Schemas['BackupScheduleRequest'];

export type RestoreProgressResponse = Schemas['RestoreProgressResponse'];

export type TrashItem = Schemas['TrashItem'];

// ── Webhook ──

export type Webhook = Schemas['Webhook'];

export type WebhookDelivery = Schemas['WebhookDelivery'];

export type CreateWebhookRequest = Schemas['CreateWebhookRequest'];

export type UpdateWebhookRequest = Schemas['UpdateWebhookRequest'];

export type ApiKeyListItem = Schemas['ApiKeyListItem'];

export type CreateApiKeyResponse = Schemas['CreateApiKeyResponse'];
