// Settings controls and markup. Only emit field patches through saveSettings;
// committed values and rollback belong to the state/controller layer.
function attachSettingsHorizontalScrollLock(panel) {
    if (!panel || typeof window === 'undefined') return;
    const isCompactViewport = () => (typeof window.matchMedia === 'function'
        ? window.matchMedia('(max-width: 1023px)').matches
        : window.innerWidth <= 1023);
    const body = panel.querySelector('.modal-body--settings');
    const resetHorizontalScroll = () => {
        if (!isCompactViewport()) return;
        if (panel.scrollLeft !== 0) panel.scrollLeft = 0;
        if (body && body.scrollLeft !== 0) body.scrollLeft = 0;
    };
    const isSliderTarget = (el) => Boolean(el && typeof el.closest === 'function' && el.closest('input[type="range"], .volume-slider-control'));
    let startX = 0;
    let startY = 0;
    let tracking = false;
    let lockedAxis = '';

    panel.addEventListener('touchstart', event => {
        if (!isCompactViewport() || !event.touches || event.touches.length !== 1 || isSliderTarget(event.target)) {
            tracking = false;
            lockedAxis = '';
            return;
        }
        startX = event.touches[0].clientX;
        startY = event.touches[0].clientY;
        tracking = true;
        lockedAxis = '';
        resetHorizontalScroll();
    }, { passive: true });

    panel.addEventListener('touchmove', event => {
        if (!tracking || !isCompactViewport() || !event.touches || event.touches.length !== 1 || isSliderTarget(event.target)) return;
        const dx = event.touches[0].clientX - startX;
        const dy = event.touches[0].clientY - startY;
        const absX = Math.abs(dx);
        const absY = Math.abs(dy);
        if (!lockedAxis && (absX > 6 || absY > 6)) {
            lockedAxis = absX > absY ? 'x' : 'y';
        }
        if (lockedAxis === 'x') {
            if (event.cancelable) event.preventDefault();
            resetHorizontalScroll();
        }
    }, { passive: false });

    panel.addEventListener('touchend', () => {
        tracking = false;
        lockedAxis = '';
        resetHorizontalScroll();
    }, { passive: true });

    panel.addEventListener('touchcancel', () => {
        tracking = false;
        lockedAxis = '';
        resetHorizontalScroll();
    }, { passive: true });

    panel.addEventListener('wheel', event => {
        if (!isCompactViewport()) return;
        const absX = Math.abs(event.deltaX || 0);
        const absY = Math.abs(event.deltaY || 0);
        if (absX > 0 && absX >= absY) {
            if (event.cancelable) event.preventDefault();
            resetHorizontalScroll();
        }
    }, { passive: false });

    panel.addEventListener('scroll', resetHorizontalScroll, { passive: true });
    if (body) body.addEventListener('scroll', resetHorizontalScroll, { passive: true });
}

let activeSettingsTab = 'display';

function buildSettingsItems(windowMode) {
    const resolutions = ['1024x640', '1280x720', '1280x850', '1440x900', '1600x900', '1920x1080'];
    const tabs = [
        { id: 'display', label: t('settings.tab.display') },
        { id: 'audio', label: t('settings.tab.audio') },
        { id: 'skin', label: t('settings.tab.skin') },
        { id: 'general', label: t('settings.tab.general') }
    ];
    const isWindowed = (windowMode || 'windowed') === 'windowed';
    const itemsByTab = {
        display: [
            { key: 'windowMode', label: t('settings.windowMode'), type: 'segmented', values: [
                { value: 'windowed', label: t('settings.windowMode.windowed') },
                { value: 'borderless', label: t('settings.windowMode.borderless') },
                { value: 'fullscreen', label: t('settings.windowMode.fullscreen') }
            ] },
            { key: 'resolution', label: t('settings.resolution'), type: 'select', disabled: !isWindowed,
                hint: !isWindowed ? t('settings.resolutionHint') : '',
                values: resolutions.map(r => ({ value: r, label: r.replace('x', ' × ') })) },
            { key: 'fontScale', label: t('settings.fontScale'), type: 'segmented', numeric: true, values: [
                { value: 75, label: '75%' },
                { value: 90, label: '90%' },
                { value: 100, label: '100%' },
                { value: 110, label: '110%' },
                { value: 125, label: '125%' }
            ] },
            { key: 'reduceMotion', label: t('settings.reduceMotion'), type: 'toggle' }
        ],
        audio: [
            { key: 'masterVolume', label: t('settings.masterVolume'), type: 'slider', min: 0, max: 100, step: 1, fallback: 100 },
            { key: 'musicVolume', label: t('settings.musicVolume'), type: 'slider', min: 0, max: 100, step: 1, fallback: 70 },
            { key: 'sfxVolume', label: t('settings.sfxVolume'), type: 'slider', min: 0, max: 100, step: 1, fallback: 80 }
        ],
        skin: [
            { key: 'patientFaceSkin', label: t('settings.patientFaceSkin'), type: 'segmented', note: t('settings.patientFaceSkinNote'), values: [
                { value: 'zhapi', label: t('settings.faceSkin.zhapi') },
                { value: 'pixel', label: t('settings.faceSkin.pixel') },
                { value: 'naiwa', label: t('settings.faceSkin.naiwa') }
            ] }
        ],
        general: [
            { key: 'language', label: t('settings.language'), type: 'segmented', note: t('settings.languageNote'), values: [
                { value: 'zh-CN', label: '简体中文' },
                { value: 'en', label: 'English' }
            ] },
            { key: 'hintsEnabled', label: t('settings.hintsEnabled'), type: 'toggle' },
            { key: 'plainLabGuide', label: t('settings.plainLabGuide'), type: 'segmented', note: t('settings.labGuideNote'),
                values: ['auto','on','off'].map(value => ({value, label:t('settings.guide.' + value)})) },
            { key: 'abbrevTipsEnabled', label: t('settings.abbrevTipsEnabled'), type: 'toggle' },
            { key: 'notifAutoDismissSec', label: t('settings.notifAutoDismissSec'), type: 'segmented', numeric: true, values: [
                { value: 5, label: '5s' },
                { value: 8, label: '8s' },
                { value: 12, label: '12s' }
            ] },
            { key: 'keepUnreadInStack', label: t('settings.keepUnreadInStack'), type: 'toggle' }
        ]
    };

    return {tabs,itemsByTab};
}

function renderSettingsItem(item, form) {
        const val = form[item.key];
        if (item.type === 'toggle') {
            return `<div class="settings-row">
    <label>${escapeHtml(item.label)}</label>
    <button class="toggle-switch ${val?'on':''}" role="switch" aria-checked="${Boolean(gameState.settings[item.key])}" data-setting="${item.key}" aria-label="${escapeHtml(item.label)}"></button>
  </div>`;
        }
        if (item.type === 'slider') {
            const pct = typeof normalizeVolumePercent === 'function'
                ? normalizeVolumePercent(val, item.fallback ?? 80)
                : Math.max(0, Math.min(100, Number(val) || 0));
            return `<div class="settings-row settings-row--slider">
    <label for="slider_${item.key}">${escapeHtml(item.label)}</label>
    <div class="volume-slider-control">
      <input class="volume-slider" id="slider_${item.key}" type="range" min="${item.min}" max="${item.max}" step="${item.step}" value="${pct}" data-slider-key="${item.key}" aria-label="${escapeHtml(item.label)}" style="--slider-pct:${pct}%">
      <span class="volume-slider-val ${pct === 0 ? 'is-muted' : ''}" data-slider-val="${item.key}">${pct}%</span>
    </div>
  </div>`;
        }
        if (item.type === 'select') {
            const opts = item.values.map(entry =>
                `<option value="${escapeHtml(entry.value)}" ${val === entry.value ? 'selected' : ''}>${escapeHtml(entry.label)}</option>`
            ).join('');
            return `<div class="settings-row settings-row--select">
    <div><label for="select_${item.key}">${escapeHtml(item.label)}</label>${item.hint ? `<small class="settings-hint">${escapeHtml(item.hint)}</small>` : ''}</div>
    <select class="settings-select" id="select_${item.key}" data-select-key="${item.key}" ${item.disabled ? 'disabled' : ''}>${opts}</select>
  </div>`;
        }
        let segHtml = '';
        item.values.forEach(entry => {
            const v = entry.value;
            if (item.key === 'patientFaceSkin' && v === 'naiwa') {
                const locked = !snapshot?.naiwa_unlocked;
                segHtml += `<div class="naiwa-skin-option"><button type="button" class="seg-btn ${val===v?'selected':''}" aria-pressed="${String(gameState.settings[item.key])===String(v)}" data-seg-key="${item.key}" data-seg-val="naiwa" ${locked?'disabled aria-disabled="true"':''} aria-describedby="naiwaSkinCondition"><img src="web/assets/images/faces/naiwa-f0.png" alt="" draggable="false"> ${locked ? pixel('lock') : ''}${escapeHtml(entry.label)}</button><small id="naiwaSkinCondition">${escapeHtml(t(locked ? 'naiwa.condition' : 'naiwa.unlocked'))}</small></div>`;
                return;
            }
            segHtml += `<button class="seg-btn ${val===v?'selected':''}" aria-pressed="${String(gameState.settings[item.key])===String(v)}" data-seg-key="${item.key}" data-seg-val="${escapeHtml(String(v))}" ${item.numeric ? 'data-seg-num="1"' : ''}>${escapeHtml(entry.label)}</button>`;
        });
        return `<div class="settings-row settings-row--segmented">
    <div><label>${escapeHtml(item.label)}</label>${item.note ? `<small class="settings-hint">${escapeHtml(item.note)}</small>` : ''}</div>
    <div class="segmented">${segHtml}</div>
  </div>`;
    }

function renderSettingsPanelMarkup(form,activeSettingsTab,windowMode) {
    const {tabs,itemsByTab}=buildSettingsItems(windowMode);
    const tabBar = `<div class="settings-tabs" role="tablist">${tabs.map(tab =>
        `<button type="button" class="settings-tab ${tab.id === activeSettingsTab ? 'is-active' : ''}" role="tab" aria-selected="${tab.id === activeSettingsTab}" data-settings-tab="${tab.id}">${escapeHtml(tab.label)}</button>`
    ).join('')}</div>`;

    let html = `<div class="modal-header"><h2>${t('settings.title')}</h2><button class="modal-close" id="modalClose" aria-label="${t('settings.done')}">×</button></div>
${tabBar}
<div class="modal-body modal-body--settings">
${itemsByTab[activeSettingsTab].map(item=>renderSettingsItem(item,form)).join('')}`;
    if (activeSettingsTab === 'display') html += '<div id="windowModeNotice" role="status"></div>';
    if (activeSettingsTab === 'general') {
        html += `<div class="settings-row">
        <label>${t('settings.tutorial')}</label>
        <button class="btn-secondary settings-tutorial-btn" id="btnOpenTutorialFromSettings" type="button">${t('settings.startTutorial')}</button>
    </div>
    <div class="settings-danger-zone">
        <h3>${t('settings.resetTitle')}</h3>
        <p>${t('settings.resetDesc')}</p>
        <button class="btn-danger" id="btnResetSave">${t('settings.resetBtn')}</button>
    </div>`;
    }
    html += `</div><div class="modal-actions"><button class="btn-secondary" id="settingsClose">${t('settings.done')}</button></div>`;
    return html;
}

function bindSettingsPanel(panel) {
    const find=id=>panel.querySelector('#'+id);
    panel.querySelectorAll('[data-settings-tab]').forEach(btn => {
        btn.addEventListener('click', () => openSettingsModal(btn.dataset.settingsTab));
    });
    find('modalClose').addEventListener('click', closeModal);
    find('settingsClose').addEventListener('click', closeModal);
    panel.querySelectorAll('[data-setting]').forEach(btn => {
        btn.addEventListener('click', () => {
            const key = btn.dataset.setting;
            saveSettings({[key]: !settingsFormValues()[key]});
        });
    });
    panel.querySelectorAll('[data-slider-key]').forEach(slider => {
        const key = slider.dataset.sliderKey;
        const readout = panel.querySelector(`[data-slider-val="${key}"]`);
        const applySliderValue = (rawVal, isCommit) => {
            const pct = Math.max(0, Math.min(100, Math.round(Number(rawVal) || 0)));
            slider.style.setProperty('--slider-pct', `${pct}%`);
            if (readout) {
                readout.textContent = `${pct}%`;
                readout.classList.toggle('is-muted', pct === 0);
            }
            if (!isCommit) return;
            const patch = {[key]: pct};
            if (key === 'sfxVolume') patch.sfx = pct > 0;
            if (key === 'musicVolume') {
                patch.music = pct > 0;
                if (pct > 0) patch.lastMusicVolume = pct;
            }
            saveSettings(patch);
        };
        slider.addEventListener('input', () => applySliderValue(slider.value, false));
        slider.addEventListener('change', () => applySliderValue(slider.value, true));
    });
    panel.querySelectorAll('[data-select-key]').forEach(sel => {
        sel.addEventListener('change', () => saveSettings({[sel.dataset.selectKey]:sel.value}));
    });
    panel.querySelectorAll('.seg-btn').forEach(btn => {
        btn.addEventListener('click', () => {
            const key = btn.dataset.segKey;
            const val = btn.dataset.segNum === '1' ? parseInt(btn.dataset.segVal, 10) : btn.dataset.segVal;
            if (key === 'patientFaceSkin' && val === 'naiwa' && !snapshot?.naiwa_unlocked) return;
            saveSettings({[key]:val});
        });
    });
    find('btnOpenTutorialFromSettings')?.addEventListener('click', () => {
        launchTutorialFromSettings();
    });
    find('btnResetSave')?.addEventListener('click', () => {
        showModal('重置游戏存档', '进度、经济、技能、图鉴和设置将全部清除，且无法恢复。', [
            {label:'取消', cls:'btn-secondary', action:closeModal},
            {label:'确认重置', cls:'btn-danger', action: () => dispatch({kind:'reset'})}
        ]);
    });
}

function openSettingsModal(initialTab = activeSettingsTab) {
    activeSettingsTab = ['audio', 'display', 'skin', 'general'].includes(initialTab) ? initialTab : 'display';
    const form = settingsFormValues();
    if (typeof syncNormalizedAudioSettings === 'function') syncNormalizedAudioSettings(form);
    showModalHTML(renderSettingsPanelMarkup(form,activeSettingsTab,gameState.settings.windowMode), { panelClass: 'modal-panel--settings' });
    const panel=document.querySelector('.modal-panel--settings');
    attachSettingsHorizontalScrollLock(panel);
    bindSettingsPanel(panel);
    if (activeSettingsTab === 'display') refreshWindowNotice();
}

function refreshSettingsControls() {
    const form = settingsFormValues();
    const busyFor = key => pendingSettings.some(patch => Object.hasOwn(patch,key));
    document.querySelectorAll('[data-setting]').forEach(btn => {
        const key = btn.dataset.setting;
        btn.classList.toggle('on', Boolean(form[key]));
        btn.setAttribute('aria-checked', String(Boolean(gameState.settings[key])));
        btn.setAttribute('aria-busy', String(busyFor(key)));
    });
    document.querySelectorAll('[data-seg-key]').forEach(btn => {
        const key = btn.dataset.segKey, value = btn.dataset.segVal;
        btn.classList.toggle('selected', String(form[key]) === value);
        btn.setAttribute('aria-pressed', String(String(gameState.settings[key]) === value));
        btn.setAttribute('aria-busy', String(busyFor(key)));
    });
    document.querySelectorAll('[data-select-key]').forEach(select => {
        const key = select.dataset.selectKey;
        select.value = form[key];
        select.setAttribute('aria-busy', String(busyFor(key)));
    });
    document.querySelectorAll('[data-slider-key]').forEach(slider => {
        const key = slider.dataset.sliderKey;
        slider.value = form[key];
        slider.style.setProperty('--slider-pct', `${slider.value}%`);
        const readout = document.querySelector(`[data-slider-val="${key}"]`);
        if (readout) {
            readout.textContent = `${slider.value}%`;
            readout.classList.toggle('is-muted', Number(slider.value) === 0);
        }
        slider.setAttribute('aria-busy', String(busyFor(key)));
    });
    const hintsToggle = document.getElementById('btnTutorialHintsToggle');
    if (hintsToggle) {
        const enabled = Boolean(gameState.settings.hintsEnabled);
        hintsToggle.classList.toggle('on', enabled);
        hintsToggle.setAttribute('aria-pressed', String(enabled));
        hintsToggle.setAttribute('aria-busy', String(busyFor('hintsEnabled')));
    }
}
