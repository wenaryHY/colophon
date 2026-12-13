import { test, expect, TINY_PNG_BUFFER } from '../fixtures';
import { spawnSync } from 'node:child_process';
import { mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

export function remote() {
  test('Remote CLI pushes Markdown and protects local edits', async ({page,baseURL}) => {
    const keys = '/api/v1/admin/api-keys';
    const issued = await page.request.post(keys,{data:{name:'Remote test',permissions:'posts:drafts,posts:write,posts:preview,posts:publish,posts:delete,media:read,media:write'}});
    const key = (await issued.json()).data;
    const cwd = await mkdtemp(path.join(tmpdir(),'colophon-write-'));
    const binary = path.resolve('..',process.env.CARGO_TARGET_DIR || 'target','debug',process.platform==='win32'?'colophon.exe':'colophon');
    const env = {...process.env,COLOPHON_URL:baseURL,COLOPHON_API_KEY:key.api_key};
    const run = (args:string[],status=0,input='') => {
      const result=spawnSync(binary,args,{cwd,env,input,encoding:'utf8',timeout:15000});
      expect(result.status,result.stderr).toBe(status);
      return JSON.parse(status===0 ? result.stdout : result.stderr);
    };
    try {
      run(['post','list','--json']);
      expect(await readdir(cwd)).toEqual([]);
      const config = path.join(cwd,'config');
      const login = spawnSync(binary,['login','--profile','test','--json'], {
        cwd, env:{...env,APPDATA:config,XDG_CONFIG_HOME:config}, encoding:'utf8',timeout:15000,
      });
      expect(login.status,login.stderr).toBe(0);
      const saved = await readFile(path.join(config,'colophon','test.json'),'utf8');
      expect(saved.includes(key.api_key)).toBe(false);
      const bad = spawnSync(binary,['post','list'],{cwd,env:{...env,COLOPHON_API_KEY:'invalid'},timeout:15000});
      expect(bad.status).toBe(3);
      const markdown='---\ntitle: Remote note\nslug: remote-note\ncover: img.png\n---\n![photo][img]\n\n[img]: img.png\n';
      const file=path.join(cwd,'note.md');
      await writeFile(file,markdown);
      await writeFile(path.join(cwd,'img.png'),TINY_PNG_BUFFER);
      const push=['post','push','note.md','--json'];
      const first=run(push);
      expect(first.content_md).toContain('/uploads/');
      expect(first.cover_media_id).toBeTruthy();
      expect(await readFile(file,'utf8')).toBe(markdown);
      expect(run(push).revision).toBe(first.revision);
      await writeFile(file,markdown.replace('remote-note','new-remote-note'));
      const next=run(push);
      expect(next.id).toBe(first.id);
      expect(next.cover_media_id).toBe(first.cover_media_id);
      expect(next.slug).toBe('new-remote-note');
      expect(run(['post','sync'])['note.md'].modified).toBe(false);
      await writeFile(file,markdown+'Local changes');
      run(['post','pull',first.id,'note.md'],5);
      expect(await readFile(file,'utf8')).toContain('Local changes');
      const url=run(['post','preview',first.id]).url;
      await page.goto(url);
      await expect(page.locator('h1')).toHaveText('Remote note');
      const changed=run(['post','update',first.id,'--revision',String(next.revision),'--stdin'],0,'Remote edit');
      expect(changed.content_md).toBe('Remote edit');
      expect(run(push,5).code).toBe(5);
      expect(run(['post','diff','note.md']).remote_changed).toBe(true);
      run(['post','pull',first.id,'copy.md']);
      expect(await readFile(path.join(cwd,'copy.md'),'utf8')).toContain('Remote edit');
      const published=run(['post','publish',first.id,'--revision',String(changed.revision)]);
      expect(published.status).toBe('published');
      const draft=run(['post','unpublish',first.id,'--revision',String(published.revision)]);
      expect(draft.status).toBe('draft');
      await page.request.delete('/api/v1/admin/posts/'+first.id);
    } finally {
      await page.request.delete(keys+'/'+key.id);
      await rm(cwd,{recursive:true,force:true});
    }
  });
}
