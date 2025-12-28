use nu_engine;
use nu_protocol::{
    debugger::WithoutDebug, engine::{EngineState, Stack, StateWorkingSet}, CompileError, PipelineData, ShellError, Span, Value
};

/// Execute a string containing a nushell pipeline and return a value
///
/// This function returns an error if more than one pipeline is represented in the given source.
pub fn run_command(input: &str, span: Option<Span>) -> Result<Value, ShellError> {
    let engine_state = EngineState::default();
    
    let engine_state = nu_cmd_lang::add_default_context(engine_state);
    let mut engine_state = nu_command::add_shell_command_context(engine_state);
    
    // NOTE: the parser needs `$env.PWD` to be set, that's a know _API issue_ with the
    // [`EngineState`]
    engine_state.add_env_var("PWD".to_string(), Value::string("", Span::unknown()));
    let mut working_set = StateWorkingSet::new(&engine_state);

    let block = nu_parser::parse(&mut working_set, None, input.as_bytes(), false);

    if let Some(pipeline) = block.pipelines.get(1) {
        if let Some(element) = pipeline.elements.first() {
            return Err(ShellError::GenericError {
                error: "error when loading nushell source".into(),
                msg: "could not load nushell source".into(),
                span,
                help: None,
                inner: vec![ShellError::OutsideSpannedLabeledError {
                    src: input.to_string(),
                    error: "error when loading".into(),
                    msg: "excess pipelines when loading".into(),
                    span: element.expr.span,
                }],
            });
        } else {
            return Err(ShellError::GenericError {
                error: "error when loading nushell source".into(),
                msg: "could not load nushell source".into(),
                span,
                help: None,
                inner: vec![ShellError::GenericError {
                    error: "error when loading".into(),
                    msg: "excess pielines when loading".into(),
                    span,
                    help: None,
                    inner: vec![],
                }],
            });
        }
    }

    if let Some(err) = working_set.parse_errors.first() {
        return Err(ShellError::GenericError {
            error: "error when parsing nushell source".into(),
            msg: "could not parse nushell source".into(),
            span,
            help: None,
            inner: vec![ShellError::OutsideSpannedLabeledError {
                src: input.to_string(),
                error: "error when parsing".into(),
                msg: err.to_string(),
                span: err.span(),
            }],
        });
    }

    if let Some(err) = working_set.compile_errors.first() {
        return Err(ShellError::GenericError {
            error: "error when compiling nushell code".into(),
            msg: "could not parse nushell source".into(),
            span,
            help: None,
            inner: vec![ShellError::OutsideSpannedLabeledError {
                src: input.to_string(),
                error: "error when compiling".into(),
                msg: err.to_string(),
                span: compile_error_span(err).unwrap_or(Span::unknown()),
            }],
        });
    }


    // from nu-cli:
    engine_state.merge_delta(working_set.render())?;

    // from nu-cli:
    // engine_state.set_startup_time(entire_start_time.elapsed().as_nanos() as i64);

    let mut stack = Stack::default();
    let input = PipelineData::empty();

    let result = nu_engine::eval_block::<WithoutDebug>(&engine_state, &mut stack, &block, input)?;
    let data = result.body;
    let value = data.into_value(span.unwrap_or(Span::unknown()))?;

    Ok(value)
}

fn compile_error_span(error: &CompileError) -> Option<Span> {
    match error {
        CompileError::RegisterOverflow { block_span } => *block_span,
        CompileError::RegisterUninitialized { .. } => None,
        CompileError::RegisterUninitializedWhilePushingInstruction { span, .. } => Some(*span),
        CompileError::DataOverflow { block_span } => *block_span,
        CompileError::FileOverflow { block_span } => *block_span,
        CompileError::InvalidRedirectMode { span, .. } => Some(*span),
        CompileError::Garbage { span, .. } => Some(*span),
        CompileError::UnsupportedOperatorExpression { span, .. } => Some(*span),
        CompileError::AccessEnvByInt { span, .. } => Some(*span),
        CompileError::InvalidKeywordCall { span, .. } => Some(*span),
        CompileError::SetBranchTargetOfNonBranchInstruction { span, .. } => Some(*span),
        CompileError::RunExternalNotFound { span, .. } => Some(*span),
        CompileError::AssignmentRequiresVar { span, .. } => Some(*span),
        CompileError::AssignmentRequiresMutableVar { span, .. } => Some(*span),
        CompileError::AutomaticEnvVarSetManually { span, .. } => Some(*span),
        CompileError::CannotReplaceEnv { span, .. } => Some(*span),
        CompileError::UnexpectedExpression { span, .. } => Some(*span),
        CompileError::MissingRequiredDeclaration { span, .. } => Some(*span),
        CompileError::InvalidLiteral { span, .. } => Some(*span),
        CompileError::NotInATry { span, .. } => *span,
        CompileError::NotInALoop { span, .. } => *span,
        CompileError::IncoherentLoopState { block_span } => *block_span,
        CompileError::UndefinedLabel { span, .. } => *span,
    }
}


