// Start the page only after the ordered runtime and state scripts in index.html.
if (typeof installIdleActionHints === 'function') installIdleActionHints();
dispatch({kind:'view'});
// 页面点击关闭缩写弹窗
document.addEventListener('click', (e) => {
    if (!e.target.closest('.abbrev-tip') && !e.target.closest('.abbrev-popover')) {
        closeAbbrevPopover();
    }
});
document.addEventListener('keydown', (event) => {
    if (event.defaultPrevented) return;
    if (event.key === 'Escape') {
        if (document.querySelector('.abbrev-popover')) {
            closeAbbrevPopover();
        } else if (document.querySelector('.modal-backdrop')) {
            closeModal();
        }
        return;
    }
    if (event.key !== 'Tab') return;
    const modal = document.querySelector('.modal-panel');
    if (!modal) return;
    const focusable = Array.from(modal.querySelectorAll(
        'button:not(:disabled), input:not(:disabled), [href], [tabindex]:not([tabindex="-1"])'
    )).filter(element => !element.classList.contains('hidden'));
    if (!focusable.length) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
    }
});
