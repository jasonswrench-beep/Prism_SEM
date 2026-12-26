// What the command layer (crates/prism-sem-app) answers.

import type { Diagram } from './diagram';

export type Status = 'none' | 'current' | 'stale';

export interface VariableInfo {
  name: string;
  label: string;
  numeric: boolean;
  missing_values: number[];
  missing: number;
}

export interface DataInfo {
  kind: 'cases' | 'matrix';
  source: string;
  sheet: string | null;
  notes: string[];
  cases: number;
  variables: VariableInfo[];
  matrix?: number[][];
  sds?: number[] | null;
  means?: number[] | null;
}

export interface ProjectState {
  name: string;
  path: string | null;
  dirty: boolean;
  data: DataInfo | null;
  models: { id: number; name: string; status: Status }[];
}

export interface Options {
  estimator: 'ml' | 'mlr' | 'mlm';
  missing: 'listwise' | 'fiml';
  std_lv: boolean;
  meanstructure: boolean;
  growth: boolean;
  fixed_x: boolean;
  level: number;
  bootstrap: number;
  bias_corrected: boolean;
  monte_carlo: number;
  seed: number;
}

export interface ModelView {
  id: number;
  name: string;
  text: string;
  options: Options;
  status: Status;
  diagram: Diagram;
  mistake: { line: number | null; message: string } | null;
  can_undo: boolean;
  can_redo: boolean;
}

export interface Answer {
  state: ProjectState;
  model: ModelView;
  other_sheets?: string[];
}

export interface Check {
  id: number;
  ready: boolean;
  items: { id: string; state: 'ok' | 'problem' | 'note'; text: string }[];
  /** Covariances the engine adds by default. */
  assumed: [string, string][];
}

export interface ResultTable {
  id: string;
  title: string;
  columns: string[];
  rows: string[][];
  footnotes: string[];
}

export interface Diagnostic {
  id: string;
  title: string;
  state: 'no_concern_detected' | 'review_needed' | 'unsupported_condition' | 'not_assessed';
  message: string;
}

export interface Shown {
  title: string;
  status: { state: 'ok' } | { state: 'failed'; reason: string };
  tables: ResultTable[];
  diagnostics: Diagnostic[];
  method_note: string;
  fields: Record<string, number | string | null>;
}

export interface Result {
  id: number;
  name: string;
  status: Status;
  bundle: Shown;
  paragraph: string | null;
  svg: string;
  alt: string;
  method: string;
  cases: string;
}

export interface Screening {
  cases: number;
  complete: number;
  variables: { name: string; n: number; missing: number; mean: number | null; sd: number | null; skewness: number | null; kurtosis: number | null; near_constant: boolean; non_normal: boolean }[];
  mardia: { skewness: number; skewness_p: number; kurtosis: number; kurtosis_z: number; kurtosis_p: number } | null;
  outliers: { row: number; d2: number; p: number }[];
  note: string | null;
}
