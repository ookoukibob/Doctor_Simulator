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
    resetIdleActionHint();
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


// An idle nudge is presentation-only: never click a button, reveal a choice,
// advance game time or submit a command. Keep one cancellable timeout for both
// the six-second interval and the short pulse.
const IDLE_HINT_DELAY = 6000;
const IDLE_HINT_PULSE = 900;
const idleActionHint = {installed:false, timer:null, target:null};

function idleRequirementAction(p, requirements, access) {
    if (requirements.has(REQUIREMENT_CODE.diagnosis) || requirements.has(REQUIREMENT_CODE.correctDiagnosis))
        return p.carried ? null : 'btnDiag';
    if (requirements.has(REQUIREMENT_CODE.interview)) return 'btnInterview';
    if (requirements.has(REQUIREMENT_CODE.admission)) return 'btnTransfer';
    if (requirements.has(REQUIREMENT_CODE.initialMonitoring) && access.canOrderDevice) return 'btnDevice';
    if ([REQUIREMENT_CODE.reassessmentExam, REQUIREMENT_CODE.wardRenalReport,
        REQUIREMENT_CODE.wardAbgReport, REQUIREMENT_CODE.wardOtherReport].some(code => requirements.has(code)))
        return 'btnExam';
    return null;
}

function idlePatientReady(p, access = clinicalWorkflowView(p)) {
    return Boolean(p && !access.actionLocked &&
        (!clinicalActionBlock(p, 'physical') || !clinicalActionBlock(p, 'discharge')) &&
        !p.pending_exams?.length &&
        !p.exam_returning && !p.referral_returning && !p.options.exam.some(e => Number.isFinite(e.dueAt)));
}

function nextIdleClinicalAction(p, access = clinicalWorkflowView(p)) {
    if (!idlePatientReady(p, access)) return null;
    const opts = p.options || {};
    const navigation = medicationNavigation(p, access);
    const guidance = getPatientWorkflowGuidance(p, navigation, access);
    const consult = clinicalConsultView(p, gameState.department, access);
    const inWard = p.slotKey?.startsWith('wd-');
    const completed = access.completed || p.outcome === 'improved';
    const treatmentAction = () => {
        if (access.wardMedication) {
            if (access.wardRequirements.pending)
                return idleRequirementAction(p, access.wardRequirements, access);
            return access.canSubmitWard ? 'btnWardPlan' : null;
        }
        if (navigation.actionId === 'btnCareJump') {
            if (access.careRequirements.pending) return idleRequirementAction(p, access.careRequirements, access);
            if (access.careDeadlineRisk) return null;
            return access.canOpenCare ? navigation.actionId : null;
        }
        return navigation.actionId || null;
    };
    // In a critical episode, the available stabilization stage precedes
    // routine workup. These are module names, not the answers inside them.
    if (p.critical && !p.stabilized && !completed) {
        if (access.canOrderDevice && !p.devicesConfirmed && opts.device?.some(d => d.hint))
            return 'btnDevice';
        if (!p.carried && p.diagnosisCorrect !== true) return 'btnDiag';
        if (consult.allowed) return 'btnConsult';
        const action = treatmentAction();
        if (action) return action;
    }
    if (!p.hasSeenPhysicalExam) return 'btnPhysicalExam';
    if (guidance.steps.find(s => s.key === 'exam' && !s.done)) return 'btnExam';
    if (!p.carried && p.diagnosisCorrect !== true) return 'btnDiag';
    if (consult.allowed) return 'btnConsult';
    if (!completed) return treatmentAction();
    if (!p.surgeryResolved && surgeryPresentation(p).hasSurgicalIndication) {
        const surgery = clinicalSurgeryView(p, access);
        return surgery.allowed ? 'btnSurgery' : surgery.reason === 'needs_admission' ? 'btnTransfer' : null;
    }
    if (opts.reassessment && !opts.reassessment.fallback && !p.reassessment_result) {
        if (access.reassessmentRequirements.pending)
            return idleRequirementAction(p, access.reassessmentRequirements, access);
        return access.canSubmitReassessment ? 'btnReassessment' : null;
    }
    if (p.needsAdmission && !inWard) return 'btnTransfer';
    return inWard ? 'btnDischarge' : 'btnFinishDiagnosis';
}

function idleButtonUsable(button) {
    if (!button || button.disabled || button.dataset.softDisabled === 'true' ||
        button.getAttribute('aria-disabled') === 'true' ||
        (button.checkVisibility && !button.checkVisibility({visibilityProperty:true,opacityProperty:true}))) return false;
    const rect = button.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0 || rect.bottom <= 0 || rect.top >= window.innerHeight ||
        rect.right <= 0 || rect.left >= window.innerWidth) return false;
    // Hidden behind a scrolled drawer/record or overlay is not a usable hint.
    const x = Math.max(0, Math.min(window.innerWidth - 1, (rect.left + rect.right) / 2));
    const y = Math.max(0, Math.min(window.innerHeight - 1, (rect.top + rect.bottom) / 2));
    const hit = document.elementFromPoint(x, y);
    return Boolean(hit && button.contains(hit));
}

function idleBedTarget() {
    // The actual rendered bed order is authoritative for navigation. Never
    // select empty beds, history cards or a patient waiting for an event.
    const candidates = [...document.querySelectorAll('button.slot-cell:not(.empty-slot)')].map(button => ({
        button, patient:getPatientBySlot(button.dataset.slot)
    })).filter(({button, patient}) => idlePatientReady(patient) && idleButtonUsable(button));
    return (candidates.find(({patient}) => patient.critical && !patient.stabilized) || candidates[0])?.button || null;
}

function idleHintTarget() {
    if (!idleActionHint.installed || gameState.screen !== 'game' || snapshot?.phase !== 'game' ||
        !gameState.settings?.hintsEnabled || busy || document.hidden || tutorialState.active ||
        snapshot?.tutorial || document.querySelector('.modal-backdrop,.abbrev-popover,.screen-exiting,#loadingOverlay.is-active,#loadingOverlay.is-fading') ||
        mobileUIState.moreMenuOpen) return null;
    const p = getSelectedPatient();
    if (!idlePatientReady(p) || (isCompactViewport() && !mobileUIState.drawerOpen)) return idleBedTarget();
    const id = nextIdleClinicalAction(p);
    if (id && clinicalButtonBlock(p, id)) return null;
    const button = id && document.getElementById(id);
    return idleButtonUsable(button) ? button : null;
}

function clearIdleActionHint() {
    if (idleActionHint.timer !== null) clearTimeout(idleActionHint.timer);
    idleActionHint.timer = null;
    idleActionHint.target?.classList.remove('idle-action-nudge');
    idleActionHint.target = null;
}

function pulseIdleActionHint() {
    idleActionHint.timer = null;
    const button = idleHintTarget();
    if (!button) return;
    idleActionHint.target = button;
    button.classList.add('idle-action-nudge');
    idleActionHint.timer = setTimeout(() => {
        idleActionHint.timer = null;
        idleActionHint.target?.classList.remove('idle-action-nudge');
        idleActionHint.target = null;
        if (idleHintTarget()) idleActionHint.timer = setTimeout(pulseIdleActionHint, IDLE_HINT_DELAY - IDLE_HINT_PULSE);
    }, IDLE_HINT_PULSE);
}

function resetIdleActionHint() {
    if (!idleActionHint.installed) return;
    clearIdleActionHint();
    // Arm only for a real, usable clinical context. The target is recomputed
    // at expiry (e.g. affected by drawer animation), never captured in a timer.
    if (gameState.screen === 'game' && snapshot?.phase === 'game' &&
        gameState.settings?.hintsEnabled && !document.hidden && !tutorialState.active &&
        !snapshot?.tutorial && !busy && !document.querySelector('.modal-backdrop,.abbrev-popover') &&
        gameState.patients.some(p => p.status === 'active'))
        idleActionHint.timer = setTimeout(pulseIdleActionHint, IDLE_HINT_DELAY);
}

function installIdleActionHints() {
    if (idleActionHint.installed) return;
    idleActionHint.installed = true;
    // Capture rather than replacing any of the existing input handlers. Both
    // pointer and keyboard interaction cancel the visual immediately.
    for (const event of ['pointerdown','pointermove','keydown','click','wheel','touchstart','input','scroll'])
        document.addEventListener(event, resetIdleActionHint, {capture:true,passive:true});
    document.addEventListener('visibilitychange', resetIdleActionHint);
    window.addEventListener('pagehide', clearIdleActionHint);
    window.addEventListener('pageshow', resetIdleActionHint);
    window.addEventListener('resize', resetIdleActionHint);
}
