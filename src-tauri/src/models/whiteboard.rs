use serde::{Deserialize, Serialize};

/// One block of whiteboard content. The whiteboard is a sequence of typed
/// blocks instead of a single Markdown blob so a turn can mix prose with
/// interactive visualisations while staying versioned per turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WhiteboardBlock {
    Markdown { md: String },
    Viz { viz: VizSpec },
}

/// Declarative visualisation spec produced by the LLM and rendered by trusted
/// frontend components. Closed vocabulary on purpose: the model fills in
/// parameters, it never supplies code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VizSpec {
    FunctionPlot(FunctionPlotSpec),
    Stepper(StepperSpec),
}

/// Function plot with draggable parameters, e.g. `A * sin(w * x)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionPlotSpec {
    #[serde(default)]
    pub title: String,
    /// Expression over `x` and the declared variables, in the restricted
    /// grammar understood by the frontend evaluator (no arbitrary code).
    pub expression: String,
    #[serde(default)]
    pub variables: Vec<PlotVariable>,
    /// Inclusive x range; the frontend defaults to `[0, 2π]` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_range: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annotations: Vec<PlotAnnotation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotVariable {
    pub name: String,
    #[serde(default)]
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotAnnotation {
    pub x: f64,
    pub text: String,
}

/// Step-by-step walkthrough: each step is a Markdown explanation the learner
/// can page through.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepperSpec {
    #[serde(default)]
    pub title: String,
    pub steps: Vec<StepperStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepperStep {
    #[serde(default)]
    pub title: String,
    pub md: String,
}
