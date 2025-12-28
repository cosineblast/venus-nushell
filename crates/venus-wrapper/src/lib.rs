
mod run;

use nu_protocol::{engine::{EngineState, Stack, StateWorkingSet}, Span};
use serde::Serialize;
use wasm_bindgen::prelude::*;
use run::run_command;

use nu_json;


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
    use chrono::DateTime;
    use nu_protocol::{
        IntRange, Range, Span, Value,
        ast::{CellPath, PathMember, RangeInclusion},
        casing::Casing,
        engine::EngineState,
        record,
    };
    use wasm_bindgen_test::wasm_bindgen_test;

    use crate::{run, run_command};
    use nuon::{ToStyle, to_nuon};


    #[test]
    fn runs_arithmetic() {
        let engine_state = EngineState::new();

        let value = run_command("9 + 10", None).unwrap();

        assert_eq!(
            to_nuon(&engine_state, &value, ToStyle::Default, None, false).unwrap(),
            "19"
        );
    }

    #[test]
    fn runs_commands() {
        let engine_state = EngineState::new();

        let value = run_command("[1, 2] | math max", None).unwrap();

        assert_eq!(
            to_nuon(&engine_state, &value, ToStyle::Default, None, false).unwrap(),
            "2"
        );
    }

    /// test something of the form
    /// ```nushell
    /// $v | from nuon | to nuon | $in == $v
    /// ```
    ///
    /// an optional "middle" value can be given to test what the value is between `from nuon` and
    /// `to nuon`.
    fn nuon_end_to_end(input: &str, middle: Option<Value>) {
        let engine_state = EngineState::new();
        let val = run_command(input, None).unwrap();
        if let Some(m) = middle {
            assert_eq!(val, m);
        }
        assert_eq!(
            to_nuon(&engine_state, &val, ToStyle::Default, None, false).unwrap(),
            input
        );
    }

    #[test]
    fn list_of_numbers() {
        nuon_end_to_end(
            "[1, 2, 3]",
            Some(Value::test_list(vec![
                Value::test_int(1),
                Value::test_int(2),
                Value::test_int(3),
            ])),
        );
    }

    #[test]
    fn list_of_strings() {
        nuon_end_to_end(
            "[abc, xyz, def]",
            Some(Value::test_list(vec![
                Value::test_string("abc"),
                Value::test_string("xyz"),
                Value::test_string("def"),
            ])),
        );
    }

    #[test]
    fn table() {
        nuon_end_to_end(
            "[[my, columns]; [abc, xyz], [def, ijk]]",
            Some(Value::test_list(vec![
                Value::test_record(record!(
                    "my" => Value::test_string("abc"),
                    "columns" => Value::test_string("xyz")
                )),
                Value::test_record(record!(
                    "my" => Value::test_string("def"),
                    "columns" => Value::test_string("ijk")
                )),
            ])),
        );
    }

    #[test]
    fn run_command_illegal_table() {
        assert!(
            run_command("[[repeated repeated]; [abc, xyz], [def, ijk]]", None)
                .unwrap_err()
                .to_string()
                .contains("Record field or table column used twice: repeated")
        );
    }

    #[test]
    fn bool() {
        nuon_end_to_end("false", Some(Value::test_bool(false)));
    }

    #[test]
    fn escaping() {
        nuon_end_to_end(r#""hello\"world""#, None);
    }

    #[test]
    fn escaping2() {
        nuon_end_to_end(r#""hello\\world""#, None);
    }

    #[test]
    fn escaping3() {
        nuon_end_to_end(
            r#"[hello\\world]"#,
            Some(Value::test_list(vec![Value::test_string(
                r#"hello\\world"#,
            )])),
        );
    }

    #[test]
    fn escaping4() {
        nuon_end_to_end(r#"["hello\"world"]"#, None);
    }

    #[test]
    fn escaping5() {
        nuon_end_to_end(r#"{s: "hello\"world"}"#, None);
    }

    #[test]
    fn negative_int() {
        nuon_end_to_end("-1", Some(Value::test_int(-1)));
    }

    #[test]
    fn records() {
        nuon_end_to_end(
            r#"{name: "foo bar", age: 100, height: 10}"#,
            Some(Value::test_record(record!(
                    "name" => Value::test_string("foo bar"),
                    "age" => Value::test_int(100),
                    "height" => Value::test_int(10),
            ))),
        );
    }

    #[test]
    fn range() {
        nuon_end_to_end(
            "1..42",
            Some(Value::test_range(Range::IntRange(
                IntRange::new(
                    Value::test_int(1),
                    Value::test_int(2),
                    Value::test_int(42),
                    RangeInclusion::Inclusive,
                    Span::unknown(),
                )
                .unwrap(),
            ))),
        );
    }

    #[test]
    fn filesize() {
        nuon_end_to_end("1024b", Some(Value::test_filesize(1024)));
        assert_eq!(run_command("1kib", None).unwrap(), Value::test_filesize(1024));
    }

    #[test]
    fn duration() {
        nuon_end_to_end("60000000000ns", Some(Value::test_duration(60_000_000_000)));
    }

    #[test]
    fn to_nuon_datetime() {
        nuon_end_to_end(
            "1970-01-01T00:00:00+00:00",
            Some(Value::test_date(DateTime::UNIX_EPOCH.into())),
        );
    }

    #[test]
    fn binary() {
        nuon_end_to_end(
            "0x[ABCDEF]",
            Some(Value::test_binary(vec![0xab, 0xcd, 0xef])),
        );
    }

    #[test]
    fn read_sample_data() {
        assert_eq!(
            run_command(
                include_str!("../../../tests/fixtures/formats/sample.nuon"),
                None,
            )
            .unwrap(),
            Value::test_list(vec![
                Value::test_list(vec![
                    Value::test_record(record!(
                        "a" => Value::test_int(1),
                        "nuon" => Value::test_int(2),
                        "table" => Value::test_int(3)
                    )),
                    Value::test_record(record!(
                        "a" => Value::test_int(4),
                        "nuon" => Value::test_int(5),
                        "table" => Value::test_int(6)
                    )),
                ]),
                Value::test_filesize(100 * 1024),
                Value::test_duration(100 * 1_000_000_000),
                Value::test_bool(true),
                Value::test_record(record!(
                    "name" => Value::test_string("Bobby"),
                    "age" => Value::test_int(99)
                ),),
                Value::test_binary(vec![0x11, 0xff, 0xee, 0x1f]),
            ])
        );
    }


    #[test]
    fn to_nuon_quotes_empty_string_in_list() {
        nuon_end_to_end(
            r#"[""]"#,
            Some(Value::test_list(vec![Value::test_string("")])),
        );
    }

    #[test]
    fn to_nuon_quotes_empty_string_in_table() {
        nuon_end_to_end(
            "[[a, b]; [\"\", la], [le, lu]]",
            Some(Value::test_list(vec![
                Value::test_record(record!(
                    "a" => Value::test_string(""),
                    "b" => Value::test_string("la"),
                )),
                Value::test_record(record!(
                    "a" => Value::test_string("le"),
                    "b" => Value::test_string("lu"),
                )),
            ])),
        );
    }

    #[test]
    fn cell_path() {
        nuon_end_to_end(
            r#"$.foo.bar.0"#,
            Some(Value::test_cell_path(CellPath {
                members: vec![
                    PathMember::string(
                        "foo".to_string(),
                        false,
                        Casing::Sensitive,
                        Span::new(2, 5),
                    ),
                    PathMember::string(
                        "bar".to_string(),
                        false,
                        Casing::Sensitive,
                        Span::new(6, 9),
                    ),
                    PathMember::int(0, false, Span::new(10, 11)),
                ],
            })),
        );
    }

    #[test]
    fn quotes_some_strings_necessarily() {
        nuon_end_to_end(
            r#"["true", "false", "null", "NaN", "NAN", "nan", "+nan", "-nan", "inf", "+inf", "-inf", "INF", "Infinity", "+Infinity", "-Infinity", "INFINITY", "+19.99", "-19.99", "19.99b", "19.99kb", "19.99mb", "19.99gb", "19.99tb", "19.99pb", "19.99eb", "19.99zb", "19.99kib", "19.99mib", "19.99gib", "19.99tib", "19.99pib", "19.99eib", "19.99zib", "19ns", "19us", "19ms", "19sec", "19min", "19hr", "19day", "19wk", "-11.0..-15.0", "11.0..-15.0", "-11.0..15.0", "-11.0..<-15.0", "11.0..<-15.0", "-11.0..<15.0", "-11.0..", "11.0..", "..15.0", "..-15.0", "..<15.0", "..<-15.0", "2000-01-01", "2022-02-02T14:30:00", "2022-02-02T14:30:00+05:00", ", ", "", "&&"]"#,
            None,
        );
    }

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
