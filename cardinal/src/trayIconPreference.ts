const TRAY_ICON_ENABLED_STORAGE_KEY = 'cardinal.trayIconEnabled';

// Modified by Boorghany: the tray icon is on by default so that the app stays reachable from
// the menu bar once its Dock icon is hidden together with the window.
export const getStoredTrayIconEnabled = (): boolean => {
  try {
    return window.localStorage.getItem(TRAY_ICON_ENABLED_STORAGE_KEY) !== 'false';
  } catch {
    return true;
  }
};

export const persistTrayIconEnabled = (enabled: boolean): void => {
  try {
    window.localStorage.setItem(TRAY_ICON_ENABLED_STORAGE_KEY, enabled ? 'true' : 'false');
  } catch {
    // Ignore storage failures.
  }
};
