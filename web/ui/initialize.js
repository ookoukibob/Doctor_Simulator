// Screen modules are loaded once by index.html, before this compatibility
// entry. Their globals retain the existing bridge and tutorial interface.
installMobileViewportListener();

function renderHUD() {
    if (gameState.screen === 'game') renderGameHUD();
}
