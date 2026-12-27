// Temporary web release restriction. Set to null to reopen all duty departments.
// Consultations, the case archive and saved games still use the full catalog.
const DUTY_DEPARTMENT_LOCK = null;
function isDutyDepartmentOpen(id) {
    return !DUTY_DEPARTMENT_LOCK || id === DUTY_DEPARTMENT_LOCK;
}

// Host/viewport implementation is loaded by index.html before this single entry.
(() => {
    const ready = createClinicEngine();
    window.__TAURI__ = { core: {
        async invoke(command, args) {
            switch (command) {
                case 'action': return (await ready)(args.a);
                case 'apply_window': return applyBrowserWindow(args);
                case 'apply_zoom':
                    document.documentElement.style.zoom = args.scale === 1 ? '' : String(args.scale);
                    updateGameViewport();
                    return;
                default: throw new Error(`未知操作：${command}`);
            }
        }
    }};
})();
