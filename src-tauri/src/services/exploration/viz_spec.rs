//! Validation and normalisation for LLM-produced whiteboard blocks.
//!
//! The model fills in parameters for a closed vocabulary of visualisations; it
//! never supplies code. Everything that reaches the frontend renderer passes
//! through here first, so a malformed or hostile spec is dropped rather than
//! rendered.

use serde_json::Value;

use crate::models::whiteboard::{
    FunctionPlotSpec, PlotVariable, StepperSpec, VizSpec, WhiteboardBlock,
};

pub const MAX_BLOCKS: usize = 6;
pub const MAX_VIZ_BLOCKS: usize = 2;
pub const MAX_EXPRESSION_LEN: usize = 200;
pub const MAX_VARIABLES: usize = 6;
pub const MAX_ANNOTATIONS: usize = 8;
pub const MAX_STEPS: usize = 12;
pub const MAX_TEXT_LEN: usize = 2000;
pub const MAX_TITLE_LEN: usize = 120;

/// Parses the optional `whiteboard_blocks` array of an LLM response. Invalid
/// entries are dropped instead of failing the whole response, so the result is
/// always renderable (possibly empty) — callers fall back to plain text.
pub fn parse_whiteboard_blocks(value: Option<&Value>) -> Vec<WhiteboardBlock> {
    let Some(items) = value.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut blocks: Vec<WhiteboardBlock> = Vec::new();
    let mut viz_count = 0;
    for item in items {
        if blocks.len() >= MAX_BLOCKS {
            break;
        }
        let Ok(mut block) = serde_json::from_value::<WhiteboardBlock>(item.clone()) else {
            continue;
        };
        match &mut block {
            WhiteboardBlock::Markdown { md } => {
                *md = truncate(md.trim(), MAX_TEXT_LEN);
                if md.is_empty() {
                    continue;
                }
            }
            WhiteboardBlock::Viz { viz } => {
                if viz_count >= MAX_VIZ_BLOCKS || validate_viz(viz).is_err() {
                    continue;
                }
                viz_count += 1;
            }
        }
        blocks.push(block);
    }
    blocks
}

/// Plain Markdown as a single block; `None` when there is nothing to show.
/// Used for the legacy `whiteboard_md` field.
pub fn markdown_block(md: &str) -> Option<WhiteboardBlock> {
    let md = md.trim();
    if md.is_empty() {
        None
    } else {
        Some(WhiteboardBlock::Markdown {
            md: truncate(md, MAX_TEXT_LEN),
        })
    }
}

/// Applies the user's whiteboard detail preference: `concise` keeps prose and
/// drops interactive blocks.
pub fn apply_detail(blocks: Vec<WhiteboardBlock>, detail: &str) -> Vec<WhiteboardBlock> {
    if detail == "concise" {
        blocks
            .into_iter()
            .filter(|block| matches!(block, WhiteboardBlock::Markdown { .. }))
            .collect()
    } else {
        blocks
    }
}

/// Output-token budget for LLM calls that may produce whiteboard blocks. The
/// user's `llm.max_tokens` stays the floor; richer detail levels add headroom so
/// viz JSON is not truncated mid-response. The added headroom is capped so a
/// generous setting is never lowered, while a huge one is not inflated forever.
pub fn whiteboard_max_tokens(base: u32, detail: &str) -> u32 {
    let headroom: u32 = match detail {
        "concise" => 0,
        "detailed" => 2048,
        _ => 1024,
    };
    base.saturating_add(headroom).min(base.max(8192))
}

/// Validates and normalises a viz spec in place: clamps recoverable slips
/// (defaults out of range, missing steps, overlong text) and rejects the rest.
pub fn validate_viz(viz: &mut VizSpec) -> Result<(), String> {
    match viz {
        VizSpec::FunctionPlot(spec) => validate_function_plot(spec),
        VizSpec::Stepper(spec) => validate_stepper(spec),
    }
}

fn validate_function_plot(spec: &mut FunctionPlotSpec) -> Result<(), String> {
    spec.title = truncate(spec.title.trim(), MAX_TITLE_LEN);
    spec.expression = spec.expression.trim().to_string();
    if spec.expression.is_empty() {
        return Err("function-plot expression must not be empty".to_string());
    }
    if spec.expression.chars().count() > MAX_EXPRESSION_LEN {
        return Err(format!(
            "function-plot expression must be at most {MAX_EXPRESSION_LEN} characters"
        ));
    }
    if !expression_chars_allowed(&spec.expression) {
        return Err(
            "function-plot expression contains characters outside the allowed grammar".to_string(),
        );
    }
    if !parentheses_balanced(&spec.expression) {
        return Err("function-plot expression has unbalanced parentheses".to_string());
    }

    spec.variables.truncate(MAX_VARIABLES);
    for variable in &mut spec.variables {
        validate_variable(variable)?;
    }

    if let Some([start, end]) = spec.x_range {
        if !start.is_finite() || !end.is_finite() || start >= end {
            // A broken range is recoverable: the renderer falls back to its
            // default window.
            spec.x_range = None;
        }
    }

    spec.annotations.truncate(MAX_ANNOTATIONS);
    spec.annotations.retain_mut(|annotation| {
        annotation.text = truncate(annotation.text.trim(), 200);
        annotation.x.is_finite() && !annotation.text.is_empty()
    });
    Ok(())
}

fn validate_variable(variable: &mut PlotVariable) -> Result<(), String> {
    variable.name = variable.name.trim().to_string();
    if !is_identifier(&variable.name) {
        return Err(format!("invalid variable name {:?}", variable.name));
    }
    variable.label = truncate(variable.label.trim(), 60);
    if !variable.min.is_finite() || !variable.max.is_finite() || variable.min >= variable.max {
        return Err(format!(
            "variable {:?} needs finite min < max",
            variable.name
        ));
    }
    if !variable.step.is_finite() || variable.step <= 0.0 {
        variable.step = (variable.max - variable.min) / 100.0;
    }
    if !variable.default.is_finite() {
        variable.default = variable.min;
    }
    // An out-of-range default is a slip, not an attack: clamp it.
    variable.default = variable.default.clamp(variable.min, variable.max);
    Ok(())
}

fn validate_stepper(spec: &mut StepperSpec) -> Result<(), String> {
    spec.title = truncate(spec.title.trim(), MAX_TITLE_LEN);
    spec.steps.truncate(MAX_STEPS);
    spec.steps.retain_mut(|step| {
        step.title = truncate(step.title.trim(), MAX_TITLE_LEN);
        step.md = truncate(step.md.trim(), MAX_TEXT_LEN);
        !step.md.is_empty()
    });
    if spec.steps.is_empty() {
        return Err("stepper needs at least one non-empty step".to_string());
    }
    Ok(())
}

/// The restricted expression grammar: identifiers, numbers and arithmetic.
/// The frontend evaluator is the real gate; this rejects obvious garbage early
/// and keeps a hostile expression out of persisted sessions.
fn expression_chars_allowed(expression: &str) -> bool {
    expression.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '_' | '+' | '-' | '*' | '/' | '^' | '(' | ')' | ',' | '.' | ' '
            )
    })
}

fn parentheses_balanced(expression: &str) -> bool {
    let mut depth = 0i32;
    for c in expression.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    name.len() <= 32 && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn truncate(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plot_spec() -> Value {
        json!({
            "type": "viz",
            "viz": {
                "kind": "function_plot",
                "title": "SHM",
                "expression": "A * sin(w * x)",
                "variables": [
                    { "name": "A", "label": "Amplitude", "min": 0.5, "max": 3, "step": 0.1, "default": 1 },
                    { "name": "w", "label": "Omega", "min": 0.5, "max": 6, "step": 0.1, "default": 2 }
                ],
                "x_range": [0.0, std::f64::consts::TAU],
                "annotations": [{ "x": 1.57, "text": "peak" }]
            }
        })
    }

    fn stepper_spec() -> Value {
        json!({
            "type": "viz",
            "viz": {
                "kind": "stepper",
                "title": "Derivation",
                "steps": [{ "title": "Step 1", "md": "First." }]
            }
        })
    }

    #[test]
    fn parses_valid_blocks() {
        let raw = json!([
            { "type": "markdown", "md": "Intro" },
            plot_spec(),
            stepper_spec()
        ]);
        let blocks = parse_whiteboard_blocks(Some(&raw));
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn drops_invalid_blocks_but_keeps_valid_ones() {
        let raw = json!([
            { "type": "markdown", "md": "   " },
            { "type": "viz", "viz": { "kind": "unknown-kind" } },
            { "type": "viz", "viz": { "kind": "function_plot", "expression": "alert(1); x" } },
            { "type": "markdown", "md": "kept" }
        ]);
        let blocks = parse_whiteboard_blocks(Some(&raw));
        assert_eq!(blocks.len(), 1);
        assert!(matches!(&blocks[0], WhiteboardBlock::Markdown { md } if md == "kept"));
    }

    #[test]
    fn caps_viz_blocks_per_whiteboard() {
        let raw = json!([plot_spec(), plot_spec(), plot_spec()]);
        let blocks = parse_whiteboard_blocks(Some(&raw));
        assert_eq!(blocks.len(), MAX_VIZ_BLOCKS);
    }

    #[test]
    fn clamps_out_of_range_variable_default() {
        let raw = json!([{
            "type": "viz",
            "viz": {
                "kind": "function_plot",
                "expression": "a * x",
                "variables": [
                    { "name": "a", "min": 1, "max": 2, "step": 0.1, "default": 99 }
                ]
            }
        }]);
        let blocks = parse_whiteboard_blocks(Some(&raw));
        let WhiteboardBlock::Viz {
            viz: VizSpec::FunctionPlot(spec),
        } = &blocks[0]
        else {
            panic!("expected function plot");
        };
        assert_eq!(spec.variables[0].default, 2.0);
    }

    #[test]
    fn rejects_expressions_outside_the_grammar() {
        assert!(validate_viz(&mut VizSpec::FunctionPlot(FunctionPlotSpec {
            title: String::new(),
            expression: "x; fetch('http://evil')".to_string(),
            variables: vec![],
            x_range: None,
            annotations: vec![],
        }))
        .is_err());
        assert!(validate_viz(&mut VizSpec::FunctionPlot(FunctionPlotSpec {
            title: String::new(),
            expression: "sin(x".to_string(),
            variables: vec![],
            x_range: None,
            annotations: vec![],
        }))
        .is_err());
    }

    #[test]
    fn rejects_empty_stepper() {
        assert!(validate_viz(&mut VizSpec::Stepper(StepperSpec {
            title: "t".to_string(),
            steps: vec![],
        }))
        .is_err());
    }

    #[test]
    fn concise_detail_keeps_only_markdown_blocks() {
        let raw = json!([{ "type": "markdown", "md": "text" }, plot_spec()]);
        let blocks = parse_whiteboard_blocks(Some(&raw));
        assert_eq!(blocks.len(), 2);

        let concise = apply_detail(blocks, "concise");
        assert_eq!(concise.len(), 1);
        assert!(matches!(concise[0], WhiteboardBlock::Markdown { .. }));
    }

    #[test]
    fn markdown_block_ignores_blank_text() {
        assert!(markdown_block("   ").is_none());
        assert!(markdown_block("x").is_some());
    }

    #[test]
    fn token_budget_follows_detail_level_without_ever_lowering_the_base() {
        assert_eq!(whiteboard_max_tokens(4096, "concise"), 4096);
        assert_eq!(whiteboard_max_tokens(4096, "standard"), 5120);
        assert_eq!(whiteboard_max_tokens(4096, "detailed"), 6144);
        // A user setting above the headroom cap is never lowered.
        assert_eq!(whiteboard_max_tokens(16000, "detailed"), 16000);
        // Unknown detail values behave like standard.
        assert_eq!(whiteboard_max_tokens(1000, "whatever"), 2024);
    }

    #[test]
    fn truncates_overlong_markdown_safely() {
        let long = "汉".repeat(MAX_TEXT_LEN + 50);
        let block = markdown_block(&long).expect("block");
        let WhiteboardBlock::Markdown { md } = block else {
            panic!("expected markdown");
        };
        assert_eq!(md.chars().count(), MAX_TEXT_LEN);
    }
}
