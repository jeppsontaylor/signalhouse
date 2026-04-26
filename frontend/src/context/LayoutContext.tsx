import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from 'react';

const STORAGE_KEY = 'sh_layout';
const SIDEBAR_DEFAULT = 260;
const RIGHT_DEFAULT = 220;
const SIDEBAR_MIN = 160;
const SIDEBAR_MAX = 400;
const RIGHT_MIN = 160;
const RIGHT_MAX = 360;

interface LayoutState {
  sidebarWidth: number;
  rightPaneWidth: number;
  sidebarHidden: boolean;
  rightPaneHidden: boolean;
  setSidebarWidth: (w: number) => void;
  setRightPaneWidth: (w: number) => void;
  toggleSidebar: () => void;
  toggleRightPane: () => void;
  resetLayout: () => void;
}

function clamp(v: number, min: number, max: number) {
  return Math.max(min, Math.min(max, v));
}

function loadLayout() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    return JSON.parse(raw) as Partial<{
      sidebarWidth: number;
      rightPaneWidth: number;
      sidebarHidden: boolean;
      rightPaneHidden: boolean;
    }>;
  } catch {
    return null;
  }
}

const LayoutContext = createContext<LayoutState | null>(null);

export function LayoutProvider({ children }: { children: ReactNode }) {
  const saved = loadLayout();
  const [sidebarWidth, setSidebarWidthRaw] = useState(
    clamp(saved?.sidebarWidth ?? SIDEBAR_DEFAULT, SIDEBAR_MIN, SIDEBAR_MAX),
  );
  const [rightPaneWidth, setRightPaneWidthRaw] = useState(
    clamp(saved?.rightPaneWidth ?? RIGHT_DEFAULT, RIGHT_MIN, RIGHT_MAX),
  );
  const [sidebarHidden, setSidebarHidden] = useState(saved?.sidebarHidden ?? false);
  const [rightPaneHidden, setRightPaneHidden] = useState(saved?.rightPaneHidden ?? false);

  useEffect(() => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ sidebarWidth, rightPaneWidth, sidebarHidden, rightPaneHidden }),
    );
  }, [sidebarWidth, rightPaneWidth, sidebarHidden, rightPaneHidden]);

  const setSidebarWidth = useCallback((w: number) => setSidebarWidthRaw(clamp(w, SIDEBAR_MIN, SIDEBAR_MAX)), []);
  const setRightPaneWidth = useCallback((w: number) => setRightPaneWidthRaw(clamp(w, RIGHT_MIN, RIGHT_MAX)), []);
  const toggleSidebar = useCallback(() => setSidebarHidden(h => !h), []);
  const toggleRightPane = useCallback(() => setRightPaneHidden(h => !h), []);
  const resetLayout = useCallback(() => {
    setSidebarWidthRaw(SIDEBAR_DEFAULT);
    setRightPaneWidthRaw(RIGHT_DEFAULT);
    setSidebarHidden(false);
    setRightPaneHidden(false);
  }, []);

  return (
    <LayoutContext.Provider value={{
      sidebarWidth, rightPaneWidth, sidebarHidden, rightPaneHidden,
      setSidebarWidth, setRightPaneWidth, toggleSidebar, toggleRightPane, resetLayout,
    }}>
      {children}
    </LayoutContext.Provider>
  );
}

export function useLayout() {
  const ctx = useContext(LayoutContext);
  if (!ctx) throw new Error('useLayout must be used inside LayoutProvider');
  return ctx;
}

export { SIDEBAR_DEFAULT, RIGHT_DEFAULT, SIDEBAR_MIN, SIDEBAR_MAX, RIGHT_MIN, RIGHT_MAX };
