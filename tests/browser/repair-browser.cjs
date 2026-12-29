const {dismissStartupAnnouncement} = require('../support/browser.cjs');
const {launchClinicBrowser,createClinicContext} = require('../support/browser.cjs');
const assert = require('node:assert/strict');
const path = require('node:path');
const root = path.resolve(__dirname, '../..');
const {execFileSync} = require('node:child_process');
// Use the actual local publication allow-set: the HTTPS test must not serve
// development files or arbitrary paths while layouts are moved into web/.
const allowedAssets = new Set(JSON.parse(execFileSync('python3',
    ['tools/published_assets.py','--json'], {cwd:root,encoding:'utf8'})).published);
const url = 'https://clinic.test/index.html';
const key = 'com.antares.clinic-in-session.web.demo-v1';

(async () => {
    const browser = await launchClinicBrowser();
    try {
        const context = await createClinicContext(browser,{offline:true, reducedMotion:'reduce'});
        // Give both tabs a real secure origin without leaving the machine,
        // starting a server or relying on browser-specific file: storage rules.
        await context.route('https://clinic.test/**', async route => {
            let name;
            try { name = decodeURIComponent(new URL(route.request().url()).pathname).slice(1); }
            catch (_) { return route.fulfill({status:404,body:''}); }
            if (!allowedAssets.has(name))
                return route.fulfill({status:404,body:''});
            return route.fulfill({path:path.join(root,name)});
        });
        async function open() {
            const tab = await context.newPage();
            tab.setDefaultTimeout(10000);
            await tab.goto(url);await dismissStartupAnnouncement(tab);
            await tab.waitForSelector('#btnCampaign');
            return tab;
        }
        const p = await open();
        const q = await open();
        for (const tab of [p,q]) assert.deepEqual(await tab.evaluate(() =>
            [location.origin,isSecureContext,!!navigator.locks]),['https://clinic.test',true,true]);
        const act = (tab, a) => tab.evaluate(a => window.__TAURI__.core.invoke('action',{a}), a);
        const save = () => p.evaluate(k => JSON.parse(localStorage.getItem(k)), key);
        const start = {kind:'start',mode:'campaign',difficulty:'normal',department:'psychiatry',level:1};
        const race = await Promise.allSettled([act(p,start), act(q,{...start,level:2,mode:'endless'})]);
        assert.equal(race.filter(x => x.status === 'fulfilled').length,1);
        assert.match(race.find(x => x.status === 'rejected').reason.message,/其他页面/);
        const loser = race[0].status === 'rejected' ? p : q;
        const rawSave = () => p.evaluate(k => localStorage.getItem(k), key);
        const won = await rawSave();
        assert.equal((await act(loser,{kind:'view'})).phase,'menu', 'loser must not commit its start');
        await loser.reload();await dismissStartupAnnouncement(loser);
        await loser.waitForSelector('#btnContinue:enabled');
        assert.equal(await rawSave(),won,'reload must not save');
        await act(loser,{kind:'settings',settings:{masterVolume:41}});
        const recovered=await save(), before=JSON.parse(won);
        assert.equal(recovered.now,before.now); assert.equal(recovered.mode,before.mode);
        assert.equal(recovered.settings.masterVolume,41,'reloaded loser may edit the winning state');
        await q.close();
        await p.reload();await dismissStartupAnnouncement(p);
        await p.waitForSelector('#btnCampaign');
        await act(p,start);
        const base = await save();
        const stale = await open();
        await act(p,{kind:'standby_until_event'});
        const newer = await save();
        assert(newer.now > base.now);
        await assert.rejects(act(stale,{kind:'physical',i:0}), /其他页面/);
        assert.deepEqual(await save(),newer);
        await stale.close();

        const noLock = await context.newPage();
        await noLock.addInitScript(() => Object.defineProperty(navigator,'locks',{value:undefined}));
        await noLock.goto(url);await dismissStartupAnnouncement(noLock);
        const raw = await rawSave();
        assert.equal((await act(noLock,{kind:'view'})).now,newer.now);
        await assert.rejects(act(noLock,{kind:'standby_until_event'}),/不支持安全的多标签页存档锁定/);
        assert.equal(await rawSave(),raw);
        await noLock.close();

        await p.evaluate(k => {
            const setItem = Storage.prototype.setItem;
            window.restoreStorage = () => { Storage.prototype.setItem = setItem; };
            Storage.prototype.setItem = function(key,value) {
                if (key === k) throw new DOMException('test quota','QuotaExceededError');
                return setItem.call(this,key,value);
            };
        }, key);
        const changeVolume={kind:'settings',settings:{masterVolume:32}};
        await assert.rejects(act(p,changeVolume),/无法保存/);
        assert.equal(await rawSave(),raw);
        const rolledBack=await act(p,{kind:'view'});
        assert.equal(rolledBack.now,newer.now);
        assert.equal(rolledBack.settings.masterVolume,newer.settings.masterVolume,'WASM state must roll back too');
        await p.evaluate(() => window.restoreStorage());
        await act(p,changeVolume);
        assert.equal((await save()).settings.masterVolume,32);
        const denied = await context.newPage();
        denied.setDefaultTimeout(4000);
        const disk = await save();
        await denied.addInitScript(() => {
            if (!sessionStorage.getItem('retry')) {
                sessionStorage.setItem('retry','1');
                Storage.prototype.getItem = () => { throw new DOMException('denied','SecurityError'); };
            }
        });
        await denied.goto(url);await dismissStartupAnnouncement(denied);
        await denied.waitForSelector('#btnRetryLoad, .modal-panel');
        assert.equal(await denied.locator('#appRoot #btnRetryLoad').count(),1);
        assert.deepEqual(await save(),disk);
        await denied.click('#btnRetryLoad');
        await denied.waitForSelector('#btnContinue:enabled');
        assert.deepEqual(await save(),disk);
        await denied.close();

        // Opening or reloading a tab with a persisted tutorial must be a true
        // read, not an implicit request to end the tutorial on somebody else.
        await act(p,{kind:'tutorial',enabled:true});
        const lessonSave=await rawSave();
        const readTutorialBoot=async tab=>{
            await tab.waitForSelector('#btnContinue:enabled');
            const state=await tab.evaluate(async()=>{
                await sequence;
                // A startup handler may have appended another action.
                await sequence;
                return {tutorial:snapshot.tutorial, locks:window.observedLocks, errors:window.actionErrors};
            });
            assert.deepEqual(state,{tutorial:true,locks:[],errors:[]});
            assert.equal(await tab.locator('#modalBackdrop').count(),0);
            assert.equal(await rawSave(),lessonSave,'view/reload writes zero bytes');
        };
        async function tutorialTab(withoutLocks) {
            const tab=await context.newPage();
            await tab.addInitScript(noLocks=>{
                window.observedLocks=[]; window.actionErrors=[];
                const originalError=console.error.bind(console);
                console.error=(...args)=>{
                    window.actionErrors.push(args.map(String).join(' '));
                    originalError(...args);
                };
                if (noLocks) Object.defineProperty(navigator,'locks',{value:undefined});
                else {
                    const request=navigator.locks.request.bind(navigator.locks);
                    navigator.locks.request=(name,...args)=>{
                        window.observedLocks.push(name);
                        return request(name,...args);
                    };
                }
            },withoutLocks);
            tab.setDefaultTimeout(10000);
            await tab.goto(url);await dismissStartupAnnouncement(tab);
            await readTutorialBoot(tab);
            return tab;
        }
        const lessonTab=await tutorialTab(false);
        await lessonTab.reload();await dismissStartupAnnouncement(lessonTab);
        await readTutorialBoot(lessonTab);
        const lessonReadOnly=await tutorialTab(true);
        assert.equal((await act(lessonReadOnly,{kind:'view'})).tutorial,true);
        assert.equal(await rawSave(),lessonSave);
        await lessonReadOnly.close();
        // The explicit Continue button may leave the unfinished tutorial.
        await lessonTab.click('#btnContinue');
        await lessonTab.waitForSelector('#btnDoctor');
        assert.equal((await save()).tutorial,false);
        assert.deepEqual(await lessonTab.evaluate(()=>window.observedLocks),['clinic-save']);
        assert.deepEqual(await lessonTab.evaluate(()=>window.actionErrors),[]);
        await lessonTab.close();
        await p.reload();await dismissStartupAnnouncement(p);
        await p.waitForSelector('#btnContinue:enabled');

        const load = async game => {
            await p.evaluate(([k,v]) => localStorage.setItem(k,JSON.stringify(v)),[key,game]);
            await p.reload();await dismissStartupAnnouncement(p);
            await p.click('#btnContinue');
            await p.waitForSelector('#btnDoctor');
        };
        const click = async selector => {
            await p.click(selector);
            await p.evaluate(async () => { await sequence; });
        };
        const cases = (await act(p,{kind:'view'})).cases;
        await p.evaluate(([k,v]) => localStorage.setItem(k,JSON.stringify(v)),
            [key,{...base,settings:{...base.settings,language:'en'}}]);
        await p.reload();await dismissStartupAnnouncement(p);
        await click('#btnCampaign');
        assert.equal(await p.locator('#btnDiffNext').innerText(),'Next');
        assert.match(await p.evaluate(() => t('settings.languageNote')), /partial/i);
        const scoring = await p.evaluate(() => {
            gameState.department = 'cardiology';
            gameState.mode = 'endless';
            return buildTutorialScoringHtml();
        });
        assert.match(scoring,/查体\s*10/);
        assert.match(scoring,/无尽累计死亡\s*≥\s*3/);
        const wardIndex = cases.findIndex(c => c.wardPlan);
        await load({...base,patients:[{...base.patients[0],case:wardIndex,
            diagnosis:cases[wardIndex].correctDiagnosisId,correct:true}]});
        await p.evaluate(() => openWardPlanModal(gameState.patients[0]));
        assert.match(await p.locator('#wardPlanForm').innerText(),/可组合不同治疗目标.*互斥组合不可提交/);
        // A completed ward episode stays settled when its diagnosis is reopened.
        const wardCase=cases[wardIndex], correct=wardCase.correctDiagnosisId;
        await load({...base,next_arrival:0,patients:[{...base.patients[0],case:wardIndex,
            diagnosis:correct,correct:true,diag_rewarded:true,status:'active',slot:'wd-01',admitted:true,
            outcome:'improved',stabilized:true,unstable:false,treated_wrong_dx:false,settled_score:45,
            ward_plan_result:{medication:35,care:10},ward_plan_due_at:0}]});
        const settled=await act(p,{kind:'view'});
        await act(p,{kind:'diagnosis',i:0,choices:[correct]});
        const reconfirmed=await act(p,{kind:'view'});
        assert.equal(reconfirmed.options[0].wardPlan.complete,true);
        assert.equal(reconfirmed.coins,settled.coins,'repeat diagnosis does not earn a cash reward');
        assert.deepEqual(reconfirmed.streaks,settled.streaks);
        const settledBytes=await rawSave();
        await assert.rejects(act(p,{kind:'ward_plan',i:0,choices:[wardCase.wardPlan.options[0].id]}),/已完成留观处置/);
        assert.equal(await rawSave(),settledBytes,'completed treatment cannot score twice');
        await p.reload();await dismissStartupAnnouncement(p);
        await click('#btnCampaign');
        await click('#btnDiffNext');
        await p.focus('[data-dept="psychiatry"]');
        await p.keyboard.press('ArrowRight');
        const focused = await p.evaluate(() => document.activeElement.dataset.dept);
        assert.notEqual(focused,'psychiatry');
        await p.keyboard.press('Enter');
        assert.equal(await p.evaluate(() => gameState.department),focused);
        const patient = base.patients[0];
        const beds = Array.from({length:6},(_,i) => ({
            ...patient,slot:'wd-0'+(i+1),ward_plan_due_at:i===0 ? 530 : 0,
            surgery_until:i===1 ? 540 : 0
        }));
        await load({...base,patients:[patient,...beds]});
        await click('[data-slot="op-01"]');
        await click('#btnTransfer');
        await p.getByRole('button',{name:'加急腾床'}).click();
        assert.equal(await p.locator('[data-urgent-discharge-uid]').count(),4);
        await load({...base,patients:[beds[2]]});
        await click('[data-slot="wd-03"]');
        await click('#btnTransfer');
        assert.equal(await p.getByRole('button',{name:'申请转科'}).count(),1);
        assert.equal(await p.locator('[data-modal-action="收治入院"],[data-modal-action="加急腾床"]').count(),0);
        await click('[data-modal-action="取消"]');
        assert.equal(await p.locator('#modalBackdrop').count(),0);
        await load({...base,settings:{...base.settings,hintsEnabled:false}});
        await click('[data-slot="op-01"]');
        for (const expected of [1,0]) {
            await click('#btnHudSettings');
            await click('[data-settings-tab=general]');
            await click('[data-setting=hintsEnabled]');
            await click('#settingsClose');
            await click('#btnDiag');
            assert.equal(await p.locator('.diag-option.hint-highlight').count(),expected);
            assert.equal(await p.evaluate(() => snapshot.used_hints),true);
            assert.equal(await p.evaluate(() => snapshot.score),(await save()).score);
            await click('#diagClose');
        }
        const idx = cases.findIndex(c => c.id === 'exp_psy_old_ledger');
        const seed = {...base,next_arrival:0,now:1019,patients:[{
            ...base.patients[0],case:idx,slot:'wd-01',admitted:true,correct:true,
            diagnosis:cases[idx].correctDiagnosisId,stabilized:true,outcome:'improved',
            treatment_tier:'referral',settled_score:45,name:'交接实验'
        }]};
        for (const route of ['campaign','manual','endless','switch']) {
            await load({...seed,mode:route === 'endless' ? 'endless' : 'campaign'});
            await click('#btnWait');
            assert.equal((await save()).phase,'handoff');
            await click('#btnNextAction');
            if (route === 'manual') await click('[data-stage="1"]');
            if (route === 'switch') {
                await click('#btnBriefBack');
                await click('[data-dept="cardiology"]');
            }
            if (route === 'switch' || route === 'endless') await click('#btnDeptNext');
            await click('#btnStartShift');
            if (route === 'manual' || route === 'switch') {
                assert.equal((await save()).phase,'handoff');
                await click('[data-modal-action="开始新班次"]');
            }
            await p.waitForSelector('#btnDoctor');
            const next = await save();
            assert.equal(next.level,route === 'manual' ? 1 : 2);
            assert.equal(next.department,route === 'switch' ? 'cardiology' : 'psychiatry');
            assert.equal(next.patients.filter(x => x.carried).length,
                ['campaign','endless'].includes(route) ? 1 : 0,route);
        }
        console.log('Handoff, manual selection and department changes passed');
        console.log('Concurrent and stale saves protected');
    } finally {
        await browser.close();
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
