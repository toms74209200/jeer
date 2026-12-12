use crate::gjf::walk::{Construct, Reader, Taken, Walk};
use crate::lexer::token::{Punct, TokenKind};
use crate::parser::compilation_unit::CompilationUnit;
use crate::parser::continued::Enclosing;
use crate::parser::grammar::Lexeme;
use crate::parser::operators::{Operand, Operation};
use crate::parser::selectors::Head;
use std::collections::VecDeque;

const COLUMN_LIMIT: usize = 100;

const PLUS: TokenKind = TokenKind::Punct(Punct::Plus);

type Replacement = ((usize, usize), String);

fn literal(operand: &Operand) -> Option<&Lexeme> {
    match operand {
        Operand::Headed(head, rest) if rest.is_empty() => match head.as_ref() {
            Head::Literal(constant)
                if matches!(
                    constant.token.kind,
                    TokenKind::StringLiteral | TokenKind::TextBlock
                ) =>
            {
                Some(constant)
            }
            _ => None,
        },
        _ => None,
    }
}

fn operands<'a>(operation: &'a Operation, before: Vec<&'a Operation>) -> Vec<&'a Operation> {
    match operation {
        Operation::Binary(left, operator, _, right) if operator.token.kind == PLUS => {
            operands(right, operands(left, before))
        }
        _ => {
            let mut flat = before;
            flat.push(operation);
            flat
        }
    }
}

fn column(input: &str, position: usize) -> usize {
    let line_start = input[..position].rfind('\n').map_or(0, |index| index + 1);
    input[line_start..position].encode_utf16().count()
}

fn line_end(input: &str, position: usize) -> usize {
    let rest = &input[position..];
    rest.find(['\n', '\r'])
        .map_or(input.len(), |offset| position + offset)
}

fn replacements(input: &str, chain: &[Option<&Lexeme>]) -> Vec<Replacement> {
    let joinable = |left: Option<&Lexeme>, right: Option<&Lexeme>| match (left, right) {
        (Some(left), Some(right)) => input[left.token.end..right.token.start]
            .chars()
            .all(|c| c.is_whitespace() || c == '"' || c == '+'),
        _ => false,
    };
    let long = |link: &Option<&Lexeme>| {
        link.is_some_and(|literal| {
            literal.token.kind == TokenKind::StringLiteral
                && column(input, line_end(input, literal.token.end)) > COLUMN_LIMIT
        })
    };
    chain
        .iter()
        .enumerate()
        .filter(|(_, link)| long(link))
        .map(|(index, _)| {
            let start_index = (0..index)
                .rev()
                .take_while(|&before| joinable(chain[before], chain[before + 1]))
                .last()
                .unwrap_or(index);
            let end_index = (index + 1..chain.len())
                .take_while(|&after| joinable(chain[after - 1], chain[after]))
                .last()
                .map_or(index + 1, |after| after + 1);
            let chosen: Vec<&Lexeme> = chain[start_index..end_index]
                .iter()
                .flatten()
                .copied()
                .collect();
            let first_start = chosen[0].token.start;
            let last_end = chosen[chosen.len() - 1].token.end;
            let trailing = input[last_end..line_end(input, last_end)]
                .encode_utf16()
                .count();
            let texts = chosen
                .iter()
                .map(|literal| &input[literal.token.start + 1..literal.token.end - 1]);
            let text = reflow(
                column(input, first_start),
                trailing,
                &string_components(texts),
                start_index == 0,
            );
            ((first_start, last_end), text)
        })
        .collect()
}

struct Long<'a> {
    input: &'a str,
}

impl Long<'_> {
    fn linked<'a>(&self, leaves: &[&'a Operation]) -> (Vec<Option<&'a Lexeme>>, Vec<Replacement>) {
        let chain: Vec<Option<&Lexeme>> = leaves
            .iter()
            .map(|leaf| match leaf {
                Operation::Operand(operand) => literal(operand),
                Operation::Binary(..) | Operation::TypeTest(..) => None,
            })
            .collect();
        let walked = leaves
            .iter()
            .zip(&chain)
            .filter(|(_, link)| link.is_none())
            .flat_map(|(leaf, _)| leaf.walk(self))
            .collect();
        (chain, walked)
    }
}

impl Reader for Long<'_> {
    type Found = Replacement;

    fn read(&self, _: Construct) -> Vec<Replacement> {
        Vec::new()
    }

    fn take(&self, taken: Taken) -> Vec<Replacement> {
        match taken {
            Taken::Operation(operation @ Operation::Binary(_, operator, _, _))
                if operator.token.kind == PLUS =>
            {
                let (chain, walked) = self.linked(&operands(operation, Vec::new()));
                [replacements(self.input, &chain), walked].concat()
            }
            Taken::Operation(_) => taken.walk(self),
            Taken::Operand(operand) => match literal(operand) {
                Some(literal) => replacements(self.input, &[Some(literal)]),
                None => taken.walk(self),
            },
            Taken::Continued(first, rest) => {
                let (found, chain) = std::iter::once(first).chain(rest).fold(
                    (Vec::new(), vec![None]),
                    |(found, chain), enclosing| match enclosing {
                        Enclosing::Binary(operator, right) if operator.token.kind == PLUS => {
                            let (links, walked) = self.linked(&operands(right, Vec::new()));
                            ([found, walked].concat(), [chain, links].concat())
                        }
                        Enclosing::Binary(..) | Enclosing::TypeTest(..) => (
                            [
                                found,
                                replacements(self.input, &chain),
                                enclosing.walk(self),
                            ]
                            .concat(),
                            vec![None],
                        ),
                    },
                );
                [found, replacements(self.input, &chain)].concat()
            }
        }
    }
}

pub fn wrap(input: &str, unit: &CompilationUnit) -> String {
    let computed = unit.walk(&Long { input });
    let mut replacements: Vec<((usize, usize), String)> = Vec::new();
    for (range, text) in computed {
        replacements.retain(|(existing, _)| *existing != range);
        replacements.push((range, text));
    }
    replacements.sort_by_key(|((start, _), _)| std::cmp::Reverse(*start));
    let mut output = input.to_owned();
    for ((start, end), text) in replacements {
        output.replace_range(start..end, &text);
    }
    output
}

fn split_points(chars: &[char]) -> Vec<usize> {
    let escaped =
        |at: usize, what: char| chars.get(at) == Some(&'\\') && chars.get(at + 1) == Some(&what);
    let newline = |at: usize| match (escaped(at, 'r'), escaped(at + 2, 'n'), escaped(at, 'n')) {
        (true, true, _) => 4,
        (true, false, _) | (false, _, true) => 2,
        (false, _, false) => 0,
    };
    let mut points = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        match (
            chars[index].is_whitespace(),
            escaped(index, 't'),
            newline(index),
        ) {
            (true, _, _) => {
                points.push(index);
                index += 1;
            }
            (false, true, _) => {
                points.push(index);
                index += 2;
            }
            (false, false, 0) => {
                index += match chars[index] {
                    '\\' => 2,
                    _ => 1,
                };
            }
            (false, false, _) => {
                while newline(index) > 0 {
                    index += newline(index);
                }
                points.push(index);
            }
        }
    }
    points
}

fn string_components<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    let mut piece = String::new();
    for text in texts {
        let chars: Vec<char> = text.chars().collect();
        let start = split_points(&chars).into_iter().fold(0, |start, split| {
            match split > start || !piece.is_empty() {
                true => {
                    piece.extend(&chars[start..split]);
                    result.push(std::mem::take(&mut piece));
                    split
                }
                false => start,
            }
        });
        if !piece.is_empty() {
            result.push(std::mem::take(&mut piece));
        }
        piece.extend(&chars[start..]);
    }
    if !piece.is_empty() {
        result.push(piece);
    }
    result
}

struct Reflowed {
    width: isize,
    continuing: bool,
    lines: Vec<String>,
}

fn take_line(input: &mut VecDeque<&str>, width: isize) -> String {
    let mut line = String::new();
    while let Some(&text) = input.front() {
        let used = line.encode_utf16().count().cast_signed();
        if used > 4 && used + text.encode_utf16().count().cast_signed() > width {
            break;
        }
        input.pop_front();
        line.push_str(text);
        if text.ends_with("\\n") || text.ends_with("\\r") {
            break;
        }
    }
    line
}

fn reflow(start_column: usize, trailing: usize, components: &[String], first: bool) -> String {
    let mut input: VecDeque<&str> = components.iter().map(String::as_str).collect();
    let mut state = Reflowed {
        width: COLUMN_LIMIT.cast_signed() - start_column.cast_signed() - 2,
        continuing: first,
        lines: Vec::new(),
    };
    while !input.is_empty() {
        let total: usize = input.iter().map(|text| text.encode_utf16().count()).sum();
        if total.cast_signed() <= state.width {
            state.width -= trailing.cast_signed();
        }
        let line = take_line(&mut input, state.width);
        state.lines.push(line);
        if state.continuing {
            state.width -= 6;
            state.continuing = false;
        }
    }
    let indent = match first {
        true => start_column + 4,
        false => start_column.saturating_sub(2),
    };
    let separator = format!("\"\n{}+ \"", " ".repeat(indent));
    format!("\"{}\"", state.lines.join(&separator))
}

#[cfg(test)]
mod tests {
    use super::{literal, operands, wrap};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Initializer, Member};
    use crate::parser::operators::Operation;

    #[test]
    fn when_literal_with_an_operand_then_returns_a_string_or_text_block_without_selectors() {
        let cases = [
            ("\"a\"", Some("\"a\"")),
            (
                "\"\"\"\n    a\n    \"\"\"",
                Some("\"\"\"\n    a\n    \"\"\""),
            ),
            ("'a'", None),
            ("1", None),
            ("\"a\".length()", None),
            ("a", None),
            ("-a", None),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };
            let Operation::Operand(operand) = &assigned.target.condition else {
                panic!("{expression}");
            };

            let found =
                literal(operand).map(|lexeme| &source[lexeme.token.start..lexeme.token.end]);

            assert_eq!(found, expected, "{expression}");
        }
    }

    #[test]
    fn when_operands_with_an_operation_then_returns_the_leaves_of_its_sums_in_order() {
        let cases = [
            ("a + b + c", vec!["operand", "operand", "operand"]),
            ("a * b + c", vec!["binary", "operand"]),
            ("a + b * c", vec!["operand", "binary"]),
            ("a - b + c", vec!["binary", "operand"]),
            ("a - b", vec!["binary"]),
            ("a + (b + c)", vec!["operand", "operand"]),
            ("a", vec!["operand"]),
        ];
        for (expression, expected) in cases {
            let source = format!("Object x = {expression};");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{expression}");
            };
            let Member::Field(field) = member.as_ref() else {
                panic!("{expression}");
            };
            let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
            else {
                panic!("{expression}");
            };

            let leaves: Vec<&str> = operands(&assigned.target.condition, Vec::new())
                .into_iter()
                .map(|leaf| match leaf {
                    Operation::Operand(_) => "operand",
                    Operation::Binary(..) => "binary",
                    Operation::TypeTest(..) => "test",
                })
                .collect();

            assert_eq!(leaves, expected, "{expression}");
        }
    }

    #[test]
    fn when_wrap_with_a_long_literal_in_each_position_then_returns_what_google_java_format_returns()
    {
        let cases = [
            (
                r#"class A {
  String s =
      a
          + "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped";
}
"#,
                r#"class A {
  String s =
      a
          + "A literal that is long enough to pass the column limit of one hundred columns by far,"
          + " so that it has to be wrapped";
}
"#,
            ),
            (
                r#"class A {
  String s =
      "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped";
}
"#,
                r#"class A {
  String s =
      "A literal that is long enough to pass the column limit of one hundred columns by far, so"
          + " that it has to be wrapped";
}
"#,
            ),
            (
                r#"class A {
  String s =
      f(
          g,
          "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped");
}
"#,
                r#"class A {
  String s =
      f(
          g,
          "A literal that is long enough to pass the column limit of one hundred columns by far, so"
              + " that it has to be wrapped");
}
"#,
            ),
            (
                r#"class A {
  String s =
      a
          + f(
              "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped")
          + b;
}
"#,
                r#"class A {
  String s =
      a
          + f(
              "A literal that is long enough to pass the column limit of one hundred columns by"
                  + " far, so that it has to be wrapped")
          + b;
}
"#,
            ),
            (
                r#"class A {
  String s =
      "short"
          + aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;
}
"#,
                r#"class A {
  String s =
      "short"
          + aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;
}
"#,
            ),
            (
                r#"class A {
  String s =
      a * b
          + "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped";
}
"#,
                r#"class A {
  String s =
      a * b
          + "A literal that is long enough to pass the column limit of one hundred columns by far,"
          + " so that it has to be wrapped";
}
"#,
            ),
            (
                r#"class A {
  String s =
      "Joined, "
          + "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped"
          + b;
}
"#,
                r#"class A {
  String s =
      "Joined, A literal that is long enough to pass the column limit of one hundred columns by"
          + " far, so that it has to be wrapped"
          + b;
}
"#,
            ),
            (
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m
              + "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped";
}
"#,
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m
              + "A literal that is long enough to pass the column limit of one hundred columns by"
              + " far, so that it has to be wrapped";
}
"#,
            ),
            (
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m * c
              + "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped";
}
"#,
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m * c
              + "A literal that is long enough to pass the column limit of one hundred columns by"
              + " far, so that it has to be wrapped";
}
"#,
            ),
            (
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m
              == f(
                  "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped");
}
"#,
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m
              == f(
                  "A literal that is long enough to pass the column limit of one hundred columns by"
                      + " far, so that it has to be wrapped");
}
"#,
            ),
            (
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m
                  + "A literal that is long enough to pass the column limit of one hundred columns by far, so that it has to be wrapped"
              == c;
}
"#,
                r#"class A {
  boolean s =
      a
          instanceof
          B<T>[]::m
                  + "A literal that is long enough to pass the column limit of one hundred columns"
                  + " by far, so that it has to be wrapped"
              == c;
}
"#,
            ),
        ];
        for (input, expected) in cases {
            let unit = crate::parser::parse(input).expect("the input parses");

            let wrapped = wrap(input, &unit.unit);

            assert_eq!(wrapped, expected, "{input}");
        }
    }
}
