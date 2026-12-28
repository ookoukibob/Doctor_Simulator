// Lightweight real Chromium adapter. Each caller owns its page/context; only
// explicit context reuse shares localStorage. No real player profile is used.
'use strict';
const { resolve } = require('node:path');
const { pathToFileURL } = require('node:url');
const { repoRoot, SAVE_KEY } = require('./wasm.cjs');
const clinicUrl = pathToFileURL(resolve(repoRoot,'index.html')).href;

function launchClinicBrowser(options={}) {
    // Lazy require permits the Node-only bridge/WASM tests without Chromium.
    const { chromium } = require('playwright');
    return chromium.launch({
        ...(process.env.CHROMIUM ? {executablePath:process.env.CHROMIUM} : {}),
        ...options,
    });
}
function createClinicContext(browser, options={}) {
    return browser.newContext({offline:true,reducedMotion:'reduce',...options});
}
function settleAction(page) {
    // Actual bridge action promise, not an arbitrary sleep.
    return page.evaluate(async()=>{await sequence;});
}
async function clickAndSettle(page, selector, options={}) {
    await page.click(selector,options);
    await settleAction(page);
}
// Actual startup announcement is dismissed only in tests that are not studying
// it. A storage/recovery error keeps priority and remains visible to the test.
async function dismissStartupAnnouncement(page) {
    await page.waitForFunction(() => typeof startupAnnouncementSeen !== 'undefined' &&
        (startupAnnouncementSeen || document.querySelector('#btnRetryLoad, .modal-panel:not(.modal-panel--announcement)')));
    if (!await page.locator('#announcementDone').isVisible()) return;
    await page.locator('#announcementDone').click();
    await page.locator('#announcementDone').waitFor({state:'detached'});
}
async function openClinicPage({browser, context, contextOptions={}, fixture, url=clinicUrl}={}) {
    if (!browser && !context) throw Error('browser or explicit shared context required');
    const ownsContext = !context;
    const ctx = context || await createClinicContext(browser,contextOptions);
    let page;
    try {
        page = await ctx.newPage();
        if (fixture) await fixture(page,ctx);
        await page.goto(url);
        await dismissStartupAnnouncement(page);
        await page.waitForSelector('#btnCampaign');
        await settleAction(page);
        return {
            page, context:ctx, settle:()=>settleAction(page),
            clickAndSettle:(selector,options)=>clickAndSettle(page,selector,options),
            actionAndWait:action=>page.evaluate(async value=>{await dispatch(value);await sequence;return snapshot;},action),
            readSave:()=>page.evaluate(key=>localStorage.getItem(key),SAVE_KEY),
            close:()=>ownsContext?ctx.close():page.close(),
        };
    } catch (error) {
        if (ownsContext) await ctx.close();
        else if (page) await page.close();
        throw error;
    }
}
module.exports = {dismissStartupAnnouncement,clinicUrl,launchClinicBrowser,createClinicContext,settleAction,clickAndSettle,openClinicPage};
