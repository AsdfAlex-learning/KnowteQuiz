/** Typed whiteboard content blocks. The whiteboard is a sequence of blocks rather
 * than a single Markdown blob so a turn can mix prose with interactive
 * visualisations while staying versioned per turn. */

export interface MarkdownBlock {
  type: 'markdown';
  md: string;
}

/** Declarative visualisation spec: the LLM fills in parameters, the frontend
 * renders it with trusted components. Closed vocabulary — never arbitrary code. */
export type VizSpec = FunctionPlotSpec | StepperSpec;

export interface FunctionPlotSpec {
  kind: 'function_plot';
  title?: string;
  expression: string;
  variables?: PlotVariable[];
  /** Inclusive x range; defaults to [0, 2π] when absent or invalid. */
  x_range?: [number, number] | null;
  annotations?: PlotAnnotation[];
}

export interface PlotVariable {
  name: string;
  label?: string;
  min: number;
  max: number;
  step: number;
  default: number;
}

export interface PlotAnnotation {
  x: number;
  text: string;
}

export interface StepperSpec {
  kind: 'stepper';
  title?: string;
  steps: StepperStep[];
}

export interface StepperStep {
  title?: string;
  md: string;
}

export interface VizBlock {
  type: 'viz';
  viz: VizSpec;
}

export type WhiteboardBlock = MarkdownBlock | VizBlock;

export function isVizBlock(block: WhiteboardBlock): block is VizBlock {
  return block.type === 'viz';
}

/** Narrowing helpers so components never index into an unknown spec shape. */
export function isFunctionPlot(spec: VizSpec): spec is FunctionPlotSpec {
  return spec.kind === 'function_plot';
}

export function isStepper(spec: VizSpec): spec is StepperSpec {
  return spec.kind === 'stepper';
}
