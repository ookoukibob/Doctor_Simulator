const {dismissStartupAnnouncement} = require('../support/browser.cjs');
// Fixed-RNG real file:// browser trace for runtime/state boundary refactors.
// Byte identities are emitted for before/after comparison on the exact same
// engine.js. Functional assertions remain useful after intentional engine changes.
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const {pathToFileURL} = require('node:url');
const path = require('node:path');
const {chromium} = require('playwright');

const key = 'com.antares.clinic-in-session.web.demo-v1';
const url = pathToFileURL(path.join(__dirname, '../..', 'index.html')).href;
const trace = [];
const hash = text => createHash('sha256').update(text).digest('hex');
async function settle(page) { await page.evaluate(async () => { await sequence; await sequence; }); }
async function click(page, selector) { await page.click(selector); await settle(page); }
async function mark(page, step) {
    const sample = await page.evaluate(k => {
        const raw = localStorage.getItem(k);
        const game = {
            screen:gameState.screen, mode:gameState.mode, department:gameState.department,
            shiftNumber:gameState.shiftNumber, selectedPatientId:gameState.selectedPatientId,
            patients:gameState.patients, score:gameState.score, settings:gameState.settings,
            usedHintsThisShift:gameState.usedHintsThisShift,
            lastNoticeId:gameState.lastNoticeId, lastSeenNoticeId:gameState.lastSeenNoticeId,
            readNoticeIds:[...gameState.readNoticeIds],
        };
        return {raw, snapshot:JSON.stringify(snapshot), game:JSON.stringify(game),
            phase:snapshot.phase, time:snapshot.now, score:snapshot.score, hints:snapshot.settings.hintsEnabled,
            used:snapshot.used_hints, uiHints:gameState.settings.hintsEnabled,
            stored:raw === null?null:JSON.parse(raw).settings.hintsEnabled};
    }, key);
    const {raw, snapshot, game, ...facts}=sample;
    trace.push({step,...facts,rawHash:raw===null?null:hash(raw),snapshotHash:hash(snapshot),projectionHash:hash(game)});
    assert.equal(facts.hints,facts.uiHints);
    if(raw!==null) assert.equal(facts.hints,facts.stored);
    return trace.at(-1);
}

(async () => {
    const browser=await chromium.launch({executablePath:process.env.CHROMIUM});
    try {
        const context=await browser.newContext({offline:true,reducedMotion:'reduce',viewport:{width:1366,height:850}});
        await context.addInitScript(()=>{
            let rng=0x13579bdf;
            crypto.getRandomValues = array => {
                for(let i=0;i<array.length;i++) {
                    rng ^= rng<<13; rng ^= rng>>>17; rng ^= rng<<5;
                    array[i]=rng>>>0;
                }
                return array;
            };
        });
        const p=await context.newPage();
        p.setDefaultTimeout(12000);
        await p.goto(url);await dismissStartupAnnouncement(p);await p.waitForSelector('#btnCampaign');await settle(p);
        assert.equal((await mark(p,'initial-view')).rawHash,null);
        await p.evaluate(async()=>await dispatch({kind:'start',mode:'campaign',difficulty:'normal',department:'psychiatry',level:1}));
        await p.waitForSelector('#btnWait');await settle(p);
        await click(p,'[data-slot="op-01"]');
        const initial=await mark(p,'start-selected');
        assert.equal(initial.phase,'game');
        assert.equal(initial.hints,true);assert.equal(initial.used,true);
        await click(p,'#btnHudSettings');await click(p,'[data-settings-tab=general]');
        await click(p,'[data-setting=hintsEnabled]');
        const hint=await mark(p,'confirmed-hint');assert.equal(hint.hints,false);assert.equal(hint.used,true);
        await p.evaluate(k=>{
            const write=Storage.prototype.setItem;
            Storage.prototype.setItem=function(name,value){
                if(name===k){Storage.prototype.setItem=write;throw new DOMException('quota','QuotaExceededError');}
                return write.call(this,name,value);
            };
        },key);
        await click(p,'[data-setting=hintsEnabled]');
        const refused=await mark(p,'rejected-hint');
        assert.equal(refused.hints,false);assert.equal(refused.rawHash,hint.rawHash);
        assert.equal(refused.snapshotHash,hint.snapshotHash);
        assert.match(await p.locator('.modal-panel').innerText(),/无法保存/);
        await click(p,'#modalClose');
        await click(p,'[data-slot="op-01"]');
        await click(p,'#btnWait');
        const waited=await mark(p,'legal-event-wait');assert.ok(waited.time>hint.time);
        await p.reload();await dismissStartupAnnouncement(p);await p.waitForSelector('#btnContinue:enabled');await settle(p);
        const reloaded=await mark(p,'reload-readonly');assert.equal(reloaded.rawHash,waited.rawHash);
        await click(p,'#btnContinue');await p.waitForSelector('#btnWait');
        const resumed=await mark(p,'resume-readonly');assert.equal(resumed.rawHash,reloaded.rawHash);
        await context.close();
    } finally {await browser.close();}
    console.log(JSON.stringify(trace,null,2));
})().catch(error=>{console.error(error);process.exitCode=1;});
