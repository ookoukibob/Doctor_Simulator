// Actual offline browser/WASM, separate contexts unless deliberately shared.
'use strict';
const assert = require('node:assert/strict');
const { launchClinicBrowser, openClinicPage } = require('../support/browser.cjs');

(async()=>{
    const browser = await launchClinicBrowser();
    try {
        const a = await openClinicPage({browser});
        const b = await openClinicPage({browser});
        try {
            assert.notEqual(a.context,b.context);
            const before = await b.readSave();
            const aBefore = await a.readSave();
            await a.clickAndSettle('#btnCampaign');
            await a.clickAndSettle('[data-diff=normal]');
            await a.clickAndSettle('#btnDiffNext');
            await a.clickAndSettle('[data-dept=psychiatry]');
            await a.clickAndSettle('#btnDeptNext');
            await a.clickAndSettle('#btnTutorialDecline');
            await a.clickAndSettle('#btnStartShift');
            await a.page.waitForSelector('#btnWait');
            assert.equal((await a.page.evaluate(()=>snapshot)).phase,'game');
            assert.notEqual(await a.readSave(),aBefore);
            assert.equal(await b.readSave(),before);
            assert.equal(await b.page.evaluate(()=>snapshot.phase),'menu');
            // Explicit reuse is possible, but cleanup only closes its own page.
            const shared = await openClinicPage({context:a.context});
            assert.equal(shared.context,a.context);
            assert.equal(await shared.readSave(),await a.readSave());
            await shared.close();
            assert.equal(a.page.isClosed(),false);
        } finally {
            await a.close(); await b.close();
        }
    } finally { await browser.close(); }
    console.log('Browser harness: offline isolated contexts, explicit sharing, action settling passed');
})().catch(error=>{console.error(error);process.exitCode=1});
