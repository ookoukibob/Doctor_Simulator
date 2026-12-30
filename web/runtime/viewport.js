// Browser-specific window and viewport adaptations, independent of game rules.
async function applyBrowserWindow({ mode, resolution }) {
    if (mode !== 'windowed') {
        if (!document.fullscreenElement) await document.documentElement.requestFullscreen();
        return;
    }
    if (document.fullscreenElement) await document.exitFullscreen();
    // Browsers only allow resizing script-opened windows, not regular tabs.
    if (window.opener) {
        const [width, height] = resolution.split('x').map(Number);
        window.resizeTo(width + outerWidth - innerWidth, height + outerHeight - innerHeight);
    }
}

// iOS can pan the visual viewport while the layout viewport stays behind
// the keyboard. Keep sheets in the visible rectangle, without chasing pinch zoom.
const updateGameViewport = (() => {
    const root = document.documentElement;
    const viewport = window.visualViewport;
    let frame;
    // An embedded browser can also inject a fixed toolbar into the page.
    // Native browser chrome isn't in the DOM; its bounds come from the
    // visual viewport and safe-area insets instead.
    function toolbarOverlap(edge, atBottom) {
        let node = document.elementFromPoint(window.innerWidth / 2, edge + (atBottom ? -1 : 1));
        if (node?.closest('#appRoot, #modalContainer, #tutorialLayer, #loadingOverlay')) return 0;
        while (node && node !== document.body && node !== root) {
            if (getComputedStyle(node).position === 'fixed') {
                const rect = node.getBoundingClientRect();
                if (rect.width >= window.innerWidth * 0.9 && rect.height < window.innerHeight / 3) {
                    return Math.max(0, atBottom ? edge - rect.top : rect.bottom - edge);
                }
            }
            node = node.parentElement;
        }
        return 0;
    }
    function measure() {
        frame = 0;
        if (viewport && Math.abs(viewport.scale - 1) > 0.01) return;
        const scale = Number(root.style.zoom) || 1;
        const height = viewport?.height || window.innerHeight;
        const top = Math.max(0, viewport?.offsetTop || 0);
        // The visible rectangle may already exclude one or both system
        // insets. Only the part of an inset inside it needs extra padding.
        const bottom = Math.max(0, window.innerHeight - top - height);
        if (document.querySelector('#leftNarrative:is(.drawer-open,.drawer-entering)')) {
            const upper = toolbarOverlap(top, false);
            const lower = toolbarOverlap(top + height, true);
            root.style.setProperty('--toolbar-top', `${upper / scale}px`);
            root.style.setProperty('--toolbar-bottom', `${lower / scale}px`);
        }
        root.style.setProperty('--visible-height', `${height / scale}px`);
        root.style.setProperty('--visible-top', `${top / scale}px`);
        root.style.setProperty('--covered-bottom', `${bottom / scale}px`);
        root.style.setProperty('--ui-zoom', String(scale));
        root.classList.toggle('keyboard-open', window.innerHeight - height > 120 &&
            !!document.activeElement?.matches('input, textarea, [contenteditable="true"]'));
    }
    function schedule() {
        if (!frame) frame = requestAnimationFrame(measure);
    }
    window.addEventListener('fullscreenchange', () => refreshWindowNotice());
    viewport?.addEventListener('resize', schedule);
    viewport?.addEventListener('scroll', schedule);
    for (const event of ['resize', 'pageshow', 'focusin', 'focusout', 'fullscreenchange', 'orientationchange']) {
        window.addEventListener(event, schedule);
    }
    measure();
    return schedule;
})();
