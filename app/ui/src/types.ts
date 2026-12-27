// What the command layer (crates/prism-sem-app) answers.

import type { Diagram } from './diagram';

export type Status = 'none' | 'current' | 'stale';

export interface VariableInfo {
  name: string;
  label: string;
  numeric: boolean;
  missing_values: number[];
  missing: number;
  /** Marked as ordered categories. */
  ordinal: boolean;
  /** How many different values it has, from 2 to 20; null with fewer or more. */
  categories: number | null;
  /** They are all whole numbers. */
  whole: boolean;
}

export interface DataInfo {
  /** Changes whenever the values do. */
  version: string;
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
  /** The last change to the data can be taken back, or made again. */
  can_undo_data: boolean;
  can_redo_data: boolean;
  /** `empty`: nothing has been drawn or typed in it yet. */
  models: { id: number; name: string; status: Status; empty: boolean }[];
}

export interface Options {
  estimator: 'ml' | 'mlr' | 'mlm' | 'wlsmv';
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
  /** The variable whose groups the model is fitted to at once. */
  group: string | null;
  group_equal: string[];
  group_partial: string[];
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
  groups: string[];
  method: string;
  cases: string;
}

/** The last test of measurement invariance of a model. */
export interface Invariance {
  id: number;
  status: Status;
  bundle: Shown;
  paragraph: string | null;
  method: string;
  cases: string;
  /** What was left free to differ. */
  partial: string[];
}

export interface Screening {
  cases: number;
  complete: number;
  variables: { name: string; n: number; missing: number; mean: number | null; sd: number | null; skewness: number | null; kurtosis: number | null; near_constant: boolean; non_normal: boolean }[];
  mardia: { skewness: number; skewness_p: number; kurtosis: number; kurtosis_z: number; kurtosis_p: number } | null;
  outliers: { row: number; d2: number; p: number }[];
  note: string | null;
}
