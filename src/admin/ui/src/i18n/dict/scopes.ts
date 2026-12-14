export const scopeLabels = {
  'posts:drafts': {
    zh: { title: '读取文章与草稿', description: '查看文章列表和全文，包括未发布内容。' },
    en: { title: 'Read posts and drafts', description: 'List and read posts, including unpublished content.' },
  },
  'posts:write': {
    zh: { title: '写入草稿', description: '创建草稿。修改已有草稿还需读取权限。' },
    en: { title: 'Write drafts', description: 'Create drafts. Editing existing drafts also requires read access.' },
  },
  'posts:publish': {
    zh: { title: '发布与撤回', description: '发布或撤回已有文章，需同时授予读取权限。' },
    en: { title: 'Publish and unpublish', description: 'Change publication status. Requires post read access.' },
  },
  'posts:delete': {
    zh: { title: '删除文章', description: '将文章移至回收站。' },
    en: { title: 'Delete posts', description: 'Move posts to the trash.' },
  },
  'posts:preview': {
    zh: { title: '生成预览链接', description: '为单篇草稿签发临时链接，需同时授予读取权限。' },
    en: { title: 'Create preview links', description: 'Issue temporary draft links. Requires post read access.' },
  },
  'media:read': {
    zh: { title: '读取媒体', description: '查看媒体列表、文件详情和媒体分类。' },
    en: { title: 'Read media', description: 'View files, details and media categories.' },
  },
  'media:write': {
    zh: { title: '管理媒体', description: '上传文件、重命名和调整媒体分类。' },
    en: { title: 'Write media', description: 'Upload and rename files and manage media categories.' },
  },
  'taxonomy:write': {
    zh: { title: '管理分类与标签', description: '创建、修改或删除文章分类和标签。' },
    en: { title: 'Manage categories and tags', description: 'Create, edit or delete post categories and tags.' },
  },
  'backup:create': {
    zh: { title: '创建备份', description: '触发站点备份。' },
    en: { title: 'Create backups', description: 'Start a site backup.' },
  },
  'backup:restore': {
    zh: { title: '还原备份', description: '从备份还原站点，可能覆盖当前数据。' },
    en: { title: 'Restore backups', description: 'Restore a site backup. Current data may be overwritten.' },
  },
} as const;
