//! What a command prints, and how a failure is reported in text and in JSON.

use std::io::Write;

use serde_json::{json, Value};

/// Stable machine-readable name of a failure. Never translated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    /// The file is a newer Cardinal format than this build reads.
    Format,
    /// A file could not be read or written, or holds nothing usable.
    Io,
    /// The command line is malformed.
    Usage,
    /// The input text does not parse.
    Parse,
    /// A merge wrote its result but left conflicts in it.
    Conflict,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::Format => "format",
            ErrorCode::Io => "io",
            ErrorCode::Usage => "usage",
            ErrorCode::Parse => "parse",
            ErrorCode::Conflict => "conflict",
        }
    }

    /// 1 for input, I/O and parse errors and merge conflicts, 2 for usage, 3 for a format newer than supported.
    pub fn exit_code(self) -> i32 {
        match self {
            ErrorCode::Io | ErrorCode::Parse | ErrorCode::Conflict => 1,
            ErrorCode::Usage => 2,
            ErrorCode::Format => 3,
        }
    }
}

/// A position in the input text, 1-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: ErrorCode,
    pub message: String,
    pub errors: Vec<Located>,
    pub json: bool,
}

impl Failure {
    pub fn new(code: ErrorCode, message: impl Into<String>, json: bool) -> Self {
        Self {
            code,
            message: message.into(),
            errors: Vec::new(),
            json,
        }
    }

    /// Prints the failure and returns the exit code: JSON on stdout when requested, the human message on stderr.
    pub fn report(&self) -> i32 {
        if self.json {
            write_line(&mut std::io::stdout().lock(), self.to_json());
        }
        write_line(&mut std::io::stderr().lock(), self.human());
        self.code.exit_code()
    }

    fn human(&self) -> String {
        let mut text = self.message.clone();
        for error in &self.errors {
            text.push_str(&format!(
                "\n{}",
                cardinal_i18n::tr!(
                    "interop.dsl.error_at",
                    line = error.line,
                    col = error.col,
                    message = error.message
                )
            ));
        }
        text
    }

    fn to_json(&self) -> Value {
        let mut error = json!({ "code": self.code.as_str(), "message": self.message });
        if !self.errors.is_empty() {
            error["errors"] = self
                .errors
                .iter()
                .map(|e| json!({ "line": e.line, "col": e.col, "message": e.message }))
                .collect();
        }
        json!({ "error": error })
    }
}

/// What a successful command prints.
pub struct Output {
    /// Printed when `--json` was not given. Nothing is printed when it is empty.
    pub text: String,
    /// Printed when `--json` was given.
    pub json: Value,
}

/// Prints a result and returns the exit code.
pub fn finish(result: Result<Output, Failure>, json: bool) -> i32 {
    match result {
        Ok(output) => {
            let mut stdout = std::io::stdout().lock();
            let written = if json {
                writeln!(stdout, "{}", output.json)
            } else if !output.text.is_empty() {
                writeln!(stdout, "{}", output.text)
            } else {
                Ok(())
            };
            if written.is_err() {
                return ErrorCode::Io.exit_code();
            }
            0
        }
        Err(failure) => failure.report(),
    }
}

/// Writes `text` and a newline. A closed pipe is not worth a second report: the exit code already says the command failed.
pub fn write_line(out: &mut impl Write, text: impl std::fmt::Display) {
    // The reader went away; there is nowhere left to say so.
    writeln!(out, "{text}").ok();
}
