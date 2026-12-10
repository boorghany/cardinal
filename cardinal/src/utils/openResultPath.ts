import { invoke } from '@tauri-apps/api/core';
import { getStoredHideAfterOpen } from '../hideAfterOpenPreference';

export const openResultPath = (path: string | null | undefined): void => {
  if (!path) {
    return;
  }

  // Modified by Boorghany: optionally hide the Cardinal window once a file has been opened.
  const hideAfterOpen = getStoredHideAfterOpen();
  void invoke('open_path', { path }).then(() => {
    if (hideAfterOpen) {
      void invoke('hide_main_window');
    }
  });
};
