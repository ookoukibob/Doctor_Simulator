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
async function openClinicPage({browser, context, contextOptions={}, fixture, url=clinicUrl}={}) {
    if (!browser && !context) throw Error('browser or explicit shared context required');
    const ownsContext = !context;
    const ctx = context || await createClinicContext(browser,contextOptions);
    let page;
    try {
        page = await ctx.newPage();
        if (fixture) await fixture(page,ctx);
        await page.goto(url);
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
module.exports = {clinicUrl,launchClinicBrowser,createClinicContext,settleAction,clickAndSettle,openClinicPage};
