//! Parses the command line into a [`Command`] without touching the file system or the GUI.

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Nothing for the command line to do: the arguments, if any, are files to open in the window.
    Gui,
    Run {
        command: Command,
        json: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Version,
    Check,
    Export {
        format: ExportFormat,
        input: String,
        output: String,
        arrange: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Png,
    Svg,
    Pdf,
}

/// A malformed command line. The text is already translated.
#[derive(Debug, PartialEq, Eq)]
pub struct UsageError {
    pub message: String,
    pub json: bool,
}

fn usage(message: String, json: bool) -> UsageError {
    UsageError { message, json }
}

/// Parses `args`, the arguments after the program name.
///
/// An argument that starts with `-` is an option and must be known; anything else is a positional. A command line
/// with no option opens the window.
pub fn parse(args: &[String]) -> Result<Parsed, UsageError> {
    let json = args.iter().any(|a| a == "--json");
    let mut arrange = false;
    let mut mode: Option<Mode> = None;
    let mut positional: Vec<&String> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => {}
            "--arrange" | "--organizar" => arrange = true,
            "--version" => mode = Some(Mode::Version),
            "--check" => mode = Some(Mode::Check),
            "--png" => mode = Some(Mode::Export(ExportFormat::Png)),
            "--svg" => mode = Some(Mode::Export(ExportFormat::Svg)),
            "--pdf" => mode = Some(Mode::Export(ExportFormat::Pdf)),
            option if option.len() > 1 && option.starts_with('-') => {
                return Err(usage(
                    cardinal_i18n::tr!("cli.usage.unknown_option", option = option),
                    json,
                ));
            }
            _ => positional.push(arg),
        }
    }
    let command = match mode {
        None => return Ok(Parsed::Gui),
        Some(Mode::Version) => Command::Version,
        Some(Mode::Check) => Command::Check,
        Some(Mode::Export(format)) => {
            let [input, output] = positional.as_slice() else {
                return Err(usage(
                    cardinal_i18n::tr!("cli.usage.export_files").to_string(),
                    json,
                ));
            };
            Command::Export {
                format,
                input: (*input).clone(),
                output: (*output).clone(),
                arrange,
            }
        }
    };
    Ok(Parsed::Run { command, json })
}

enum Mode {
    Version,
    Check,
    Export(ExportFormat),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Parsed, UsageError> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        parse(&args)
    }

    #[test]
    fn no_arguments_open_the_window() {
        assert_eq!(parsed(&[]), Ok(Parsed::Gui));
    }

    #[test]
    fn a_file_argument_opens_the_window() {
        assert_eq!(parsed(&["model.cardinal"]), Ok(Parsed::Gui));
    }

    #[test]
    fn version_asks_for_json_only_when_told_to() {
        assert_eq!(
            parsed(&["--version"]),
            Ok(Parsed::Run {
                command: Command::Version,
                json: false
            })
        );
        assert_eq!(
            parsed(&["--version", "--json"]),
            Ok(Parsed::Run {
                command: Command::Version,
                json: true
            })
        );
    }

    #[test]
    fn check_is_a_command() {
        assert_eq!(
            parsed(&["--check"]),
            Ok(Parsed::Run {
                command: Command::Check,
                json: false
            })
        );
    }

    #[test]
    fn the_old_export_form_still_parses() {
        assert_eq!(
            parsed(&["--png", "in.cardinal", "out.png"]),
            Ok(Parsed::Run {
                command: Command::Export {
                    format: ExportFormat::Png,
                    input: "in.cardinal".into(),
                    output: "out.png".into(),
                    arrange: false,
                },
                json: false
            })
        );
    }

    #[test]
    fn arrange_can_come_before_or_after_the_files() {
        for args in [
            ["--svg", "--arrange", "a.mmd", "a.svg"],
            ["--svg", "a.mmd", "a.svg", "--arrange"],
        ] {
            let Ok(Parsed::Run {
                command: Command::Export { arrange, .. },
                ..
            }) = parsed(&args)
            else {
                panic!("not an export: {args:?}");
            };
            assert!(arrange);
        }
    }

    #[test]
    fn the_portuguese_spelling_of_arrange_is_accepted() {
        assert!(matches!(
            parsed(&["--pdf", "--organizar", "a.cardinal", "a.pdf"]),
            Ok(Parsed::Run {
                command: Command::Export { arrange: true, .. },
                ..
            })
        ));
    }

    #[test]
    fn export_without_both_files_is_a_usage_error() {
        assert!(parsed(&["--png", "only-input.cardinal"]).is_err());
        assert!(parsed(&["--png", "a", "b", "c"]).is_err());
    }

    #[test]
    fn an_unknown_option_is_a_usage_error_instead_of_opening_the_window() {
        let error = parsed(&["--bogus"]).expect_err("unknown option");
        assert!(error.message.contains("--bogus"));
        assert!(!error.json);
    }

    #[test]
    fn a_usage_error_remembers_that_json_was_requested() {
        assert!(parsed(&["--bogus", "--json"]).expect_err("unknown").json);
    }

    #[test]
    fn a_lone_dash_is_a_positional() {
        assert_eq!(parsed(&["-"]), Ok(Parsed::Gui));
    }
}
