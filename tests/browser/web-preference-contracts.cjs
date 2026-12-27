const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright');

const url = pathToFileURL(path.join(__dirname, '../..', 'index.html')).href;
const key = 'com.antares.clinic-in-session.web.demo-v1';
const settle = page => page.evaluate(async () => { await sequence; await sequence; });
async function click(page, selector) { await page.click(selector); await settle(page); }
async function close(page) {
    if (await page.locator('#modalClose:visible').count()) await click(page, '#modalClose');
}
async function state(page) {
    return page.evaluate(k => {
        const save = JSON.parse(localStorage.getItem(k));
        return {ui:{...gameState.settings}, engine:snapshot.settings, disk:save?.settings,
            used:snapshot.used_hints, diskUsed:save?.used_hints, now:snapshot.now,
            score:snapshot.score, diskScore:save?.score,
            banner:!!document.querySelector('#clinicalHintBanner'), zoom:Number(getComputedStyle(document.documentElement).zoom),
            dialog:document.querySelector('.modal-panel h2')?.textContent};
    }, key);
}
async function assertSetting(page, name, value) {
    const s = await state(page);
    assert.deepEqual([s.ui[name],s.engine[name],s.disk[name]],[value,value,value],name+' must be committed in all three views');
    const toggle=page.locator(`[data-setting="${name}"]:visible`);
    if (await toggle.count()) assert.equal(await toggle.evaluate(e=>e.classList.contains('on')),Boolean(value),name+' toggle');
    return s;
}
async function settings(page, tab='general') {
    await click(page, await page.locator('#btnHudSettings:visible').count() ? '#btnHudSettings' : '#btnSettings');
    await click(page, '[data-settings-tab="'+tab+'"]');
}
async function start(page) {
    await page.evaluate(async()=>await dispatch({kind:'start',mode:'campaign',difficulty:'normal',department:'psychiatry',level:1}));
    await page.waitForSelector('#btnHudSettings');
}
async function failOnce(page) {
    await page.evaluate(k=>{
        const orig=Storage.prototype.setItem;
        Storage.prototype.setItem=function(name,value) {
            if(name===k){Storage.prototype.setItem=orig;throw new DOMException('test quota','QuotaExceededError');}
            return orig.call(this,name,value);
        };
    },key);
}
async function boot(context) {
    const page=await context.newPage();
    page.setDefaultTimeout(12000);
    await page.goto(url);
    await page.waitForSelector('#btnCampaign');
    return page;
}
async function preferenceTest(context) {
    const p=await boot(context);
    await start(p);
    await click(p,'[data-slot="op-01"]');
    await settings(p);
    const before=await state(p);
    assert.equal(before.ui.hintsEnabled,false);
    const raw=await p.evaluate(k=>localStorage.getItem(k),key);
    await failOnce(p);
    await click(p,'[data-setting=hintsEnabled]');
    assert.match((await state(p)).dialog,/操作未完成/);
    assert.equal(await p.evaluate(k=>localStorage.getItem(k),key),raw,'failed write changes no bytes');
    let s=await assertSetting(p,'hintsEnabled',false);
    assert.equal(s.used,false); assert.equal(s.diskUsed,false); assert.equal(s.banner,false);
    assert.equal(s.score,before.score); assert.equal(s.score,s.diskScore);
    await close(p);
    await click(p,'[data-slot="op-01"]');
    await click(p,'#btnDiag');
    assert.equal(await p.locator('.diag-option.hint-highlight').count(),0);
    await click(p,'#diagClose');
    await click(p,'#btnWait');
    await click(p,'[data-slot="op-01"]');
    s=await assertSetting(p,'hintsEnabled',false);
    assert.equal(s.banner,false); assert.equal(s.used,false);
    const unassistedScore=s.score;
    await settings(p);
    await click(p,'[data-setting=hintsEnabled]');
    s=await assertSetting(p,'hintsEnabled',true);
    assert.equal(s.used,true); assert.equal(s.diskUsed,true); assert.equal(s.banner,true);
    assert.equal(s.score,Math.floor(unassistedScore*0.8),'normal difficulty applies the hint discount only on commit');
    assert.equal(s.score,s.diskScore);
    await close(p); await click(p,'#btnDiag');
    assert.equal(await p.locator('.diag-option.hint-highlight').count(),1);
    await click(p,'#diagClose');
    await p.close();
}
async function queuedTest(context) {
    const p=await boot(context);await start(p);await settings(p);
    const initial=await state(p);
    await failOnce(p);
    await p.evaluate(()=>{navigator.locks.request('clinic-save',()=>new Promise(resolve=>{
        window.releasePreferenceLock=resolve;window.preferenceLockHeld=true;
    }));});
    await p.waitForFunction(()=>window.preferenceLockHeld);
    await p.click('[data-setting=hintsEnabled]');
    await p.click('[data-setting=abbrevTipsEnabled]');
    // Even while a committed setting is pending, the clinical UI uses confirmed values.
    assert.equal((await state(p)).ui.hintsEnabled,false,'uncommitted hint cannot leak into game state');
    await p.evaluate(()=>window.releasePreferenceLock());
    await settle(p);
    await assertSetting(p,'hintsEnabled',false);
    await assertSetting(p,'abbrevTipsEnabled',!initial.ui.abbrevTipsEnabled);
    await close(p);await settings(p);
    await failOnce(p);
    await p.evaluate(()=>{window.preferenceLockHeld=false;navigator.locks.request('clinic-save',()=>new Promise(resolve=>{
        window.releasePreferenceLock=resolve;window.preferenceLockHeld=true;
    }));});
    await p.waitForFunction(()=>window.preferenceLockHeld);
    await p.click('[data-setting=hintsEnabled]');
    await p.click('[data-setting=hintsEnabled]');
    await p.evaluate(()=>window.releasePreferenceLock());
    await settle(p);
    const twice=await assertSetting(p,'hintsEnabled',false);
    assert.equal(twice.used,false,'later explicit off selection survives earlier failure');
    await close(p);await settings(p);
    await click(p,'[data-setting=hintsEnabled]');
    let s=await assertSetting(p,'hintsEnabled',true);
    assert.equal(s.used,true);assert.equal(s.diskUsed,true);
    await p.reload();await p.waitForSelector('#btnContinue:enabled');await settle(p);
    await assertSetting(p,'hintsEnabled',true);
    await assertSetting(p,'abbrevTipsEnabled',!initial.ui.abbrevTipsEnabled);
    await p.close();
}
async function staleTest(context) {
    const owner=await boot(context);await start(owner);
    const stale=await boot(context);await settings(stale);
    const old=await state(stale);assert.equal(old.ui.hintsEnabled,false);
    await settings(owner);await click(owner,'[data-setting=hintsEnabled]');
    await assertSetting(owner,'hintsEnabled',true);
    const raw=await owner.evaluate(k=>localStorage.getItem(k),key);
    await click(stale,'[data-setting=hintsEnabled]');
    const s=await state(stale);
    assert.equal(s.dialog,'操作未完成');
    assert.match(await stale.locator('.modal-panel').innerText(),/其他页面/);
    assert.deepEqual([s.ui.hintsEnabled,s.engine.hintsEnabled,s.disk.hintsEnabled],[false,false,true]);
    assert.equal(await owner.evaluate(k=>localStorage.getItem(k),key),raw);
    await stale.reload();await stale.waitForSelector('#btnContinue:enabled');await settle(stale);
    await assertSetting(stale,'hintsEnabled',true);
    await owner.close();await stale.close();
}

async function audioTest(context) {
    const p=await boot(context);await start(p);await settings(p,'audio');
    const initial=await state(p);
    const slider=p.locator('[data-slider-key=masterVolume]');
    await failOnce(p);
    await slider.fill('32');await settle(p);
    await assertSetting(p,'masterVolume',initial.ui.masterVolume);
    await close(p);await settings(p,'audio');
    await p.locator('[data-slider-key=masterVolume]').fill('36');await settle(p);
    await assertSetting(p,'masterVolume',36);
    await close(p);
    const before=(await state(p)).ui;
    await failOnce(p);await click(p,'#btnHudMusic');
    await assertSetting(p,'music',before.music);
    assert.equal(await p.locator('#btnHudMusic').evaluate(e=>e.classList.contains('is-muted')),!before.music);
    await close(p);await click(p,'#btnHudMusic');await assertSetting(p,'music',!before.music);
    await p.reload();await p.waitForSelector('#btnContinue:enabled');await settle(p);
    await assertSetting(p,'music',!before.music);await assertSetting(p,'masterVolume',36);
    await p.close();
}
async function zoomTest(context) {
    const p=await boot(context);await settings(p,'display');
    for(const val of [125,125,100,125]){
        await click(p,`[data-seg-key=fontScale][data-seg-val="${val}"]`);
        await p.waitForTimeout(150);
        const s=await assertSetting(p,'fontScale',val);
        console.log('zoom',val,s.zoom);
        assert.equal(s.zoom,val/100,'CSS zoom must match confirmed scale, including same value');
    }
    await p.reload();await p.waitForSelector('#btnCampaign');await settle(p);
    assert.equal((await state(p)).zoom,1.25,'reload uses saved zoom');
    await settings(p,'display');await failOnce(p);
    await click(p,'[data-seg-key=fontScale][data-seg-val="100"]');
    const s=await assertSetting(p,'fontScale',125);
    assert.equal(s.zoom,1.25,'failed zoom must not change CSS');
    await p.close();
}
async function notificationTest(browser) {
    for(const enable of [false,true]){
        const context=await browser.newContext({offline:true,reducedMotion:'reduce',viewport:{width:1366,height:850}});
        try {
            const p=await boot(context);await settings(p);
            await click(p,'[data-setting=keepUnreadInStack]');
            if(!enable) await click(p,'[data-setting=keepUnreadInStack]');
            await assertSetting(p,'keepUnreadInStack',enable);await close(p);
            await p.reload();await p.waitForSelector('#btnCampaign');await settle(p);
            await assertSetting(p,'keepUnreadInStack',enable);
            await start(p);
            const n=await p.evaluate(()=>{
                const visible=document.querySelector('[data-notif-type=admit]');
                const n=gameState.notifications.find(n=>n.id===visible?.dataset.notifId&&n.noticeId>0&&n.patientId);
                return {id:n.id,noticeId:n.noticeId,patientId:n.patientId,unread:getUnreadNoticeCount()};
            });
            assert.ok(n.unread>0);
            await p.click(`[data-notif-id="${n.id}"]`);
            const after=await p.evaluate(n=>({read:gameState.readNoticeIds.has(n.noticeId),
                patient:gameState.selectedPatientId,count:getUnreadNoticeCount(),badge:Number(document.querySelector('#hudMsgboxBadge')?.textContent||0)}),n);
            assert.equal(after.patient,n.patientId,'jump still selects patient');
            assert.equal(after.read,!enable);
            assert.equal(after.count,n.unread-(enable?0:1));
            assert.equal(after.badge,after.count);
            await click(p,'#btnHudMsgbox');
            assert.equal(await p.evaluate(()=>getUnreadNoticeCount()),0,'opening message box explicitly marks all read');
        } finally{await context.close();}
    }
}
(async()=>{
    const browser=await chromium.launch();
    try {
        const mode=process.argv[2]||'all';
        for(const [name,test] of [['settings',preferenceTest],['queued',queuedTest],['stale',staleTest],['audio',audioTest],['zoom',zoomTest]]){
            if(mode!=='all'&&mode!==name)continue;
            const context=await browser.newContext({offline:true,reducedMotion:'reduce',viewport:{width:1366,height:850}});
            try{await test(context);console.log(name+' PASS');}finally{await context.close();}
        }
        if(mode==='all'||mode==='notice'){await notificationTest(browser);console.log('notice PASS');}
    } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
