import { create } from 'zustand';

/** The signed-in shell's own dialogs, so screens with their own header (Career) can open them too. */
interface ShellUiState {
  settingsOpen: boolean;
  settingsTab: string | null;
  setSettingsOpen(open: boolean): void;
  openSettingsTab(tab: string): void;
  feedbackOpen: boolean;
  setFeedbackOpen(open: boolean): void;
}

export const useShellUi = create<ShellUiState>((set) => ({
  settingsOpen: false,
  settingsTab: null,
  setSettingsOpen: (open) => set((state) => ({ settingsOpen: open, settingsTab: open ? state.settingsTab : null })),
  openSettingsTab: (tab) => set({ settingsOpen: true, settingsTab: tab }),
  feedbackOpen: false,
  setFeedbackOpen: (open) => set({ feedbackOpen: open }),
}));
