// Regression for the reported case. Offline context uses a synthetic game save only.
'use strict';
const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const {pathToFileURL}=require('node:url');
const path=require('node:path');
const url=pathToFileURL(path.resolve(__dirname,'../index.html')).href;
const key='com.antares.clinic-in-session.web.demo-v1';
async function run(browser,width,height){
    const mobile=width<1024;
    const context=await browser.newContext({viewport:{width,height},isMobile:mobile,hasTouch:mobile,offline:true,reducedMotion:'reduce'});
    try {
        const page=await context.newPage();
        const click=s=>page.locator(s).first()[mobile?'tap':'click']();
        const settle=()=>page.evaluate(async()=>{await sequence;});
        const check=async expected=>{
            assert.equal(await page.locator('.narrative-meta .pill-info').innerText(),expected);
            assert.equal(await page.locator('[data-slot="wd-01"] .slot-label').textContent(),expected);
        };
        const resume=async()=>{
            await page.reload(); await click('#btnContinue'); await page.waitForSelector('#btnDoctor');
            await click('[data-slot="wd-01"]'); await page.waitForSelector('#btnReassessment');
        };
        await page.goto(url);
        for(const s of ['#btnCampaign','[data-diff=hard]','#btnDiffNext','[data-dept=psychiatry]','#btnDeptNext','#btnTutorialDecline','#btnStartShift'])await click(s);
        await page.waitForSelector('#btnDoctor'); await settle();
        const choice=await page.evaluate(key=>{
            const g=JSON.parse(localStorage.getItem(key)),i=snapshot.cases.findIndex(c=>c.id==='exp_psy_old_carpenter'),c=snapshot.cases[i];
            const p=g.patients.find(p=>p.status==='active');
            g.patients=[{...p,case:i,variant:0,slot:'wd-01',status:'active',admitted:true,needs_admission:true,critical:false,unstable:false,stabilized:true,countdown:0,progression:1e6,deterioration:1e6,
                diagnosis:c.correctDiagnosisId,correct:true,interviewed:true,physical:false,outcome:'improved',treatment_tier:'referral',settled_score:45,referral:c.carePlan.find(x=>x.correct).label,
                exams:c.exams.filter(e=>c.reassessment.requiredExamIds.includes(e.id)),pending_exams:[],surgery_until:0,ward_plan_due_at:0,reassessment_result:null}];
            g.next_arrival=0;g.tutorial=false;g.settings.hintsEnabled=false;localStorage.setItem(key,JSON.stringify(g));
            return c.reassessment.options.find(x=>x.points===10).id;
        },key);
        await resume();await check('首轮处置完成 · 待留观复评');
        await click('#btnReassessment');await click('#reassessForm input[value="'+choice+'"]');await click('#reassessConfirm');await settle();
        assert.equal(await page.evaluate(()=>snapshot.patients[0].reassessment_result.points),10);
        await check('已完成首轮处置');await resume();await check('已完成首轮处置');
        console.log(width+'x'+height+': drawer and bed label track reassessment before, after, and on reload.');
    }finally{await context.close();}
}
(async()=>{
    const browser=await chromium.launch({executablePath:process.env.CHROMIUM});
    try{for(const [w,h] of [[390,844],[1366,768]])await run(browser,w,h);}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
