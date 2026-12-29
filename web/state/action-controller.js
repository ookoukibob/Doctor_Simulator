// One serialized action and acknowledgement lifecycle for the UI.
function publishNotices(entries, action = {}) {
    // Inspect the whole bounded batch before trimming the visual stack.
    // The last six alone can omit a death/critical warning at its beginning.
    const list = Array.isArray(entries) ? entries : [];
    const priority = { return_urgent: 4, surgery_warn: 3, change: 2, finish_diag: 2, lab: 1, surgery_sched: 1, admit: 1, followup: 1, system: 0 };
    let soundType = null;
    let soundPriority = -1;
    const considerSound = (type,text) => {
        const urgency = noticeUrgency(type,text);
        const rank = urgency > 1 ? 4 + urgency : (priority[type] ?? 0);
        if (rank >= soundPriority) {
            soundPriority = rank;
            soundType = urgency > 1 ? 'return_urgent' : type;
        }
    };
    let dischargeNoticeId = null;
    for (const entry of list) {
        if (typeof entry === 'string') {
            pushNotification('system', null, '', entry, null, { silent: true, deferRender: true });
            considerSound('system',entry);
            continue;
        }
        const uid = entry.patient != null ? String(entry.patient) : null;
        if (action.kind === 'discharge' && uid === String(action.i) && entry.kind === 'followup') {
            dischargeNoticeId = entry.id;
            continue;
        }
        const type = entry.kind || 'system';
        pushNotification(type, uid, entry.slot || '', entry.text || '', null, {
            noticeId: entry.id,
            timeAt: entry.at,
            silent: true,
            deferRender: true
        });
        considerSound(type,entry.text);
    }
    if (action.kind === 'discharge') {
        const p = gameState.patients[action.i];
        const report = p.report;
        if (report?.totalScore != null) {
            pushNotification('finish_diag', p.uid, '', '查看诊疗完整性', {report}, { noticeId: dischargeNoticeId, silent: true, deferRender: true });
            if (soundPriority < 5) soundType = 'finish_diag';
        } else {
            const receipt = report?.receipt;
            pushNotification('followup', p.uid, '已出院', receipt ? receiptSummary(receipt) : '已办理出院', {receipt}, { noticeId: dischargeNoticeId, silent: true, deferRender: true });
            if (soundPriority < 5) soundType = 'followup';
        }
    }
    if (list.length || action.kind === 'discharge') {
        renderNotifications();
        if (soundType && soundType !== 'system') audioEngine.notification(soundType);
    }
    if (typeof updateMsgboxBadge === 'function') updateMsgboxBadge();
}

// 通知只保存最近一段，匹配前后快照的重叠部分以免达到上限后漏掉新消息。
function newNotices(before, after) {
    let length = Math.min(before.length, after.length);
    while (length && !before.slice(-length).every((s, i) => s === after[i])) length--;
    return after.slice(length);
}

function clinical(p, kind, choices = []) {
    dispatch({kind, i:Number(p.uid), choices});
}

const loadingState = {
    shownAt: Date.now(),
    hideTimer: null,
    fadeTimer: null
};
function setLoadingProgress(percent, text) {
    const pct = Math.max(0, Math.min(100, Math.round(Number(percent) || 0)));
    const fill = document.getElementById('loadingFill');
    const pctEl = document.getElementById('loadingPct');
    const textEl = document.getElementById('loadingText');
    const brandEl = document.getElementById('loadingBrandTitle');
    if (fill) fill.style.transform = `scaleX(${pct / 100})`;
    if (pctEl) pctEl.textContent = `${pct}%`;
    if (text != null && textEl) textEl.textContent = text;
    if (brandEl && typeof t === 'function') brandEl.textContent = t('app.title');
}
function showLoadingOverlay(text, percent = 18) {
    const el = document.getElementById('loadingOverlay');
    if (!el) return;
    if (loadingState.hideTimer) { clearTimeout(loadingState.hideTimer); loadingState.hideTimer = null; }
    if (loadingState.fadeTimer) { clearTimeout(loadingState.fadeTimer); loadingState.fadeTimer = null; }
    loadingState.shownAt = Date.now();
    setLoadingProgress(percent, text);
    el.classList.remove('is-fading');
    el.classList.add('is-active');
}
function hideLoadingOverlay(immediate = false, minDurationMs = 300) {
    const el = document.getElementById('loadingOverlay');
    if (!el || (!el.classList.contains('is-active') && !el.classList.contains('is-fading'))) return;
    if (loadingState.hideTimer) { clearTimeout(loadingState.hideTimer); loadingState.hideTimer = null; }
    if (loadingState.fadeTimer) { clearTimeout(loadingState.fadeTimer); loadingState.fadeTimer = null; }
    const reduced = immediate || (typeof prefersReducedMotion === 'function' && prefersReducedMotion());
    const readyText = (typeof currentLanguage === 'function' && currentLanguage() === 'en') ? 'Ready' : '准备就绪';
    setLoadingProgress(100, readyText);
    if (reduced) {
        el.classList.remove('is-active', 'is-fading');
        return;
    }
    const elapsed = Date.now() - loadingState.shownAt;
    const wait = Math.max(0, minDurationMs - elapsed);
    loadingState.hideTimer = setTimeout(() => {
        loadingState.hideTimer = null;
        el.classList.remove('is-active');
        el.classList.add('is-fading');
        loadingState.fadeTimer = setTimeout(() => {
            loadingState.fadeTimer = null;
            el.classList.remove('is-fading');
        }, 230);
    }, wait);
}

let sequence = Promise.resolve();
let busy = false;
function dispatch(action, openTutorial = false) {
    const preference = ['settings','tutorial'].includes(action.kind);
    if (!preference && busy) return;
    if (!preference) busy = true;
    if (typeof resetIdleActionHint === 'function') resetIdleActionHint();
    const enteringShift = ['start','next','retry'].includes(action.kind);
    if (enteringShift) {
        const isEn = typeof currentLanguage === 'function' && currentLanguage() === 'en';
        showLoadingOverlay(isEn ? 'Heading to the clinic…' : '正在前往诊室…', 20);
    } else if (action.kind === 'view') {
        setLoadingProgress(55, '正在读取存档与病例库…');
    }
    // 设置可能连续提交，串行调用避免较早的返回值覆盖后一次修改。
    sequence = sequence.then(async () => {
        const view = await window.__TAURI__.core.invoke('action', {a:action});
        if (action.kind === 'ack_naiwa_unlock') {
            Object.assign(snapshot, view);
            return;
        }
        if (preference) {
            if (action.kind === 'settings') {
                applyConfirmedSettings(view, action);
            } else {
                snapshot = view;
                if (gameState.screen === 'game') {
                    syncView(view);
                    renderHUD();
                }
            }
            return;
        }
        if (enteringShift) {
            gameState.choosingNext = false;
            setLoadingProgress(78);
        }
        else if (action.kind === 'view') setLoadingProgress(85);
        const previous = snapshot;
        const starting = ['start','reset','view','next','retry'].includes(action.kind);
        const stayInClinic = !starting && gameState.screen === 'game' && view.phase === 'game';
        const returnFocus = stayInClinic ? captureAcknowledgementFocus() : null;
        if (starting) {
            resetPanels();
            gameState.lastNoticeId = 0;
            gameState.lastSeenNoticeId = 0;
            gameState.readNoticeIds.clear();
        }
        const log = Array.isArray(view.notice_log) ? view.notice_log : [];
        const incoming = starting ? log : log.filter(entry => entry.id > gameState.lastNoticeId);
        if (log.length) gameState.lastNoticeId = log[log.length - 1].id;
        syncView(view);
        if (action.kind === 'view' && typeof queueStartupAnnouncement === 'function') queueStartupAnnouncement();
        if (action.kind === 'reset' && typeof naiWaUnlockSoundPlayed !== 'undefined') naiWaUnlockSoundPlayed = false;
        if (typeof naiWaSfx !== 'undefined') naiWaSfx.committed(view, action);
        collectFeedback(previous, view, starting);
        if (action.kind === 'view' || action.kind === 'reset') {
            loadPreferences();
            if (action.kind === 'reset' && document.fullscreenElement) applyWindowSettings();
            gameState.screen = 'menu';
        } else {
            gameState.screen = view.phase === 'fail' ? 'campaign_fail' : view.phase;
        }
        closeModal(!stayInClinic);
        renderScreen();
        if (gameState.screen === 'game') {
            publishNotices(incoming, action);
            if (action.kind === 'upgrade' && !tutorialState.active) openSkillsModal(action.skill);
            if (action.kind === 'insight') document.querySelector('.patient-record')?.scrollIntoView({block:'nearest'});
            if (view.stats.wrong_diagnoses > previous.stats.wrong_diagnoses ||
                view.stats.wrong_treatments > previous.stats.wrong_treatments) audioEngine.triggerErrorMusic();
            if (openTutorial) openTutorialOverlay();
            tutorialActionComplete(action, previous);
            // A fresh screen has replaced the old launch node. Restore only
            // if no new screen/modal code has deliberately positioned focus.
            if (stayInClinic && document.activeElement === document.body && !document.querySelector('.modal-panel')) {
                restoreFocusAnchor(returnFocus);
            }
        }
        if (action.kind === 'view') {
            hideLoadingOverlay(false, 280);
            if (view.restoreWarning) {
                showModal('存档提示', escapeHtml(view.restoreWarning), [
                    {label:'知道了', action:closeModal}
                ]);
            }
        } else if (enteringShift) hideLoadingOverlay(false, 420);
    }).catch(error => {
        hideLoadingOverlay(true);
        console.error(error);
        if (!snapshot) {
            // No trusted state exists yet. Retry from disk, never initialize
            // an empty writable game over an unreadable save.
            document.getElementById('appRoot').innerHTML = `
                <main role="alert" class="menu-screen sub-screen">
                    <h2>无法载入游戏</h2>
                    <p>请检查浏览器是否允许本站使用本地存储，然后重新读取进度。</p>
                    <p>${escapeHtml(error.message || error)}</p>
                    <button class="btn-primary" id="btnRetryLoad">重新加载</button>
                </main>`;
            document.getElementById('btnRetryLoad').onclick = () => location.reload();
            return;
        }
        renderScreen();
        showModal('操作未完成', escapeHtml(error.message || error), [
            {label:'知道了', action:closeModal}
        ]);
    }).finally(() => {
        if (!preference) busy = false;
        if (typeof scheduleStartupDialogs === 'function') scheduleStartupDialogs();
        if (typeof resetIdleActionHint === 'function') resetIdleActionHint();
    });
    return sequence;
}


function setTutorial(enabled) {
    return dispatch({kind:'tutorial', enabled});
}
