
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

#[wasm_bindgen]
pub fn is_valid_literal(literal_text: &str, literal_type: &str) -> bool {

    let engine = EngineState::default();
    let mut working_set = StateWorkingSet::new(&engine);

    let file_id = working_set.add_file("source".to_string(), literal_text.as_bytes());
    let span = working_set.get_span_for_file(file_id);

    match literal_type {
        "int" => { nu_parser::parse_int(&mut working_set, span); },
        "float" => { nu_parser::parse_float(&mut working_set, span); },
        "string" => { nu_parser::parse_string(&mut working_set, span); },
        "duration" => { nu_parser::parse_duration(&mut working_set, span); },
        "filesize" => { nu_parser::parse_filesize(&mut working_set, span); },
        "boolean" => return literal_text == "true" || literal_text == "false",
        "datetime" => { nu_parser::parse_datetime(&mut working_set, span); },

        // TODO: consider returning enum and indicate this as an error
        _ => return false
    };

    
    if let Some(_) = working_set.parse_errors.first() {
        return false;
    }

    return true;
}


#[cfg(test)]
mod tests {
    use wasm_bindgen_test::wasm_bindgen_test;

    use crate::{is_valid_literal, run};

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

    #[test]
    #[wasm_bindgen_test]
    fn parser_works() {
        assert!(is_valid_literal("123", "int"));
        assert!(is_valid_literal("456", "int"));
        assert!(is_valid_literal("-123", "int"));
        assert!(is_valid_literal("0x14", "int"));
        assert!(is_valid_literal("0o14", "int"));
        assert!(!is_valid_literal("3.14", "int"));
        assert!(!is_valid_literal("abc", "int"));
        assert!(!is_valid_literal("", "int"));

        assert!(is_valid_literal("123.0", "float"));
        assert!(is_valid_literal("456.13", "float"));
        assert!(is_valid_literal("-123", "float"));
        assert!(is_valid_literal("-123.4", "float"));
        assert!(is_valid_literal("1e10", "float"));
        assert!(is_valid_literal("3.14", "float"));
        assert!(is_valid_literal("1", "float"));
        assert!(!is_valid_literal("abc", "float"));
        assert!(!is_valid_literal("", "float"));

        assert!(is_valid_literal(r#"abc"#, "string"));
        assert!(is_valid_literal(r#"def"#, "string"));
        assert!(is_valid_literal(r#"beep"#, "string"));
        assert!(is_valid_literal(r#"boop"#, "string"));
        assert!(is_valid_literal(r#"'beep boop'"#, "string"));

        assert!(is_valid_literal(r#"10sec"#, "duration"));
        assert!(!is_valid_literal(r#"123"#, "duration"));

        assert!(is_valid_literal(r#"123mb"#, "filesize"));
        assert!(is_valid_literal(r#"123kb"#, "filesize"));
        assert!(!is_valid_literal(r#"123"#, "filesize"));

        assert!(is_valid_literal("true", "boolean"));
        assert!(is_valid_literal("false", "boolean"));
        assert!(!is_valid_literal("123", "boolean"));
        assert!(!is_valid_literal("3.14", "boolean"));
        assert!(!is_valid_literal("", "boolean"));

        assert!(is_valid_literal(r#"2020-01-01"#, "datetime"));
        assert!(!is_valid_literal(r#"abc"#, "datetime"));

        // TODO: investigate why these are parsed correctly
        // assert!(!is_valid_literal("\"", "string"));
        // assert!(!is_valid_literal("\'", "string"));
    }
}
