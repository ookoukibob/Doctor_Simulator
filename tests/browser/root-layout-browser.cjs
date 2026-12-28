const {dismissStartupAnnouncement} = require('../support/browser.cjs');
// The moved production tree must start directly from file:// and via an
// actual localhost HTTP listener, using only the local published asset set.
'use strict';
const assert = require('node:assert/strict');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const {execFileSync} = require('node:child_process');
const {pathToFileURL} = require('node:url');
const {launchClinicBrowser,createClinicContext,settleAction,clickAndSettle} = require('../support/browser.cjs');
const root = path.resolve(__dirname,'../..');
const allowed = new Set(JSON.parse(execFileSync('python3',['tools/published_assets.py','--json'],{
    cwd:root,encoding:'utf8'
})).published);
const mime = {'.html':'text/html; charset=utf-8','.js':'text/javascript; charset=utf-8',
    '.css':'text/css; charset=utf-8','.png':'image/png'};
function createServer() {
    return http.createServer((request,response)=>{
        let name;
        try {
            const url=new URL(request.url,'http://127.0.0.1');
            name=decodeURIComponent(url.pathname).slice(1) || 'index.html';
        } catch (_) {response.writeHead(404).end();return;}
        if(!allowed.has(name)){response.writeHead(404).end();return;}
        response.writeHead(200,{'Content-Type':mime[path.extname(name)]||'application/octet-stream'});
        fs.createReadStream(path.join(root,name)).pipe(response);
    });
}
async function smoke(browser,url,origin) {
    const context=await createClinicContext(browser,{
        offline:!origin,viewport:{width:1440,height:900},reducedMotion:'reduce'
    });
    try {
        // The HTTP test uses only this ephemeral loopback server.
        if(origin) await context.route('**/*',route=>{
            const target=new URL(route.request().url());
            return target.origin===origin ? route.continue() : route.abort();
        });
        const page=await context.newPage();
        page.setDefaultTimeout(12000);
        const errors=[],failed=[];
        page.on('pageerror',error=>errors.push(error.message));
        page.on('requestfailed',request=>failed.push(request.url()));
        await page.goto(url);await dismissStartupAnnouncement(page);
        await page.waitForSelector('#btnCampaign');
        await settleAction(page);
        const start=await page.evaluate(async()=>{
            function imageUrl(selector) {
                const bg=getComputedStyle(document.querySelector(selector)).backgroundImage;
                return bg.match(/url\(["']?([^"')]+)["']?\)/)?.[1];
            }
            const paths=[imageUrl('body'),imageUrl('#loadingOverlay')];
            const images=await Promise.all(paths.map(async src=>{
                if(!src)throw Error('background url missing');
                const img=new Image();
                img.src=src;await img.decode();
                return {path:new URL(src).pathname,width:img.naturalWidth,height:img.naturalHeight};
            }));
            return {phase:snapshot.phase,cases:snapshot.cases.length,images,
                css:[...document.styleSheets].map(s=>new URL(s.href).pathname),
                view:typeof window.__TAURI__.core.invoke};
        });
        assert.equal(start.phase,'menu');
        assert.equal(start.cases,JSON.parse(fs.readFileSync(path.join(root,'database/manifests/case-index.json'),'utf8')).length);
        assert.equal(start.view,'function');
        assert(start.images[0].path.endsWith('/web/assets/images/hospital-morning.png'));
        assert(start.images[1].path.endsWith('/web/assets/images/loading-corridor.png'));
        assert(start.images.every(img=>img.width>0&&img.height>0));
        assert.deepEqual(start.css.map(p=>p.substring(p.lastIndexOf('/web/'))),
            ['/web/styles/styles.css','/web/styles/game-ui.css','/web/styles/responsive.css']);
        for(const selector of ['#btnCampaign','[data-diff=easy]','#btnDiffNext','[data-dept=psychiatry]',
            '#btnDeptNext','#btnTutorialDecline','#btnStartShift']) {
            await clickAndSettle(page,selector);
        }
        await page.waitForSelector('#btnDoctor');
        const before=await page.evaluate(()=>snapshot.now);
        await clickAndSettle(page,'#btnWait');
        const after=await page.evaluate(()=>({now:snapshot.now,phase:snapshot.phase}));
        assert(after.now>before);
        assert.equal(after.phase,'game');
        assert.deepEqual(errors,[]);
        assert.deepEqual(failed.filter(u=>!u.endsWith('/favicon.ico')),[]);
        console.log(`${origin?'loopback HTTP':'file://'} launch, both CSS images decoded, real start/wait ${before}→${after.now}: PASS`);
    } finally {await context.close();}
}
(async()=>{
    const server=createServer();
    await new Promise((resolve,reject)=>{server.once('error',reject);server.listen(0,'127.0.0.1',resolve);});
    let browser;
    try {
        browser=await launchClinicBrowser();
        await smoke(browser,pathToFileURL(path.join(root,'index.html')).href,null);
        const origin=`http://127.0.0.1:${server.address().port}`;
        await smoke(browser,origin+'/index.html',origin);
    } finally {if(browser)await browser.close(); await new Promise(resolve=>server.close(resolve));}
})().catch(error=>{console.error(error);process.exitCode=1});
