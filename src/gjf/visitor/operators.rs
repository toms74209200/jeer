use super::super::builder::{Op, Unformatted};
use super::super::doc::BreakMode;
use super::declared::{DeclaredHead, DeclaredTree, DeclaredType};
use super::ends::{operation_end, rest_end, target_end};
use super::expressions::{Items, operation_start};
use super::primaries::Primary;
use super::selectors;
use super::types::ANNOTATION;
use super::{CLOSE, OPEN_PLUS_FOUR, OPEN_ZERO, SPACE, SPACE_BREAK, Visitor, ZERO};
use crate::lexer::token::{Punct, Token, TokenKind};
use crate::parser::continued::{self, Conditioning, Enclosing};
use crate::parser::grammar::Lexeme;
use crate::parser::instanceof::{Referenced, Target, TestedType};
use crate::parser::operators::{Assigned, Branches, Conditioned, Operand, Operation};

const PRECEDENCE: [(Punct, u8); 19] = [
    (Punct::PipePipe, 4),
    (Punct::AmpAmp, 5),
    (Punct::Pipe, 6),
    (Punct::Caret, 7),
    (Punct::Amp, 8),
    (Punct::EqEq, 9),
    (Punct::BangEq, 9),
    (Punct::Lt, 10),
    (Punct::Gt, 10),
    (Punct::LtEq, 10),
    (Punct::GtEq, 10),
    (Punct::LtLt, 11),
    (Punct::GtGt, 11),
    (Punct::GtGtGt, 11),
    (Punct::Plus, 12),
    (Punct::Minus, 12),
    (Punct::Star, 13),
    (Punct::Slash, 13),
    (Punct::Percent, 13),
];

#[derive(Clone, Copy)]
enum Side<'a> {
    Operation(&'a Operation),
    Referenced(DeclaredHead<'a>, &'a Referenced),
    Enclosed(
        DeclaredHead<'a>,
        &'a Referenced,
        &'a Enclosing,
        &'a [Enclosing],
    ),
}

fn side_start(side: Side<'_>) -> &Token {
    match side {
        Side::Operation(operation) => operation_start(operation),
        Side::Referenced(head, _) | Side::Enclosed(head, ..) => head.start(),
    }
}

fn side_end(side: Side<'_>) -> &Token {
    match side {
        Side::Operation(operation) => operation_end(operation),
        Side::Referenced(head, referenced) => referenced
            .postfixes
            .last()
            .map(|operator| &operator.token)
            .or_else(|| referenced.rest.last().map(rest_end))
            .unwrap_or_else(|| head.end()),
        Side::Enclosed(_, _, innermost, outer) => match outer.last().unwrap_or(innermost) {
            Enclosing::Binary(_, right) => operation_end(right),
            Enclosing::TypeTest(_, target) => target_end(target),
        },
    }
}

enum Shape<'a> {
    Operand(&'a Operand),
    Referenced(DeclaredHead<'a>, &'a Referenced),
    Binary(Side<'a>, &'a Lexeme, Side<'a>),
    TypeTest(Side<'a>, &'a Lexeme, &'a Target),
}

impl<'a> From<Side<'a>> for Shape<'a> {
    fn from(side: Side<'a>) -> Self {
        match side {
            Side::Operation(Operation::Operand(operand)) => Shape::Operand(operand),
            Side::Operation(Operation::Binary(left, operator, .., right)) => {
                Shape::Binary(Side::Operation(left), operator, Side::Operation(right))
            }
            Side::Operation(Operation::TypeTest(left, keyword, target)) => {
                Shape::TypeTest(Side::Operation(left), keyword, target)
            }
            Side::Referenced(head, referenced) => Shape::Referenced(head, referenced),
            Side::Enclosed(head, referenced, innermost, outer) => {
                let (left, enclosing) = match outer.split_last() {
                    None => (Side::Referenced(head, referenced), innermost),
                    Some((outermost, inner)) => (
                        Side::Enclosed(head, referenced, innermost, inner),
                        outermost,
                    ),
                };
                match enclosing {
                    Enclosing::Binary(operator, right) => {
                        Shape::Binary(left, operator, Side::Operation(right))
                    }
                    Enclosing::TypeTest(keyword, target) => Shape::TypeTest(left, keyword, target),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Conditional<'a> {
    condition: Side<'a>,
    branches: Option<&'a Branches>,
}

impl<'a> From<&'a Conditioned> for Conditional<'a> {
    fn from(conditioned: &'a Conditioned) -> Self {
        Conditional {
            condition: Side::Operation(&conditioned.condition),
            branches: conditioned.branches.as_ref(),
        }
    }
}

impl<'a> From<&'a Box<Conditioned>> for Conditional<'a> {
    fn from(conditioned: &'a Box<Conditioned>) -> Self {
        Conditional::from(&**conditioned)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Assignment<'a> {
    target: Conditional<'a>,
    value: Option<&'a (Lexeme, Box<Assigned>)>,
}

impl<'a> From<&'a Assigned> for Assignment<'a> {
    fn from(assigned: &'a Assigned) -> Self {
        Assignment {
            target: Conditional::from(&assigned.target),
            value: assigned.value.as_ref(),
        }
    }
}

impl<'a> From<&'a Conditioned> for Assignment<'a> {
    fn from(conditioned: &'a Conditioned) -> Self {
        Assignment {
            target: Conditional::from(conditioned),
            value: None,
        }
    }
}

impl<'a> From<&'a Box<Assigned>> for Assignment<'a> {
    fn from(assigned: &'a Box<Assigned>) -> Self {
        Assignment::from(&**assigned)
    }
}

impl<'a> From<(DeclaredHead<'a>, &'a Referenced)> for Assignment<'a> {
    fn from((head, referenced): (DeclaredHead<'a>, &'a Referenced)) -> Self {
        let reference = Side::Referenced(head, referenced);
        let (condition, branches, value) = match referenced.continued.as_deref() {
            None => (reference, None, None),
            Some(continued::Operated::Assigned(value)) => (reference, None, Some(value)),
            Some(continued::Operated::Conditioned(Conditioning::Branched(branches), value)) => {
                (reference, Some(branches), value.as_ref())
            }
            Some(continued::Operated::Conditioned(
                Conditioning::Stepped(innermost, outer, branches),
                value,
            )) => (
                Side::Enclosed(head, referenced, innermost, outer),
                branches.as_ref(),
                value.as_ref(),
            ),
        };
        Assignment {
            target: Conditional {
                condition,
                branches,
            },
            value,
        }
    }
}

pub(super) fn assignment_end(assignment: Assignment<'_>) -> &Token {
    match assignment {
        Assignment {
            value: Some((_, value)),
            ..
        } => assignment_end(Assignment::from(value)),
        Assignment {
            target:
                Conditional {
                    branches: Some(branches),
                    ..
                },
            value: None,
        } => assignment_end(Assignment {
            target: Conditional::from(&branches.otherwise),
            value: None,
        }),
        Assignment {
            target:
                Conditional {
                    condition,
                    branches: None,
                },
            value: None,
        } => side_end(condition),
    }
}

type Infix<'a> = (Side<'a>, Vec<(&'a Lexeme, Side<'a>)>);

fn infix(side: Side<'_>, root: Option<u8>) -> Infix<'_> {
    match Shape::from(side) {
        Shape::Binary(left, operator, right)
            if PRECEDENCE.iter().any(|(punct, level)| {
                operator.token.kind == TokenKind::Punct(*punct) && Some(*level) == root
            }) =>
        {
            split(left, operator, right, root)
        }
        Shape::Operand(_) | Shape::Referenced(..) | Shape::Binary(..) | Shape::TypeTest(..) => {
            (side, Vec::new())
        }
    }
}

fn split<'a>(left: Side<'a>, operator: &'a Lexeme, right: Side<'a>, root: Option<u8>) -> Infix<'a> {
    let (first, mut rest) = infix(left, root);
    let (second, after) = infix(right, root);
    rest.extend(std::iter::once((operator, second)).chain(after));
    (first, rest)
}

impl<'a> Visitor<'a> {
    pub(super) fn typed_expression(
        &mut self,
        assigned: impl Into<Assignment<'a>>,
    ) -> Result<(), Unformatted> {
        let Assignment { target, value } = assigned.into();
        match value {
            Some((operator, value)) => {
                self.builder
                    .add(Op::Sync(side_start(target.condition).start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_conditioned(target)?;
                self.builder.add(SPACE)?;
                self.op(&operator.token)?;
                self.builder.add(SPACE_BREAK)?;
                self.typed_expression(value)?;
                self.builder.add(CLOSE)
            }
            None => self.typed_conditioned(target),
        }
    }

    pub(super) fn typed_conditioned(
        &mut self,
        conditioned: impl Into<Conditional<'a>>,
    ) -> Result<(), Unformatted> {
        let Conditional {
            condition,
            branches,
        } = conditioned.into();
        match branches {
            Some(branches) => {
                self.builder.add(Op::Sync(side_start(condition).start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_operation(condition)?;
                self.builder.add(SPACE_BREAK)?;
                self.token(&branches.question.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.typed_expression(&branches.then)?;
                self.builder.add(SPACE_BREAK)?;
                self.token(&branches.colon.token, ZERO, None)?;
                self.builder.add(SPACE)?;
                self.typed_conditioned(&branches.otherwise)?;
                self.builder.add(CLOSE)
            }
            None => self.typed_operation(condition),
        }
    }

    fn typed_operation(&mut self, side: Side<'a>) -> Result<(), Unformatted> {
        match Shape::from(side) {
            Shape::Operand(operand) => self.typed_operand(operand),
            Shape::Referenced(head, referenced) => {
                referenced
                    .postfixes
                    .iter()
                    .try_for_each(|_| self.builder.add(Op::Sync(head.start().start)))?;
                self.typed_selectors(
                    &referenced.rest,
                    &selectors::Base::Primary(Primary::Declared(head)),
                )?;
                referenced
                    .postfixes
                    .iter()
                    .try_for_each(|operator| self.op(&operator.token))
            }
            Shape::Binary(left, operator, right) => {
                let root = PRECEDENCE
                    .iter()
                    .find(|(punct, _)| operator.token.kind == TokenKind::Punct(*punct))
                    .map(|(_, level)| *level);
                let (first, rest) = split(left, operator, right, root);
                let bounds: Vec<(&Token, &Token)> = std::iter::once(first)
                    .chain(rest.iter().map(|(_, operand)| *operand))
                    .map(|operand| (side_start(operand), side_end(operand)))
                    .collect();
                let mode = match self.short_items(&bounds) {
                    Items::Short => BreakMode::Fill,
                    Items::Long => BreakMode::Unified,
                };
                self.builder.add(Op::Sync(side_start(left).start))?;
                self.builder.add(OPEN_PLUS_FOUR)?;
                self.typed_operation(first)?;
                for (operator, operand) in rest {
                    self.builder.add(Op::Break {
                        mode,
                        flat: " ",
                        plus_indent: ZERO,
                        tag: None,
                    })?;
                    self.op(&operator.token)?;
                    self.builder.add(SPACE)?;
                    self.typed_operation(operand)?;
                }
                self.builder.add(CLOSE)
            }
            Shape::TypeTest(left, keyword, Target::Type(tested)) => {
                let annotations = tested.modifiers.modifiers.iter().filter_map(ANNOTATION);
                match &tested.ty {
                    TestedType::Void(void) => self.typed_type_test(left, keyword, |visitor| {
                        visitor.type_annotations(annotations)?;
                        visitor.typed_type_or_void(void.as_ref())
                    }),
                    TestedType::Type {
                        ty,
                        arguments: None,
                        rest,
                        referenced: None,
                    } if rest.selected.is_empty() && rest.bracketed.is_none() => self
                        .typed_type_test(left, keyword, |visitor| {
                            visitor.typed_type_annotated_by(annotations.collect(), ty.as_ref())
                        }),
                    TestedType::Type {
                        ty,
                        arguments,
                        rest,
                        referenced: Some(referenced),
                    } => self.typed_type_test(left, keyword, |visitor| {
                        visitor.typed_type_or_void(DeclaredType::Referenced {
                            head: DeclaredHead::new(ty.as_ref(), arguments.as_deref(), rest),
                            referenced,
                        })
                    }),
                    TestedType::Type {
                        ty,
                        arguments,
                        rest,
                        referenced: None,
                    } => self.typed_type_test(left, keyword, |visitor| {
                        visitor.typed_tested_type(
                            annotations.collect(),
                            ty.as_ref(),
                            arguments.as_deref(),
                            rest,
                        )
                    }),
                }
            }
            Shape::TypeTest(left, keyword, Target::Binding(tested, name)) => {
                self.typed_type_test(left, keyword, |visitor| {
                    visitor.typed_binding(
                        &tested.modifiers,
                        DeclaredTree::Kept(DeclaredType::tested(&tested.ty)),
                        name,
                    )
                })
            }
            Shape::TypeTest(left, keyword, Target::Record(tested, components)) => self
                .typed_type_test(left, keyword, |visitor| {
                    visitor.typed_record_pattern(components, |visitor| {
                        visitor.typed_type_or_void(DeclaredType::tested(&tested.ty))
                    })
                }),
        }
    }

    fn typed_type_test(
        &mut self,
        left: Side<'a>,
        keyword: &'a Lexeme,
        visit: impl FnOnce(&mut Self) -> Result<(), Unformatted>,
    ) -> Result<(), Unformatted> {
        self.builder.add(Op::Sync(side_start(left).start))?;
        self.builder.add(OPEN_PLUS_FOUR)?;
        self.typed_operation(left)?;
        self.builder.add(SPACE_BREAK)?;
        self.builder.add(OPEN_ZERO)?;
        self.token(&keyword.token, ZERO, None)?;
        self.builder.add(SPACE_BREAK)?;
        visit(self)?;
        self.builder.add(CLOSE)?;
        self.builder.add(CLOSE)
    }
}

#[cfg(test)]
mod tests {
    use super::{Assignment, Side, assignment_end, side_end, side_start};
    use crate::gjf::visitor::declared::{DeclaredHead, DeclaredType};
    use crate::parser::compilation_unit::Item;
    use crate::parser::continued::{Conditioning, Operated};
    use crate::parser::declarations::{Initializer, Member};
    use crate::parser::instanceof::Referenced;
    use crate::parser::instanceof::{Target, TestedType};
    use crate::parser::operators::Operation;

    #[test]
    fn when_side_start_with_an_operation_or_a_referenced_head_then_returns_its_first_token() {
        let source = "java.util.List a = b + c;";
        let unit = crate::parser::parse(source).expect("the source parses");
        let [Item::Member(member)] = unit.unit.items.as_slice() else {
            panic!("{source}");
        };
        let Member::Field(field) = member.as_ref() else {
            panic!("{source}");
        };
        let Some((_, Initializer::Expression(assigned))) = &field.declarators.first.initializer
        else {
            panic!("{source}");
        };
        let referenced = Referenced {
            rest: Vec::new(),
            postfixes: Vec::new(),
            continued: None,
        };
        let DeclaredType::Selected(head) = DeclaredType::from(&field.ty) else {
            panic!("{source}");
        };
        let sides = [
            Side::Operation(&assigned.target.condition),
            Side::Referenced(head, &referenced),
        ];

        let starts: Vec<&str> = sides
            .into_iter()
            .map(side_start)
            .map(|start| &source[start.start..start.end])
            .collect();

        assert_eq!(starts, ["b", "java"]);
    }

    #[test]
    fn when_assignment_end_with_a_value_branches_or_neither_then_returns_its_last_token() {
        let expressions = [
            "a = b + c",
            "a = b = c",
            "a ? b : c",
            "a ? b : c ? d : e",
            "a",
        ];
        for expression in expressions {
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

            let end = assignment_end(Assignment::from(assigned));

            assert_eq!(&source[11..end.end], expression);
        }
    }

    #[test]
    fn when_side_end_with_a_referenced_or_enclosed_head_then_returns_its_last_token() {
        let cases = [
            ("a instanceof B<T>[]::m", "B<T>[]::m"),
            ("a instanceof B<T>[]::m.n", "B<T>[]::m.n"),
            ("a instanceof B<T>[]::m++", "B<T>[]::m++"),
            ("a instanceof B<T>[]::m + c", "B<T>[]::m + c"),
            ("a instanceof B<T>[]::m + c == d", "B<T>[]::m + c == d"),
            (
                "a instanceof B<T>[]::m instanceof C",
                "B<T>[]::m instanceof C",
            ),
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
            let Operation::TypeTest(_, _, Target::Type(tested)) = &assigned.target.condition else {
                panic!("{expression}");
            };
            let TestedType::Type {
                ty,
                arguments,
                rest,
                referenced: Some(referenced),
            } = &tested.ty
            else {
                panic!("{expression}");
            };
            let head = DeclaredHead::new(ty.as_ref(), arguments.as_deref(), rest);
            let side = match referenced.continued.as_deref() {
                Some(Operated::Conditioned(Conditioning::Stepped(innermost, outer, _), _)) => {
                    Side::Enclosed(head, referenced, innermost, outer)
                }
                _ => Side::Referenced(head, referenced),
            };

            let end = side_end(side);

            assert_eq!(&source[head.start().start..end.end], expected);
        }
    }

    #[test]
    fn when_side_end_with_a_bare_referenced_head_then_returns_the_end_of_its_type() {
        let source = "java.util.List<T> a;";
        let unit = crate::parser::parse(source).expect("the source parses");
        let [Item::Member(member)] = unit.unit.items.as_slice() else {
            panic!("{source}");
        };
        let Member::Field(field) = member.as_ref() else {
            panic!("{source}");
        };
        let referenced = Referenced {
            rest: Vec::new(),
            postfixes: Vec::new(),
            continued: None,
        };
        let DeclaredType::Selected(head) = DeclaredType::from(&field.ty) else {
            panic!("{source}");
        };

        let end = side_end(Side::Referenced(head, &referenced));

        assert_eq!(&source[..end.end], "java.util.List<T>");
    }
}
