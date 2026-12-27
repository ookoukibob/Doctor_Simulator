// Session intents and resume/reset presentation, without changing engine rules.
function resetPanels() {
    for (const id of notifDismissTimers.keys()) clearNotifDismissTimer(id);
    notifDismissingIds.clear();
    gameState.notifications = [];
    gameState.extractedNotifId = null;
    gameState.selectedPatientId = null;
    resetMobileUIState();
}

function startShift({openTutorial = false} = {}) {
    // An older save may still have a department that is closed for new shifts.
    if (!isDutyDepartmentOpen(gameState.department)) gameState.department = DUTY_DEPARTMENT_LOCK;
    const adjacent = snapshot.phase === 'handoff' && gameState.mode === snapshot.mode &&
        gameState.difficulty === snapshot.difficulty && gameState.shiftNumber === snapshot.level + 1;
    if (gameState.choosingNext && adjacent &&
        (snapshot.mode === 'endless' || gameState.department === snapshot.department)) {
        return dispatch({kind:'next', department:gameState.department});
    }
    const start = () => dispatch({
        kind:'start', mode: gameState.mode === 'endless' ? 'endless' : 'campaign', department:gameState.department,
        difficulty:gameState.difficulty, level:gameState.shiftNumber
    }, openTutorial);
    if (snapshot.phase === 'game') {
        renderScreen();
        showModal('重新开始值班', '新班次将覆盖进行中的班次。', [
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
