// Session intents and resume/reset presentation, without changing engine rules.
function resetPanels() {
    for (const id of notifDismissTimers.keys()) clearNotifDismissTimer(id);
    notifDismissingIds.clear();
    gameState.notifications = [];
    gameState.extractedNotifId = null;
    gameState.selectedPatientId = null;
    resetMobileUIState();
}

// A handoff is a saved destination, but never a live tutorial session.
function canResumeHandoff() {
    return snapshot.phase === 'handoff' && !snapshot.early &&
        (snapshot.mode === 'endless' || snapshot.level < snapshot.unlocked) &&
        gameState.caseDataLoaded && isDutyDepartmentOpen(snapshot.department);
}

function startShift({openTutorial = false} = {}) {
    // An older save may still have a department that is closed for new shifts.
    if (!isDutyDepartmentOpen(gameState.department)) gameState.department = DUTY_DEPARTMENT_LOCK;
    const adjacent = canResumeHandoff() && gameState.mode === snapshot.mode &&
        gameState.difficulty === snapshot.difficulty && gameState.shiftNumber === snapshot.level + 1;
    if (gameState.choosingNext && adjacent &&
        (snapshot.mode === 'endless' || gameState.department === snapshot.department)) {
        const advance = () => dispatch({kind:'next', department:gameState.department});
        if (gameState.department === snapshot.department) return advance();
        return showModal('换科接班', '换科后本班的手术与复评不会转入下一班。', [
            {label:'换科接班', action:advance},
            {label:'取消', cls:'btn-secondary', action:closeModal}
        ]);
    }
    const start = () => dispatch({
        kind:'start', mode: gameState.mode === 'endless' ? 'endless' : 'campaign', department:gameState.department,
        difficulty:gameState.difficulty, level:gameState.shiftNumber
    }, openTutorial);
    if (snapshot.phase === 'game' || canResumeHandoff()) {
        const warning = snapshot.phase === 'handoff'
            ? '开始新班次会放弃本次交班，未完成的手术与复评不会保留。'
            : '新班次将覆盖进行中的班次。';
        showModal('重新开始值班', warning, [
            {label:'开始新班次', action:start},
            {label:'取消', cls:'btn-secondary', action:closeModal}
        ]);
    } else start();
}

function canResumeActiveRun() {
    return snapshot.phase === 'game' && gameState.caseDataLoaded && isDutyDepartmentOpen(snapshot.department);
}

async function resumeActiveRun({openTutorial = false} = {}) {
    if (!canResumeActiveRun()) return;
    const label = (typeof currentLanguage === 'function' && currentLanguage() === 'en')
        ? 'Returning to the clinic…'
        : '正在返回诊室…';
    showLoadingOverlay(label, 28);
    // The menu can display a saved tutorial without modifying it. Only a
    // user's explicit choice to continue normally exits its tutorial mode.
    if (!openTutorial && snapshot.tutorial) {
        await setTutorial(false);
        if (snapshot.tutorial) return; // Conflict or storage failure: stay at menu.
    }
    const finish = () => {
        syncView(snapshot);
        gameState.screen = 'game';
        resetPanels();
        renderScreen();
        const log = Array.isArray(snapshot.notice_log) ? snapshot.notice_log : [];
        const latest = log.length ? log[log.length - 1].id : 0;
        gameState.lastNoticeId = latest;
        gameState.lastSeenNoticeId = latest;
        gameState.readNoticeIds.clear();
        publishNotices(log.slice(-3));
        if (typeof updateMsgboxBadge === 'function') updateMsgboxBadge();
        hideLoadingOverlay(false, 380);
        if (openTutorial) openTutorialOverlay();
    };
    if (typeof requestAnimationFrame === 'function') requestAnimationFrame(finish);
    else finish();
}
