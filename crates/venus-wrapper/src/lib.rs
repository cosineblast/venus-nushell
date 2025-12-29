
mod run;

use nu_protocol::{engine::{EngineState, Stack, StateWorkingSet}, Span};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use run::run_command;

use nu_json;

#[cfg(test)]
mod nuon_tests;

#[derive(Serialize, Debug)]
#[serde(tag="type", rename_all="snake_case")]
enum NushellResult {
    Success { value_json: String },
    Failure { error_json: String },
    SerializeFailure
}

fn run(input: String) -> NushellResult {
    let span: Span = Span::new(0, input.len());

    let result = run_command(input.as_str(), Some(span))
        .and_then(|value| nu_command::value_to_json_value(&EngineState::default(), &value, span, false));

    match result {
        Ok(value) => {
            if let Ok(json) = nu_json::to_string_raw(&value) {
                NushellResult::Success { value_json: json }
            } else {
                NushellResult::SerializeFailure
            }
        },
        Err(err) => {
            let engine = EngineState::default();
            let working_set = StateWorkingSet::new(&engine);
            let stack = Stack::new();
            
            if let Ok(json) = nu_json::to_string(&err.into_full_value(&working_set, &stack, span)) {
                NushellResult::Failure { error_json: json }
            } else {
                NushellResult::SerializeFailure
            }
        },
    }
}

#[wasm_bindgen]
pub fn execute(input: String) -> Result<JsValue, JsValue>  {
    let result = run(input);

    if let Ok(output) = serde_wasm_bindgen::to_value(&result) {
        return Ok(output);
    } else {
        return Ok(JsValue::from_str("ouchie"))
    }

}


#[cfg(test)]
mod tests {
    use wasm_bindgen_test::wasm_bindgen_test;

    use crate::run;

    #[test]
    #[wasm_bindgen_test]
    fn basic_commands_works() {
        let result = run("[(4 + 4), 7] | math max".to_string());

        match result {
            crate::NushellResult::Success { value_json } => {
                assert_eq!(value_json, "8");
            },
            err => {
                panic!("Expected sucesss nushell result, got {:?}", err)
            }
        }
    }

    #[test]
    #[wasm_bindgen_test]
    fn random_works() {
        let result = run("random float".to_string());

        match result {
            crate::NushellResult::Success { .. } => { },
            err => {
                panic!("Expected sucesss nushell result, got {:?}", err)
            }
        }
    }
}
