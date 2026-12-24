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
        from: Option<String>,
        output: String,
        diagram: Option<usize>,
        arrange: bool,
    },
    Apply {
        input: String,
        from: Option<String>,
        text: String,
        output: String,
        diagram: Option<usize>,
    },
    ImportRepo {
        folder: String,
        output: String,
    },
    Describe {
        input: String,
        from: Option<String>,
        diagram: Option<usize>,
    },
    Convert {
        input: String,
        from: Option<String>,
        output: String,
        arrange: bool,
        /// Code to write instead of a `.cardinal` file.
        to: Option<String>,
        rows: Option<usize>,
        diagram: Option<usize>,
    },
    MergeDriver {
        base: String,
        ours: String,
        theirs: String,
        /// Where the result goes instead of over `ours`.
        output: Option<String>,
    },
    Diff {
        old: String,
        new: String,
        format: DiffFormat,
        output: Option<String>,
        diagram: Option<usize>,
    },
    /// `diff --textconv`: the summary of one file that git compares.
    Textconv {
        input: String,
    },
    GitSetup {
        write: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffFormat {
    Text,
    Json,
    Svg,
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

fn usage(message: impl Into<String>, json: bool) -> UsageError {
    UsageError {
        message: message.into(),
        json,
    }
}

enum Mode {
    Version,
    Check,
    Export(ExportFormat),
}

/// The options that take the next argument as their value, which may itself be spelled `--json`.
const VALUE_OPTIONS: [&str; 8] = [
    "--from",
    "--text",
    "-o",
    "--output",
    "--diagram",
    "--to",
    "--rows",
    "--format",
];

/// Whether `--json` is given as an option, not as the value of another one.
fn json_requested(args: &[String]) -> bool {
    let mut is_value = false;
    for arg in args {
        if is_value {
            is_value = false;
        } else if arg == "--json" {
            return true;
        } else {
            is_value = VALUE_OPTIONS.contains(&arg.as_str());
        }
    }
    false
}

/// Parses `args`, the arguments after the program name.
///
/// An argument that starts with `-` is an option and must be known; anything else is a positional. A command line
/// that names no command opens the window.
pub fn parse(args: &[String]) -> Result<Parsed, UsageError> {
    let json = json_requested(args);
    let mut arrange = false;
    let mut textconv = false;
    let mut write = false;
    let mut format: Option<DiffFormat> = None;
    let mut mode: Option<Mode> = None;
    let mut diagram: Option<usize> = None;
    let mut from: Option<String> = None;
    let mut to: Option<String> = None;
    let mut rows: Option<usize> = None;
    let mut output: Option<String> = None;
    let mut text: Option<String> = None;
    let mut positional: Vec<&String> = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |option: &str| {
            rest.next().ok_or_else(|| {
                usage(
                    cardinal_i18n::tr!("cli.usage.missing_value", option = option),
                    json,
                )
            })
        };
        match arg.as_str() {
            "--json" => {}
            "--arrange" | "--organizar" => arrange = true,
            "--version" => mode = Some(Mode::Version),
            "--check" => mode = Some(Mode::Check),
            "--png" => mode = Some(Mode::Export(ExportFormat::Png)),
            "--svg" => mode = Some(Mode::Export(ExportFormat::Svg)),
            "--pdf" => mode = Some(Mode::Export(ExportFormat::Pdf)),
            "--textconv" => textconv = true,
            "--write" => write = true,
            "--format" => {
                format = Some(match value("--format")?.as_str() {
                    "text" => DiffFormat::Text,
                    "json" => DiffFormat::Json,
                    "svg" => DiffFormat::Svg,
                    other => {
                        return Err(usage(
                            cardinal_i18n::tr!("cli.usage.unknown_format", value = other),
                            json,
                        ))
                    }
                });
            }
            "--from" => from = Some(value("--from")?.clone()),
            "--text" => text = Some(value("--text")?.clone()),
            "--to" => to = Some(value("--to")?.clone()),
            "--rows" => {
                let text = value("--rows")?;
                rows = Some(text.parse().map_err(|_| {
                    usage(
                        cardinal_i18n::tr!("cli.usage.bad_number", option = "--rows", value = text),
                        json,
                    )
                })?);
            }
            "-o" | "--output" => output = Some(value("-o")?.clone()),
            "--diagram" => {
                let text = value("--diagram")?;
                diagram = Some(text.parse().map_err(|_| {
                    usage(
                        cardinal_i18n::tr!(
                            "cli.usage.bad_number",
                            option = "--diagram",
                            value = text
                        ),
                        json,
                    )
                })?);
            }
            option if option.len() > 1 && option.starts_with('-') => {
                return Err(usage(
                    cardinal_i18n::tr!("cli.usage.unknown_option", option = option),
                    json,
                ));
            }
            _ => positional.push(arg),
        }
    }
    if matches!(mode, Some(Mode::Export(_)))
        && positional.first().is_some_and(|p| p.as_str() == "export")
    {
        positional.remove(0);
    }
    let command = match (mode, positional.as_slice()) {
        (Some(Mode::Version), _) => Command::Version,
        (Some(Mode::Check), _) => Command::Check,
        (Some(Mode::Export(format)), [input, legacy_output @ ..]) => {
            let output = match (legacy_output, output) {
                ([legacy], None) => (*legacy).clone(),
                ([], Some(output)) => output,
                _ => return Err(usage(cardinal_i18n::tr!("cli.usage.export_files"), json)),
            };
            Command::Export {
                format,
                input: (*input).clone(),
                from,
                output,
                diagram,
                arrange,
            }
        }
        (Some(Mode::Export(_)), _) => {
            return Err(usage(cardinal_i18n::tr!("cli.usage.export_files"), json))
        }
        (None, [name, rest @ ..]) if name.as_str() == "import-repo" => match (rest, output) {
            ([folder], Some(output)) => Command::ImportRepo {
                folder: (*folder).clone(),
                output,
            },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.import_repo"), json)),
        },
        (None, [name, rest @ ..]) if name.as_str() == "describe" => match rest {
            [input] => Command::Describe {
                input: (*input).clone(),
                from,
                diagram,
            },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.describe"), json)),
        },
        (None, [name, rest @ ..]) if name.as_str() == "apply" => match (rest, text, output) {
            ([input], Some(text), Some(output)) => Command::Apply {
                input: (*input).clone(),
                from,
                text,
                output,
                diagram,
            },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.apply"), json)),
        },
        (None, [name, rest @ ..]) if name.as_str() == "convert" => match (rest, output) {
            ([input], Some(output)) => Command::Convert {
                input: (*input).clone(),
                from,
                output,
                arrange,
                to,
                rows,
                diagram,
            },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.convert"), json)),
        },
        (None, [name, rest @ ..]) if name.as_str() == "merge-driver" => match rest {
            [base, ours, theirs] => Command::MergeDriver {
                base: (*base).clone(),
                ours: (*ours).clone(),
                theirs: (*theirs).clone(),
                output,
            },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.merge_driver"), json)),
        },
        (None, [name, rest @ ..]) if name.as_str() == "diff" => match (rest, textconv) {
            ([input], true) => Command::Textconv {
                input: (*input).clone(),
            },
            ([old, new], false) => Command::Diff {
                old: (*old).clone(),
                new: (*new).clone(),
                format: format.unwrap_or(DiffFormat::Text),
                output,
                diagram,
            },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.diff"), json)),
        },
        (None, [name, rest @ ..]) if name.as_str() == "git-setup" => match rest {
            [] => Command::GitSetup { write },
            _ => return Err(usage(cardinal_i18n::tr!("cli.usage.git_setup"), json)),
        },
        (None, _) => return Ok(Parsed::Gui),
    };
    Ok(Parsed::Run { command, json })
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
                    from: None,
                    output: "out.png".into(),
                    diagram: None,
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
    fn json_as_the_value_of_another_option_is_not_the_flag() {
        let error = parsed(&["describe", "a.cardinal", "--from", "--json", "--bogus"])
            .expect_err("unknown");
        assert!(!error.json);
        let error = parsed(&["describe", "a.cardinal", "--json", "--bogus"]).expect_err("unknown");
        assert!(error.json);
    }

    #[test]
    fn a_usage_error_remembers_that_json_was_requested() {
        assert!(parsed(&["--bogus", "--json"]).expect_err("unknown").json);
    }

    #[test]
    fn a_lone_dash_is_a_positional() {
        assert_eq!(parsed(&["-"]), Ok(Parsed::Gui));
    }

    #[test]
    fn describe_takes_a_file_a_diagram_index_and_a_source_format() {
        assert_eq!(
            parsed(&["describe", "a.cardinal", "--diagram", "2", "--json"]),
            Ok(Parsed::Run {
                command: Command::Describe {
                    input: "a.cardinal".into(),
                    from: None,
                    diagram: Some(2),
                },
                json: true
            })
        );
        assert!(matches!(
            parsed(&["describe", "-", "--from", "cardinal"]),
            Ok(Parsed::Run {
                command: Command::Describe { from: Some(_), .. },
                ..
            })
        ));
    }

    #[test]
    fn describe_without_exactly_one_input_is_a_usage_error() {
        assert!(parsed(&["describe"]).is_err());
        assert!(parsed(&["describe", "a", "b"]).is_err());
    }

    #[test]
    fn an_option_missing_its_value_is_a_usage_error() {
        assert!(parsed(&["describe", "a.cardinal", "--diagram"]).is_err());
    }

    #[test]
    fn a_diagram_index_that_is_not_a_number_is_a_usage_error() {
        let error = parsed(&["describe", "a.cardinal", "--diagram", "x"]).expect_err("bad index");
        assert!(error.message.contains('x'));
    }

    #[test]
    fn convert_takes_an_input_and_an_output() {
        assert_eq!(
            parsed(&["convert", "a.sql", "--from", "sql", "-o", "-"]),
            Ok(Parsed::Run {
                command: Command::Convert {
                    input: "a.sql".into(),
                    from: Some("sql".into()),
                    output: "-".into(),
                    arrange: false,
                    to: None,
                    rows: None,
                    diagram: None,
                },
                json: false,
            })
        );
    }

    #[test]
    fn import_repo_takes_a_folder_and_an_output() {
        assert_eq!(
            parsed(&["import-repo", "src", "-o", "p.cardinal"]),
            Ok(Parsed::Run {
                command: Command::ImportRepo {
                    folder: "src".into(),
                    output: "p.cardinal".into(),
                },
                json: false,
            })
        );
        assert!(parsed(&["import-repo", "src"]).is_err());
    }

    #[test]
    fn convert_without_an_output_is_a_usage_error() {
        assert!(parsed(&["convert", "a.sql"]).is_err());
    }

    #[test]
    fn export_reads_standard_input_and_one_diagram() {
        assert_eq!(
            parsed(&[
                "export",
                "-",
                "--svg",
                "--from",
                "cardinal",
                "--diagram",
                "1",
                "-o",
                "-"
            ]),
            Ok(Parsed::Run {
                command: Command::Export {
                    format: ExportFormat::Svg,
                    input: "-".into(),
                    from: Some("cardinal".into()),
                    output: "-".into(),
                    diagram: Some(1),
                    arrange: false,
                },
                json: false,
            })
        );
    }

    #[test]
    fn the_git_commands_parse() {
        let command = |args: &[&str]| match parsed(args) {
            Ok(Parsed::Run { command, .. }) => Some(command),
            _ => None,
        };
        assert_eq!(
            command(&["merge-driver", "o", "a", "b"]),
            Some(Command::MergeDriver {
                base: "o".into(),
                ours: "a".into(),
                theirs: "b".into(),
                output: None,
            })
        );
        assert_eq!(
            command(&["diff", "a", "b", "--format", "svg", "-o", "d.svg"]),
            Some(Command::Diff {
                old: "a".into(),
                new: "b".into(),
                format: DiffFormat::Svg,
                output: Some("d.svg".into()),
                diagram: None,
            })
        );
        assert_eq!(
            command(&["diff", "--textconv", "a"]),
            Some(Command::Textconv { input: "a".into() })
        );
        assert_eq!(
            command(&["git-setup", "--write"]),
            Some(Command::GitSetup { write: true })
        );
        assert!(parsed(&["merge-driver", "o", "a"]).is_err());
        assert!(parsed(&["diff", "a"]).is_err());
        assert!(parsed(&["diff", "a", "b", "--format", "pdf"]).is_err());
    }

    #[test]
    fn apply_needs_text_and_an_output() {
        assert!(matches!(
            parsed(&["apply", "a.cardinal", "--text", "t.txt", "-o", "-"]),
            Ok(Parsed::Run {
                command: Command::Apply { .. },
                ..
            })
        ));
        assert!(parsed(&["apply", "a.cardinal", "-o", "-"]).is_err());
    }
}
