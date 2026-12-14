import { expect, it } from 'vitest';
import { scopeLabels } from '../i18n/dict/scopes';

it('provides bilingual titles and descriptions for every API key scope', () => {
  expect(Object.keys(scopeLabels)).toHaveLength(10);
  for (const { zh, en } of Object.values(scopeLabels)) {
    for (const key of ['title', 'description'] as const) {
      expect(zh[key]).toMatch(/[一-龥]/);
      expect(en[key]).toMatch(/^[A-Za-z]/);
    }
  }
});
