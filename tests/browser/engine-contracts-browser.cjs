const {dismissStartupAnnouncement} = require('../support/browser.cjs');
// Exercise actual page bridge and actual receipt details with the audit's fixed random bytes.
'use strict';
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const url=pathToFileURL(path.resolve(__dirname,'../../index.html')).href;
const key='com.antares.clinic-in-session.web.demo-v1';
(async()=>{
    const browser=await chromium.launch({executablePath:process.env.CHROMIUM});
    const ctx=await browser.newContext({offline:true,reducedMotion:'reduce',viewport:{width:1366,height:768}});
    try{
        const page=await ctx.newPage(),errors=[];
        page.on('pageerror',e=>errors.push(e.message));
        page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
        await page.addInitScript(()=>Object.defineProperty(crypto,'getRandomValues',{value:array=>{array.fill(21);return array;}}));
        await page.goto(url);await dismissStartupAnnouncement(page);await page.waitForSelector('#btnCampaign');await page.evaluate(()=>sequence);
        assert.equal(await page.evaluate(k=>localStorage.getItem(k),key),null);
        const start = difficulty => act({kind:'start',mode:'campaign',level:1,department:'psychiatry',difficulty});
        async function act(action){await page.evaluate(async a=>{await dispatch(a);await sequence;},action);assert.deepEqual(errors,[]);}
        await start('normal');await act({kind:'exam',i:0,choices:['tsh']});await act({kind:'finish'});
        // No random or chart mutation; a fresh game after the early handoff.
        await start('easy');
        for(let n=0;n<8;n++)await act({kind:'standby_until_event'});
        await act({kind:'discharge',i:0});
        const final=await page.evaluate(key=>{
            const save=JSON.parse(localStorage.getItem(key)), p=snapshot.patients[0];
            const notice=gameState.notifications.find(n=>n.type==='finish_diag'&&n.patientId==='0');
            if(!notice)throw Error('No real discharge completeness notification');
            handleNotifClick(notice.id);
            return {rating:snapshot.rating,score:snapshot.score,now:snapshot.now,receipt:p.report.receipt,stored:save.patients[0].report.receipt};
        },key);
        const receiptText=await page.locator('.score-receipt').innerText();
        assert.deepEqual([final.now,final.rating,final.score],[950,48,625]);
        assert.deepEqual(final.receipt,final.stored);
        assert.match(receiptText,/\+59\s*→\s*\+48\s*（-11）/,'rendered receipt must match rating');
        assert.match(receiptText,/677\s*→\s*625\s*（-52）/,'rendered receipt must match final score');
        assert.deepEqual(errors,[]);
        console.log('PASS actual browser receipt modal reports final 59→48, 677→625');
        await start('normal');await act({kind:'exam',i:0,choices:['tsh']});await act({kind:'finish'});
        const before=await page.evaluate(key=>({
            exact:localStorage.getItem(key),
            state:[snapshot.now,snapshot.phase,snapshot.patients[0].status,snapshot.patients[0].exam_returning,snapshot.patients[0].pending_exams,snapshot.patients[0].exams]
        }),key);
        assert.deepEqual(before.state,[480,'handoff','examining',false,[],[]]);
        await page.reload();await dismissStartupAnnouncement(page);await page.waitForSelector('#btnCampaign');await page.evaluate(()=>sequence);
        const after=await page.evaluate(key=>({
            exact:localStorage.getItem(key),
            state:[snapshot.now,snapshot.phase,snapshot.patients[0].status,snapshot.patients[0].exam_returning,snapshot.patients[0].pending_exams,snapshot.patients[0].exams]
        }),key);
        assert.deepEqual(after.state,before.state,'page reload cannot convert historical cancelled exams into a completed return');
        assert.equal(after.exact,before.exact,'page reload must not write the saved chart');
        await act({kind:'retry'});
        assert(await page.evaluate(()=>snapshot.phase==='game'&&snapshot.patients.every(p=>!p.carried&&!p.exam_returning&&!p.pending_exams.length)));
        assert.deepEqual(errors,[]);
        console.log('PASS browser reload preserves early-handoff exam history and clean retry');

    }finally{await ctx.close();await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
