use std::mem::discriminant;
use std::path::Path;

use super::name::Name;
use crate::cli::Outcome;
use crate::pipeline::{Fence, Spotless, SpotlessStep};

#[derive(Debug, PartialEq, Eq)]
enum Call {
    ToggleOffOn,
    Step(SpotlessStep),
}

fn call(line: &str) -> Result<Call, String> {
    let (name, rest) = line.split_at(line.find('(').unwrap_or(line.len()));
    let (call, tail) = match name {
        "googleJavaFormat" => {
            let tail = ["(\"2.0.0\")", "('2.0.0')"]
                .iter()
                .find_map(|version| rest.strip_prefix(version))
                .ok_or_else(|| {
                    format!("{name} is supported only as {name}(\"2.0.0\"), not as {line}")
                })?;
            let (reflow_long_strings, tail) = tail
                .strip_prefix(".reflowLongStrings()")
                .map_or((false, tail), |tail| (true, tail));
            (
                Call::Step(SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings,
                }),
                tail,
            )
        }
        _ => {
            let call = match name {
                "toggleOffOn" => Call::ToggleOffOn,
                "importOrder" => Call::Step(SpotlessStep::ImportOrder),
                "removeUnusedImports" => Call::Step(SpotlessStep::RemoveUnusedImports),
                "trimTrailingWhitespace" => Call::Step(SpotlessStep::TrimTrailingWhitespace),
                "endWithNewline" => Call::Step(SpotlessStep::EndWithNewline),
                _ => return Err(format!("unsupported step or setting: {line}")),
            };
            let tail = rest
                .strip_prefix("()")
                .ok_or_else(|| format!("{name} is supported only as {name}(), not as {line}"))?;
            (call, tail)
        }
    };
    match tail.chars().next() {
        None => Ok(call),
        Some('.') => Err(format!("unsupported option: {tail}")),
        Some(_) => Err(format!(
            "unexpected text after the call: {}",
            tail.trim_start()
        )),
    }
}

pub fn parse(path: &Path, read: std::io::Result<Vec<u8>>) -> Result<Spotless, Outcome> {
    let name = Name::from(path);
    let invalid =
        |error: String| Outcome::Usage(format!("jeer: invalid configuration {name}: {error}\n"));
    let bytes =
        read.map_err(|error| Outcome::Internal(format!("jeer: cannot read {name}: {error}\n")))?;
    let text = String::from_utf8(bytes).map_err(|error| invalid(format!("not UTF-8: {error}")))?;
    let unfenced = Spotless {
        fence: Fence::Unfenced,
        steps: Vec::new(),
    };
    let spotless = text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .lines()
        .map(str::trim)
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with("//"))
        .try_fold(unfenced, |Spotless { fence, steps }, (index, line)| {
            match call(line) {
                Ok(Call::ToggleOffOn) => Ok(Spotless {
                    fence: Fence::ToggleOffOn,
                    steps,
                }),
                Ok(Call::Step(step))
                    if steps
                        .iter()
                        .any(|listed| discriminant(listed) == discriminant(&step)) =>
                {
                    Err(format!("step listed twice: {line}"))
                }
                Ok(Call::Step(step)) => Ok(Spotless {
                    fence,
                    steps: steps.into_iter().chain([step]).collect(),
                }),
                Err(error) => Err(error),
            }
            .map_err(|error| {
                let shown = error.replace('\u{feff}', "\\u{feff}");
                invalid(format!("line {}: {shown}", index + 1))
            })
        })?;
    match spotless.steps.is_empty() {
        true => Err(invalid("no step to run".to_owned())),
        false => Ok(spotless),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn when_call_with_each_supported_call_then_returns_the_fence_or_its_step() {
        let cases = [
            ("toggleOffOn()", Call::ToggleOffOn),
            ("importOrder()", Call::Step(SpotlessStep::ImportOrder)),
            (
                "removeUnusedImports()",
                Call::Step(SpotlessStep::RemoveUnusedImports),
            ),
            (
                "googleJavaFormat(\"2.0.0\")",
                Call::Step(SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: false,
                }),
            ),
            (
                "googleJavaFormat('2.0.0')",
                Call::Step(SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: false,
                }),
            ),
            (
                "googleJavaFormat(\"2.0.0\").reflowLongStrings()",
                Call::Step(SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: true,
                }),
            ),
            (
                "googleJavaFormat('2.0.0').reflowLongStrings()",
                Call::Step(SpotlessStep::GoogleJavaFormat {
                    reflow_long_strings: true,
                }),
            ),
            (
                "trimTrailingWhitespace()",
                Call::Step(SpotlessStep::TrimTrailingWhitespace),
            ),
            ("endWithNewline()", Call::Step(SpotlessStep::EndWithNewline)),
        ];
        for (line, expected) in cases {
            let parsed = call(line);

            assert_eq!(parsed, Ok(expected), "{line}");
        }
    }

    #[test]
    fn when_call_with_anything_jeer_does_not_reproduce_then_returns_the_error_naming_it() {
        let cases = [
            (
                "licenseHeader(\"/* (c) */\")",
                "unsupported step or setting: licenseHeader(\"/* (c) */\")",
            ),
            (
                "lineEndings = LineEnding.UNIX",
                "unsupported step or setting: lineEndings = LineEnding.UNIX",
            ),
            (
                "importOrder(\"java\")",
                "importOrder is supported only as importOrder(), not as importOrder(\"java\")",
            ),
            (
                "importOrder",
                "importOrder is supported only as importOrder(), not as importOrder",
            ),
            (
                "importOrder().wildcardsLast()",
                "unsupported option: .wildcardsLast()",
            ),
            (
                "googleJavaFormat(\"2.0.0\").aosp()",
                "unsupported option: .aosp()",
            ),
            (
                "googleJavaFormat(\"2.0.0\").reflowLongStrings().aosp()",
                "unsupported option: .aosp()",
            ),
            (
                "googleJavaFormat(\"2.0.0\").reflowLongStrings(false)",
                "unsupported option: .reflowLongStrings(false)",
            ),
            (
                "googleJavaFormat()",
                "googleJavaFormat is supported only as googleJavaFormat(\"2.0.0\"), not as googleJavaFormat()",
            ),
            (
                "googleJavaFormat(\"1.28.0\")",
                "googleJavaFormat is supported only as googleJavaFormat(\"2.0.0\"), not as googleJavaFormat(\"1.28.0\")",
            ),
            (
                "googleJavaFormat(\"2.0.0')",
                "googleJavaFormat is supported only as googleJavaFormat(\"2.0.0\"), not as googleJavaFormat(\"2.0.0')",
            ),
            (
                "endWithNewline() // last",
                "unexpected text after the call: // last",
            ),
            (
                "googleJavaFormat(\"2.0.0\");",
                "unexpected text after the call: ;",
            ),
        ];
        for (line, expected) in cases {
            let parsed = call(line);

            assert_eq!(parsed, Err(expected.to_owned()), "{line}");
        }
    }

    #[test]
    fn when_parse_with_steps_in_any_order_then_returns_them_in_the_order_of_their_lines() {
        for seed in 0..64u64 {
            let mut listed = [
                ("importOrder()", SpotlessStep::ImportOrder),
                ("removeUnusedImports()", SpotlessStep::RemoveUnusedImports),
                (
                    "googleJavaFormat(\"2.0.0\").reflowLongStrings()",
                    SpotlessStep::GoogleJavaFormat {
                        reflow_long_strings: true,
                    },
                ),
                (
                    "trimTrailingWhitespace()",
                    SpotlessStep::TrimTrailingWhitespace,
                ),
                ("endWithNewline()", SpotlessStep::EndWithNewline),
            ];
            listed.sort_by_cached_key(|(line, _)| {
                line.bytes().fold(seed, |hash, byte| {
                    (hash ^ u64::from(byte)).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (hash >> 29)
                })
            });
            let (lines, steps): (Vec<&str>, Vec<SpotlessStep>) = listed.into_iter().unzip();
            let text = lines.join("\n");

            let parsed = parse(Path::new("steps"), Ok(text.clone().into_bytes()));

            assert_eq!(
                parsed,
                Ok(Spotless {
                    fence: Fence::Unfenced,
                    steps,
                }),
                "{text}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_leading_bom_blank_lines_comments_or_a_fence_then_returns_the_fence_around_every_step()
     {
        let cases = [
            ("endWithNewline()", Fence::Unfenced),
            (
                "\n \t\n  // toggleOffOn()\n\tendWithNewline() \n",
                Fence::Unfenced,
            ),
            ("//\r\nendWithNewline()\r\n", Fence::Unfenced),
            ("toggleOffOn()\nendWithNewline()\n", Fence::ToggleOffOn),
            ("\u{feff}endWithNewline()\n", Fence::Unfenced),
            ("endWithNewline()\ntoggleOffOn()\n", Fence::ToggleOffOn),
            (
                "toggleOffOn()\nendWithNewline()\ntoggleOffOn()\n",
                Fence::ToggleOffOn,
            ),
        ];
        for (text, fence) in cases {
            let parsed = parse(Path::new("steps"), Ok(text.as_bytes().to_vec()));

            assert_eq!(
                parsed,
                Ok(Spotless {
                    fence,
                    steps: vec![SpotlessStep::EndWithNewline],
                }),
                "{text:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_invalid_or_unreadable_file_then_returns_usage_or_internal_naming_it() {
        let cases = [
            (
                Ok(b"// steps\n\nimportOrder()\nlicenseHeader()\n".to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 4: unsupported step or setting: licenseHeader()\n"
                        .to_owned(),
                ),
            ),
            (
                Ok(b"importOrder()\nendWithNewline()\nimportOrder()\n".to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 3: step listed twice: importOrder()\n"
                        .to_owned(),
                ),
            ),
            (
                Ok(b"googleJavaFormat(\"2.0.0\")\ngoogleJavaFormat('2.0.0').reflowLongStrings()"
                    .to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 2: step listed twice: googleJavaFormat('2.0.0').reflowLongStrings()\n"
                        .to_owned(),
                ),
            ),
            (
                Ok(b"/* steps */\nimportOrder()\n".to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 1: unsupported step or setting: /* steps */\n"
                        .to_owned(),
                ),
            ),
            (
                Ok("\u{feff}\u{feff}importOrder()\n".as_bytes().to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 1: unsupported step or setting: \\u{feff}importOrder()\n"
                        .to_owned(),
                ),
            ),
            (
                Ok("importOrder()\n\u{feff}endWithNewline()\n".as_bytes().to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 2: unsupported step or setting: \\u{feff}endWithNewline()\n"
                        .to_owned(),
                ),
            ),
            (
                Ok("importOrder()\u{feff}\n".as_bytes().to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: line 1: unexpected text after the call: \\u{feff}\n"
                        .to_owned(),
                ),
            ),
            (
                Ok(Vec::new()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: no step to run\n".to_owned(),
                ),
            ),
            (
                Ok(b"// none\ntoggleOffOn()\n".to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: no step to run\n".to_owned(),
                ),
            ),
            (
                Ok(b"importOrder()\n// \xff\n".to_vec()),
                Outcome::Usage(
                    "jeer: invalid configuration a/steps: not UTF-8: invalid utf-8 sequence of 1 bytes from index 17\n"
                        .to_owned(),
                ),
            ),
            (
                Err(std::io::Error::other("gone")),
                Outcome::Internal("jeer: cannot read a/steps: gone\n".to_owned()),
            ),
        ];
        for (read, expected) in cases {
            let parsed = parse(Path::new("a/steps"), read);

            assert_eq!(parsed, Err(expected));
        }
    }

    #[test]
    fn when_parse_with_a_path_that_is_not_one_line_of_utf8_then_returns_the_error_with_it_escaped()
    {
        let cases: [(&[u8], &str); 2] = [(b"a/s\xff", "a/s\\xff"), (b"a/s\nt", "a/s\\nt")];
        for (path, escaped) in cases {
            let path = Path::new(OsStr::from_bytes(path));

            let invalid = parse(path, Ok(Vec::new()));
            let unread = parse(path, Err(std::io::Error::other("gone")));

            assert_eq!(
                (invalid, unread),
                (
                    Err(Outcome::Usage(format!(
                        "jeer: invalid configuration {escaped}: no step to run\n"
                    ))),
                    Err(Outcome::Internal(format!(
                        "jeer: cannot read {escaped}: gone\n"
                    ))),
                )
            );
        }
    }
}
