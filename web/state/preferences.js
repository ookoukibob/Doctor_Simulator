// Engine-confirmed preferences and draft settings patches; effects follow commit.
function loadPreferences() {
    gameState.tutorialPromptSeen = !!snapshot.settings.tutorialPromptSeen;
    gameState.settings = {
        masterVolume: 100,
        windowMode: 'windowed',
        resolution: '1280x850',
        language: 'zh-CN', plainLabGuide: 'auto',
        patientFaceSkin: 'zhapi',
        ...snapshot.settings
    };
    applyMotionPreference();
    if (typeof applyLanguagePreference === 'function') applyLanguagePreference();
    if (typeof audioEngine !== 'undefined' && typeof audioEngine.setMasterVolume === 'function') {
        audioEngine.setMasterVolume(gameState.settings.masterVolume);
    }
    applyGlobalScale(gameState.settings.fontScale);
}

let lastAppliedZoom = 1;
function applyGlobalScale(percent = gameState.settings.fontScale) {
    const raw = Number(percent);
    const pct = Number.isFinite(raw) ? Math.max(75, Math.min(150, raw)) : 100;
    const scale = pct / 100;
    if (window.__TAURI__?.core?.invoke) {
        if (Math.abs(scale - lastAppliedZoom) < 0.0001) return;
        document.documentElement.style.zoom = '';
        lastAppliedZoom = scale;
        window.__TAURI__.core.invoke('apply_zoom', { scale }).catch(() => {
            document.documentElement.style.zoom = scale === 1 ? '' : String(scale);
        });
    } else {
        lastAppliedZoom = scale;
        document.documentElement.style.zoom = scale === 1 ? '' : String(scale);
    }
}

function windowModeMismatch() {
    return Boolean(document.fullscreenElement) !== (gameState.settings.windowMode !== 'windowed');
}

function refreshWindowNotice() {
    const notice = document.getElementById('windowModeNotice');
    if (!notice) return;
    notice.textContent = windowModeMismatch()
        ? '浏览器当前仍为' + (document.fullscreenElement ? '全屏' : '窗口') + '模式。可重新点击所选模式重试。'
        : '';
}

function applyWindowSettings() {
    if (!window.__TAURI__?.core?.invoke) return;
    const mode = gameState.settings.windowMode || 'windowed';
    const resolution = gameState.settings.resolution || '1280x850';
    // A saved preference can diverge from the browser after Esc or a denied request.
    window.__TAURI__.core.invoke('apply_window', { mode, resolution })
        .then(refreshWindowNotice, refreshWindowNotice);
}

// Apply only the settings acknowledged by the persisted engine action.
function applyConfirmedSettings(view, action) {
    if (snapshot && view?.settings) {
        const previous = gameState.settings;
        Object.assign(snapshot, view);
        loadPreferences();
        if (view.options && gameState.screen === 'game') syncView(snapshot);
        const changed = key => previous[key] !== gameState.settings[key];
        if (typeof naiWaSfx !== 'undefined') naiWaSfx.syncVolume();
        if (changed('music') || changed('musicVolume')) {
            if (typeof audioEngine !== 'undefined') {
                if (!gameState.settings.music) audioEngine.stopMusic();
                else if (!audioEngine.musicPlaying) audioEngine.startMusic();
                else audioEngine.applyBusAtmosphere(0.15);
            }
        }
        if (Object.hasOwn(action.settings, 'sfxVolume') && gameState.settings.sfxVolume > 0 &&
            typeof audioEngine !== 'undefined') audioEngine.playSfxPreview();
        const retryWindow = Object.hasOwn(action.settings, 'windowMode') && windowModeMismatch();
        if (changed('windowMode') || changed('resolution') || retryWindow) applyWindowSettings();
        if (changed('language')) renderScreen();
        else if (gameState.screen === 'game' &&
            ['hintsEnabled','abbrevTipsEnabled','plainLabGuide','patientFaceSkin'].some(changed)) renderHUD();
        else if (gameState.screen === 'shift_review' && changed('patientFaceSkin')) renderScreen();
        if (gameState.screen === 'game') syncHudMusicButton();
        if ((changed('language') || changed('windowMode')) &&
            document.querySelector('.modal-panel--settings')) openSettingsModal();
        refreshSettingsControls();
    }
}

// Draft values are for the settings form only. Gameplay always reads the last
// engine-confirmed snapshot. Queue individual patches rather than another
// request's uncommitted values, so a failed write cannot leak into a later save.
const pendingSettings = [];
function settingsFormValues() {
    return Object.assign({}, gameState.settings, ...pendingSettings);
}

function saveSettings(patch) {
    const settings = {...patch};
    pendingSettings.push(settings);
    refreshSettingsControls();
    return dispatch({kind:'settings', settings}).finally(() => {
        pendingSettings.splice(pendingSettings.indexOf(settings), 1);
        refreshSettingsControls();
    });
}
