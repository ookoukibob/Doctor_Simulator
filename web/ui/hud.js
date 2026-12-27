// Preserve transient view state across innerHTML replacement. Game/patient
// domain state remains in Rust/bridge; this only tracks local scroll and chart tab.
function captureHudUiState(root) {
    const find = id => root.querySelector('#' + id);
    const scroll = find('narrativeScroll');
    if (scroll) mobileUIState.lastScrollTop = scroll.scrollTop || 0;
    const history = find('patientHistory');
    const chart = find('patientHistoryBody');
    return {
        previousPatientId: history?.dataset.patientId,
        historyType: chart?.dataset.chartType,
        historyScrollTop: chart?.scrollTop || 0,
        queueScroll: ['examiningPatientList','referringPatientList'].map(id => [id,find(id)?.scrollTop || 0])
    };
}

function restoreHudQueueState(root, saved) {
    placeExamQueue();
    for (const [id, top] of saved.queueScroll) {
        const list = root.querySelector('#' + id);
        if (list) list.scrollTop = top;
    }
}

function restoreHudPatientState(root, p, saved) {
    const scrollEl = root.querySelector('#narrativeScroll');
    if (scrollEl && p && mobileUIState.lastRenderedPatientId === p.uid) {
        scrollEl.scrollTop = mobileUIState.lastScrollTop || 0;
    }
    if (p) {
        const chartBody = root.querySelector('#patientHistoryBody');
        const sameChart = saved.previousPatientId === p.uid;
        renderPatientChart(p, chartBody, sameChart ? saved.historyType : undefined);
        if (sameChart) chartBody.scrollTop = saved.historyScrollTop;
    }
}

function buildHudPresentation(view, state, p, compact, mobile, tutorialActive) {
    const drawerActive = Boolean(p && mobile.drawerOpen);
    // Measure the final drawer position before cutting the tutorial mask.
    const isFreshOpen = !tutorialActive && compact && drawerActive && !mobile.lastRenderedDrawerOpen;
    const isPatientSwitch = compact && drawerActive && mobile.lastRenderedDrawerOpen &&
        mobile.lastRenderedPatientId && mobile.lastRenderedPatientId !== p?.uid;
    const access = p && clinicalWorkflowView(p);
    const medication = p && medicationNavigation(p, access);
    const workflowGuidance = p && getPatientWorkflowGuidance(p, medication, access);
    const start = state.shiftType==='day' ? 480 : 1020;
    return {
        view,state,mobile,p,compact,drawerActive,isFreshOpen,isPatientSwitch,medication,
        queue:buildHudQueueModel(view,state.patients),
        narrativeHtml:renderPatientDetails(p,{medication,workflowGuidance,isFreshOpen,isPatientSwitch,now:view.now,access}),
        elapsed:Math.min(100,100*(view.now-start)/(view.end-start)),
        drawerStateClass:drawerActive ? (isFreshOpen ? 'drawer-entering' : 'drawer-open') : '',
        backdropStateClass:drawerActive && !isFreshOpen ? 'open' : '',
        dockHiddenInitial:compact && drawerActive && !isFreshOpen,
        shiftLabel:state.shiftType==='day'?'白班':'夜班', deptName:getDeptName(state.department)
    };
}

function renderGameHUD() {
    const container = document.getElementById('screenContainer');
    if (!container) return;
    const saved = captureHudUiState(container);
    const p = getSelectedPatient();
    if (!p) mobileUIState.drawerOpen = false;
    const model = buildHudPresentation(snapshot, gameState, p, isCompactViewport(), mobileUIState, tutorialState.active);
    if (model.compact && model.drawerActive) mobileUIState.moreMenuOpen = false;

    container.innerHTML = renderHudShell(model);
    restoreHudQueueState(container, saved);
    bindHudBedActions(container);
    restoreHudPatientState(container, p, saved);
    bindHudDrawerEvents(container, model);
    bindHudPatientActions(container, p, model.medication);
    bindHudSessionActions(container);

    mobileUIState.lastRenderedDrawerOpen = model.drawerActive;
    mobileUIState.lastRenderedPatientId = p ? p.uid : null;
    updateShiftRatingDisplay();
    renderNotifications();
    attachAbbrevTipListeners();
    renderActionFeedback(p);
    if (typeof audioEngine !== 'undefined' && typeof audioEngine.syncMusicState === 'function') {
        audioEngine.syncMusicState();
    }
}

function syncHudMusicButton() {
    const btn = document.getElementById('btnHudMusic');
    if (!btn) return;
    const on = Boolean(gameState.settings?.music);
    btn.classList.toggle('is-muted', !on);
    btn.title = on ? '静音背景音乐' : '开启 8-bit 背景音乐';
    btn.setAttribute('aria-label', on ? '静音背景音乐' : '开启背景音乐');
    btn.setAttribute('aria-pressed', on ? 'true' : 'false');
    btn.innerHTML = on
        ? '<svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 15V5l8-1.5V13"></path><circle cx="6" cy="15" r="2.2"></circle><circle cx="14" cy="13" r="2.2"></circle></svg>'
        : '<svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 15V5l8-1.5V13"></path><circle cx="6" cy="15" r="2.2"></circle><circle cx="14" cy="13" r="2.2"></circle><line x1="3" y1="3" x2="17" y2="17"></line></svg>';
}
