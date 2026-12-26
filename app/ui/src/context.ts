// What every screen can ask of the window around it.

import { createContext, useContext } from 'react';
import type { AskPath } from './files';
import type { Answer, ModelView, ProjectState } from './types';

export type Screen = 'data' | 'model' | 'results';

export interface AppApi {
  state: ProjectState;
  model: ModelView;
  /** Runs a command that answers with the project and the current model, and shows both. Null when it failed: the reason
   * has been shown. */
  act: (cmd: string, args?: Record<string, unknown>) => Promise<Answer | null>;
  /** The syntax being typed, before the engine has it. */
  draft: string | null;
  type: (text: string) => void;
  /** Shows a message at the foot of the window and reads it to screen readers. */
  say: (text: string, bad?: boolean) => void;
  /** Tests the invariance of the current model across its groups. False when it could not be done. */
  testInvariance: () => Promise<boolean>;
  choose: (id: number) => void;
  go: (s: Screen) => void;
  ask: (title: string, text: string, answers: { id: string; label: string }[]) => Promise<string | null>;
  askText: (title: string, label: string, action: string, initial: string) => Promise<string | null>;
  askPath: AskPath;
  /** Asks which example to open; with an id, that one is chosen to begin with. */
  openExample: (id?: string) => void;
}

export const AppContext = createContext<AppApi | null>(null);

export function useApp(): AppApi {
  const a = useContext(AppContext);
  if (!a) throw new Error('useApp outside the window');
  return a;
}
