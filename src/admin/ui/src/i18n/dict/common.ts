// 通用文本字典
export const commonDict = {
  zh: {
    // 操作按钮
    save: '保存',
    cancel: '取消',
    confirm: '确认',
    delete: '删除',
    edit: '编辑',
    create: '创建',
    add: '添加',
    remove: '移除',
    search: '搜索',
    filter: '筛选',
    refresh: '刷新',
    close: '关闭',
    editorUndo: '撤销',
    editorRedo: '重做',
    loading: '加载中...',
    saving: '保存中...',
    deleting: '删除中...',
    uploading: '上传中...',
    processing: '处理中...',

    // 状态
    success: '成功',
    error: '错误',
    warning: '警告',
    info: '提示',
    pending: '待处理',
    completed: '已完成',
    failed: '失败',

    // 通用提示
    saveSuccess: '保存成功',
    saveFailed: '保存失败',
    deleteSuccess: '删除成功',
    deleteFailed: '删除失败',
    createSuccess: '创建成功',
    createFailed: '创建失败',
    updateSuccess: '更新成功',
    updateFailed: '更新失败',
    confirmDelete: '确定要删除吗？此操作不可恢复。',
    confirmAction: '确定要执行此操作吗？',
    noData: '暂无数据',
    loadMore: '加载更多',
    viewAll: '查看全部',

    // 表单
    required: '必填',
    optional: '选填',
    invalidInput: '输入无效',
    pleaseSelect: '请选择',
    pleaseInput: '请输入',

    // 分页
    prev: '上一页',
    next: '下一页',
    page: '页',
    total: '共',
    items: '条',

    // 状态标签（StatusBadge）
    statusPublished: '已发布',
    statusDraft: '草稿',
    statusTrashed: '回收站',
    statusPending: '待审核',
    statusApproved: '已通过',
    statusRejected: '已拒绝',
    statusDeleted: '已删除',

    // 确认对话框
    confirmDialogTitle: '确认操作',

    // 语言标签
    langZh: '中文',
    langEn: 'English',
    lightMode: '浅色',
    darkMode: '深色',

    // 恢复/丢弃草稿
    draftRecover: '恢复',
    draftDiscard: '丢弃',

    // 预览
    preview: '预览',

    // Webhook
    webhookName: '名称',
    webhookUrl: '目标 URL',
    webhookEvents: '事件',
    webhookSecret: '签名密钥',
    webhookEnabled: '启用',
    webhookMaxRetries: '最大重试次数',
    webhookLastTriggered: '最后触发',
    webhookLastError: '最后错误',
    webhookDeliveries: '投递记录',
    webhookCreate: '创建 Webhook',
    webhookEdit: '编辑 Webhook',
    webhookNoDeliveries: '暂无投递记录',
    webhookUrlPlaceholder: 'https://example.com/webhook',
    webhookEventsPlaceholder: 'post.after_publish,post.after_save',
    webhookSecretPlaceholder: '可选，用于 HMAC-SHA256 签名',
    webhookStatusSuccess: '成功',
    webhookStatusFailed: '失败',
    webhookDuration: '耗时',
    webhooksSubtitle: '管理 Webhook 通知配置',

    // 时间选择器
    timeHourAbbreviation: '时',

    // 权限
    permissionDenied: '当前账号无权访问管理后台。',
    permissionDeniedToAdmin: '权限不足，无法访问管理后台',
  },
  en: {
    // Actions
    save: 'Save',
    cancel: 'Cancel',
    confirm: 'Confirm',
    delete: 'Delete',
    edit: 'Edit',
    create: 'Create',
    add: 'Add',
    remove: 'Remove',
    search: 'Search',
    filter: 'Filter',
    refresh: 'Refresh',
    close: 'Close',
    editorUndo: 'Undo',
    editorRedo: 'Redo',
    loading: 'Loading...',
    saving: 'Saving...',
    deleting: 'Deleting...',
    uploading: 'Uploading...',
    processing: 'Processing...',

    // Status
    success: 'Success',
    error: 'Error',
    warning: 'Warning',
    info: 'Info',
    pending: 'Pending',
    completed: 'Completed',
    failed: 'Failed',

    // Messages
    saveSuccess: 'Saved successfully',
    saveFailed: 'Failed to save',
    deleteSuccess: 'Deleted successfully',
    deleteFailed: 'Failed to delete',
    createSuccess: 'Created successfully',
    createFailed: 'Failed to create',
    updateSuccess: 'Updated successfully',
    updateFailed: 'Failed to update',
    confirmDelete: 'Are you sure you want to delete? This action cannot be undone.',
    confirmAction: 'Are you sure you want to perform this action?',
    noData: 'No data available',
    loadMore: 'Load more',
    viewAll: 'View all',

    // Form
    required: 'Required',
    optional: 'Optional',
    invalidInput: 'Invalid input',
    pleaseSelect: 'Please select',
    pleaseInput: 'Please enter',

    // Pagination
    prev: 'Previous',
    next: 'Next',
    page: 'Page',
    total: 'Total',
    items: 'items',

    // Status badges
    statusPublished: 'Published',
    statusDraft: 'Draft',
    statusTrashed: 'Trashed',
    statusPending: 'Pending',
    statusApproved: 'Approved',
    statusRejected: 'Rejected',
    statusDeleted: 'Deleted',

    // Confirm dialog
    confirmDialogTitle: 'Confirm Action',

    // Language labels
    langZh: '中文',
    langEn: 'English',
    lightMode: 'Light',
    darkMode: 'Dark',

    // Draft
    draftRecover: 'Recover',
    draftDiscard: 'Discard',

    // Preview
    preview: 'Preview',

    // Webhook
    webhookName: 'Name',
    webhookUrl: 'Target URL',
    webhookEvents: 'Events',
    webhookSecret: 'Secret',
    webhookEnabled: 'Enabled',
    webhookMaxRetries: 'Max Retries',
    webhookLastTriggered: 'Last Triggered',
    webhookLastError: 'Last Error',
    webhookDeliveries: 'Deliveries',
    webhookCreate: 'Create Webhook',
    webhookEdit: 'Edit Webhook',
    webhookNoDeliveries: 'No deliveries yet',
    webhookUrlPlaceholder: 'https://example.com/webhook',
    webhookEventsPlaceholder: 'post.after_publish,post.after_save',
    webhookSecretPlaceholder: 'Optional, for HMAC-SHA256 signature',
    webhookStatusSuccess: 'Success',
    webhookStatusFailed: 'Failed',
    webhookDuration: 'Duration',
    webhooksSubtitle: 'Manage webhook notification configs',

    // TimePicker
    timeHourAbbreviation: 'h',

    // Permissions
    permissionDenied: 'Permission denied. You do not have access to the admin panel.',
    permissionDeniedToAdmin: 'Insufficient permissions to access the admin panel',
  },
};
