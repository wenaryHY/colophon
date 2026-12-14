import { expect, it } from 'vitest';
import { uploadPolicy } from '../hooks/useUploadLimit';

it('matches JPEG aliases, configured types and the image-only cover picker', () => {
  const selected = [{key:'media_allowed_types', value:'jpeg,zip'}];
  const limited = uploadPolicy(selected, false);
  expect(limited.allows('cover.JPG')).toBe(true);
  expect(limited.allows('cover.jpeg.html')).toBe(false);
  expect(limited.allows('icon.svg')).toBe(false);
  expect(uploadPolicy(selected, true).allows('files.zip')).toBe(false);
  const all = [{key:'media_allow_all',value:'true'}];
  expect(uploadPolicy(all, false).allows('anything')).toBe(true);
  expect(uploadPolicy(all, true).allows('page.html')).toBe(false);
  expect(uploadPolicy([{key:'media_allowed_types',value:''}], false).allows('a.png')).toBe(false);
});
