
mod run;

use nu_command::value_to_json_value;
use nu_protocol::{engine::{EngineState, Stack, StateWorkingSet}, format_cli_error, record, ShellError, Span, Value};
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
            
            let value = error_into_full_value(err, &working_set, &stack, span);

            // we use serialize-values as true here, because caller code won't generally try
            // to treat this as parseable thing, so it reduces the chances of a serialization failure
            // when serializing an error

            if let Ok(value) = value_to_json_value(&EngineState::default(), &value, span, true) &&
               let Ok(json) = nu_json::to_string_raw(&value) {
                NushellResult::Failure { error_json: json }
            } else {
                NushellResult::SerializeFailure
            }
        },
    }
}

    fn error_into_full_value(
        error: ShellError,
        working_set: &StateWorkingSet,
        stack: &Stack,
        span: Span,
    ) -> Value {
        let exit_code = error.external_exit_code();

        let mut record = record! {
            "msg" => Value::string(error.to_string(), span),
            "debug" => Value::string(format!("{error:?}"), span),
            "rendered" => Value::string(format_cli_error(Some(stack), working_set, &error, Some("nu::shell::error")), span),
            //"json" => Value::string(serde_json::to_string(&error).expect("Could not serialize error"), span),
        };

        if let Some(code) = exit_code {
            record.push("exit_code", Value::int(code.item.into(), code.span));
        }

        Value::record(record, span)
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

    #[test]
    #[wasm_bindgen_test]
    fn failure_works() {
        let result = run("wawacat 123".to_string());

        match result {
            crate::NushellResult::Failure { .. } => { },
            success => {
                panic!("Expected failure result, got {:?}", success)
            }
        }
    }
}
