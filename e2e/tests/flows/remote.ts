import { setTimeout as delay } from 'node:timers/promises';
import { createServer } from 'node:http';
import { promisify } from 'node:util';
import { test, expect, TINY_PNG_BUFFER } from '../fixtures';
import { execFile, spawn, spawnSync } from 'node:child_process';
import { createInterface } from 'node:readline';
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';

export function remote() {
  test('Remote CLI pushes Markdown and MCP gates destructive operations', async ({page,baseURL}) => {
    const keys = '/api/v1/admin/api-keys';
    const issued = await page.request.post(keys,{data:{name:'Remote test',permissions:'posts:drafts,posts:write,posts:preview,posts:publish,posts:delete,taxonomy:write,media:read,media:write'}});
    const key = (await issued.json()).data;
    const cwd = await mkdtemp(path.join(tmpdir(),'colophon-write-'));
    const binary = path.resolve('..',process.env.CARGO_TARGET_DIR || 'target','debug',process.platform==='win32'?'colophon.exe':'colophon');
    const env = {...process.env,COLOPHON_URL:baseURL,COLOPHON_API_KEY:key.api_key};
    const run = async (args:string[],status=0,input='') => {
      // Each process makes multiple requests against the same 10 req/s bucket.
      await delay(400);
      const result=spawnSync(binary,args,{cwd,env,input,encoding:'utf8',timeout:15000});
      expect(result.status,result.stderr).toBe(status);
      return JSON.parse(status===0 ? result.stdout : result.stderr);
    };
    try {
      const help = spawnSync(binary, ['--help'], {cwd,env,encoding:'utf8'});
      expect(help.status).toBe(0);
      expect(help.stdout).toMatch(/post\s+Manage remote posts/);
      expect(help.stdout).toMatch(/media\s+List and upload media/);
      const mock = createServer();
      const methods:string[]=[];
      let canPreview = true;
      let initial = true;
      mock.on('request',(request,response)=>{
        methods.push(request.method!);
        if (request.method === 'POST' && request.url?.endsWith('/posts')) {
          response.end(JSON.stringify({id:'saved',title:'Saved',status:'draft',revision:1}));
        } else if (request.url?.endsWith('/posts/saved/preview-token')) {
          response.writeHead(500).end();
        } else if (initial || request.method === 'POST') {
          initial = false;
          response.writeHead(429,{'Retry-After':'1'}).end();
        } else if (request.url?.includes('/posts?')) {
          response.end(JSON.stringify({items:[{id:'legacy',content_html:'html',content_md:'text'}]}));
        } else {
          response.end(JSON.stringify({site:'local',scopes:canPreview ? ['posts:drafts','posts:preview'] : ['posts:drafts']}));
        }
      });
      await new Promise<void>(resolve=>mock.listen(0,'127.0.0.1',resolve));
      try {
        const address=mock.address();
        if (!address || typeof address==='string') throw Error('missing mock port');
        const local={...env,COLOPHON_URL:'http://127.0.0.1:'+address.port,COLOPHON_API_KEY:'synthetic'};
        await expect(promisify(execFile)(binary,['post','preview','mock'],{cwd,env:local,timeout:8000})).rejects.toMatchObject({code:7});
        expect(methods).toEqual(['GET','GET','POST']);
        const legacy = await promisify(execFile)(binary,['post','list','--json'],{cwd,env:local,timeout:8000});
        expect(JSON.parse(legacy.stdout).items).toEqual([{id:'legacy'}]);
        const pushStdin = async (...flags:string[]) => {
          methods.length = 0;
          const command = promisify(execFile)(binary,['--profile','demo','post','push','--stdin',...flags],{cwd,env:local,timeout:8000});
          command.child.stdin!.end('# Saved');
          return (await command).stdout;
        };
        const fallback = await pushStdin('--url',local.COLOPHON_URL);
        expect(fallback).toContain('Preview unavailable. Retry with colophon --profile demo --url '+local.COLOPHON_URL+' post preview saved');
        expect(fallback).toContain('colophon --profile demo --url '+local.COLOPHON_URL+' post publish --revision 1 saved');
        expect(methods).toEqual(['GET','POST','POST']);
        expect(JSON.parse(await pushStdin('--json')).id).toBe('saved');
        expect(methods).toEqual(['GET','POST']);
        canPreview = false;
        expect(await pushStdin()).toContain('Preview requires posts:preview');
        expect(methods).toEqual(['GET','POST']);
      } finally { mock.close(); }
      await run(['post','list','--json']);
      expect(await readdir(cwd)).toEqual([]);
      const child = spawn(binary,['mcp','--workspace','.'],{cwd,env,stdio:'pipe'});
      try {
        const lines = createInterface({input:child.stdout})[Symbol.asyncIterator]();
        const rpc = async (id:number,method:string,params:object) => {
          child.stdin.write(JSON.stringify({jsonrpc:'2.0',id,method,params})+'\n');
          const line = await lines.next();
          expect(line.done).toBeFalsy();
          const reply=JSON.parse(line.value);
          expect(reply.id).toBe(id);
          return reply.result;
        };
        await rpc(1,'initialize',{protocolVersion:'2025-03-26',capabilities:{},clientInfo:{name:'test',version:'1'}});
        child.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n');
        const list=await rpc(2,'tools/list',{});
        const names=list.tools.map((t:{name:string})=>t.name);
        expect(names).toHaveLength(8);
        expect(names).toContain('upsert_draft');
        expect((await rpc(5,'tools/call',{name:'upload_media',arguments:{path:'../outside.png'}})).isError).toBe(true);
        expect(names).not.toContain('publish_post');
        expect(names).not.toContain('delete_post');
        expect((await rpc(3,'tools/call',{name:'publish_post',arguments:{id:'blocked',revision:1}})).isError).toBe(true);
        const draft=await rpc(4,'tools/call',{name:'upsert_draft',arguments:{title:'Agent note',content_md:'Agent body'}});
        const agentPost=JSON.parse(draft.content[0].text);
        expect(agentPost.status).toBe('draft');
        await page.request.delete('/api/v1/admin/posts/'+agentPost.id);
      } finally {
        child.stdin.end();
        child.kill();
      }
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
      const first=(await run(push));
      expect(first.content_md).toContain('/uploads/');
      const receipt = async (args: string[], input = '') => {
        await delay(1000);
        const result = spawnSync(binary, ['post','push',...args], {cwd,env,input,encoding:'utf8',timeout:15000});
        expect(result.status,result.stderr).toBe(0);
        expect(result.stdout).not.toMatch(/content_md|content_html|source_sha256/);
        expect(result.stdout).not.toContain(key.api_key);
        return result.stdout;
      };
      const same = await receipt(['note.md']);
      expect(same).toContain('Remote note');
      expect(same).toContain('draft');
      expect(same).toContain('unchanged');
      expect(same).toContain('0 uploaded, 2 reused');
      expect(same).toContain('colophon post publish --revision ' + first.revision + ' ' + first.id);
      const link = same.match(/Preview: (https?:\/\/\S+)/)?.[1];
      expect(link).toBeTruthy();
      expect((await page.request.get(link!)).status()).toBe(200);
      await writeFile(path.join(cwd,'fresh.png'),Buffer.concat([TINY_PNG_BUFFER,Buffer.from('push-test')]));
      const fresh = await receipt(['--stdin','--base-dir','.'], '# 求职APP数据深度分析让你的简历脱颖而出\n![a](fresh.png) ![b](fresh.png)');
      expect(fresh).toContain('求职APP');
      expect(fresh).toContain('1 uploaded, 1 reused');
      const remoteId = fresh.match(/publish --revision 1 ([a-zA-Z0-9_-]+)/)?.[1];
      expect(remoteId).toBeTruthy();
      const typed = await run(['post','get',remoteId!,'--json']);
      expect(typed.slug).toBe('qiu-zhi-appshu-ju-shen-du-fen-xi-rang-ni-de-jian');
      await page.request.delete('/api/v1/admin/posts/'+remoteId);
      const list = await run(['post','list','--json']);
      const rows = (await (await page.request.get('/api/v1/admin/posts?content_type=post')).json()).data;
      for (const result of [list, rows]) {
        const summary = result.items.find((item: { id: string }) => item.id === first.id);
        expect(summary.revision).toBe(first.revision);
        expect(summary.tags).toEqual(first.tags);
        for (const key of ['content_md','content_html','content_document','custom_html_source']) {
          expect(summary).not.toHaveProperty(key);
        }
      }
      expect((await run(['post','get',first.id])).content_md).toBe(first.content_md);
      expect(first.cover_media_id).toBeTruthy();
      expect(await readFile(file,'utf8')).toBe(markdown);
      expect((await run(push)).revision).toBe(first.revision);
      await writeFile(file,markdown.replace('remote-note','new-remote-note'));
      const next=(await run(push));
      expect(next.id).toBe(first.id);
      expect(next.cover_media_id).toBe(first.cover_media_id);
      expect(next.slug).toBe('new-remote-note');
      expect((await run(['post','sync']))['note.md'].modified).toBe(false);
      await writeFile(path.join(cwd,'img.png'),Buffer.concat([TINY_PNG_BUFFER, Buffer.from('edited')]));
      await run(['post','publish','note.md'],5);
      await writeFile(path.join(cwd,'img.png'),TINY_PNG_BUFFER);
      await writeFile(file,markdown+'Local changes');
      await run(['post','publish','./note.md'],5);
      await run(['post','pull',first.id,'note.md'],5);
      expect(await readFile(file,'utf8')).toContain('Local changes');
      const url=(await run(['post','preview',first.id])).url;
      await page.goto(url);
      await expect(page.locator('h1')).toHaveText('Remote note');
      const frame = page.locator('iframe');
      await expect(frame).toHaveAttribute('sandbox','allow-same-origin');
      await expect.poll(() => page.frameLocator('iframe').locator('img').first().evaluate(img => (img as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
      const changed=await run(['post','update',first.id,'--revision',String(next.revision),'--stdin'],0,'Remote edit');
      expect(changed.content_md).toBe('Remote edit');
      await writeFile(file,markdown.replace('remote-note','new-remote-note'));
      await run(['post','publish','./note.md'],5);
      await writeFile(file,markdown+'Local changes');
      expect((await run(push,5)).code).toBe(5);
      expect((await run(['post','diff','note.md'])).remote_changed).toBe(true);
      await run(['post','pull',first.id,'copy.md']);
      expect(await readFile(path.join(cwd,'copy.md'),'utf8')).toContain('Remote edit');
      const wiki = '---\ntitle: 双链测试\ntags: [笔记/测试, 笔记/测试]\n---\n![[配图.png|570]]\n\n~~~\n![[忽略.png]]\n~~~';
      const wikiFile=path.join(cwd,'wiki.md');
      await writeFile(wikiFile,wiki);
      await mkdir(path.join(cwd,'assets'));
      await writeFile(path.join(cwd,'assets','配图.png'),TINY_PNG_BUFFER);
      const wikiPush=['post','push','wiki.md','--json'];
      expect((await run(wikiPush,2)).error).toContain('--create-tags');
      const mapped=await run([...wikiPush,'--create-tags']);
      expect(mapped.tags.map((tag:{name:string})=>tag.name)).toEqual(['笔记/测试']);
      expect(mapped.content_md).toContain('/uploads/');
      expect(mapped.content_md).toContain('![[忽略.png]]');
      expect(await readFile(wikiFile,'utf8')).toBe(wiki);
      await writeFile(wikiFile,wiki+'\n补记');
      expect((await run(wikiPush)).tags[0].id).toBe(mapped.tags[0].id);
      await mkdir(path.join(cwd,'other'));
      await writeFile(path.join(cwd,'other','配图.png'),TINY_PNG_BUFFER);
      expect((await run(wikiPush,2)).error).toContain('ambiguous image');
      await page.request.delete('/api/v1/admin/posts/'+mapped.id);
      const published=await run(['post','publish',first.id,'--revision',String(changed.revision)]);
      expect(published.status).toBe('published');
      const draft=await run(['post','unpublish',first.id,'--revision',String(published.revision)]);
      expect(draft.status).toBe('draft');
      await run(['post','pull',first.id,'review.md']);
      const review = path.join(cwd,'review.md');
      const before = await readFile(review,'utf8');
      const live = await run(['post','publish','./review.md']);
      expect(live.id).toBe(first.id);
      expect(live.status).toBe('published');
      expect((await run(['post','diff','review.md'])).remote_changed).toBe(false);
      expect(await readFile(review,'utf8')).toBe(before);
      await page.request.delete('/api/v1/admin/posts/'+first.id);
    } finally {
      await page.request.delete(keys+'/'+key.id);
      await rm(cwd,{recursive:true,force:true});
    }
  });
}
