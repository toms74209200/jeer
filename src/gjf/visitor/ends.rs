use super::declared::DeclaredType;
use super::operators::{Assignment, assignment_end};
use crate::lexer::token::Token;
use crate::parser::creators::{Created, Instance};
use crate::parser::grammar::{Closing, Lexeme};
use crate::parser::instanceof::Target;
use crate::parser::lambdas::{Body, Lambda};
use crate::parser::literals::Negated;
use crate::parser::modifiers::{Annotation, AnnotationArguments};
use crate::parser::names::{BasicTerm, Read, Typed};
use crate::parser::operators::{Operand, Operation};
use crate::parser::selectors::{
    Dotted, End, Head, Qualident, Qualified, Rest, Segment, Select, SuperSuffix,
};
use crate::parser::types::{BaseKind, Type, TypeArguments};

pub(super) fn operation_end(operation: &Operation) -> &Token {
    match operation {
        Operation::Operand(operand) => operand_end(operand),
        Operation::Binary(.., right) => operation_end(right),
        Operation::TypeTest(_, _, target) => target_end(target),
    }
}

pub(super) fn target_end(target: &Target) -> &Token {
    match target {
        Target::Type(tested) => match DeclaredType::tested(&tested.ty) {
            DeclaredType::Void { keyword, .. } => &keyword.token,
            DeclaredType::Selected(head) => head.end(),
            DeclaredType::Referenced { head, referenced } => {
                assignment_end(Assignment::from((head, referenced)))
            }
        },
        Target::Binding(_, name) => &name.token,
        Target::Record(_, components) => &components.close.token,
    }
}

fn operand_end(operand: &Operand) -> &Token {
    match operand {
        Operand::Lambda(lambda, rest) => rest.last().map_or_else(|| lambda_end(lambda), rest_end),
        Operand::Cast(cast) => operand_end(&cast.operand),
        Operand::Named(named) => named
            .rest
            .last()
            .map_or_else(|| read_end(&named.name, &named.read), rest_end),
        Operand::Basic(term) => match term.as_ref() {
            BasicTerm::Primitive {
                keyword,
                dimensions,
                suffix,
                rest,
            } => rest
                .last()
                .map(rest_end)
                .or(suffix.as_ref().map(|literal| &literal.keyword.token))
                .or(dimensions.last().map(|dimension| &dimension.close.token))
                .unwrap_or(&keyword.token),
            BasicTerm::Void { literal, rest, .. } => {
                rest.last().map_or(&literal.keyword.token, rest_end)
            }
        },
        Operand::Parenthesized(parenthesized, rest) => {
            rest.last().map_or(&parenthesized.close.token, rest_end)
        }
        Operand::Headed(head, rest) => rest.last().map_or_else(|| head_end(head), rest_end),
        Operand::Annotated(.., split) => &split.reference.name.token,
        Operand::AnnotatedName(annotated) => annotated.rest.last().map_or_else(
            || {
                let base = annotated
                    .class
                    .last()
                    .map_or(&annotated.name, |(_, (_, name))| name);
                qualident_end(base, &annotated.qualident)
            },
            rest_end,
        ),
        Operand::Prefix(_, operand) => operand_end(operand),
        Operand::Postfix(_, operator) => &operator.token,
    }
}

fn lambda_end(lambda: &Lambda) -> &Token {
    match &lambda.body {
        Body::Block(block) => &block.close.token,
        Body::Expression(assigned) => assignment_end(Assignment::from(assigned)),
    }
}

fn read_end<'n>(name: &'n Lexeme, read: &'n Read) -> &'n Token {
    match read {
        Read::Typed {
            typed: Typed::Array(arrayed),
            ..
        } => match &arrayed.suffix {
            Some(literal) => &literal.keyword.token,
            None => {
                &arrayed
                    .dimensions
                    .last()
                    .unwrap_or(&arrayed.first)
                    .close
                    .token
            }
        },
        Read::Typed {
            typed: Typed::Generic(generic),
            ..
        } => match generic.dimensions.last() {
            Some(dimension) => &dimension.close.token,
            None => generic.members.last().map_or_else(
                || named_end(name, Some(&generic.arguments)),
                |(_, (member, arguments))| named_end(member, arguments.as_ref()),
            ),
        },
        Read::ClassLiteral { literal, .. } => &literal.keyword.token,
        Read::Referenced { fields } => fields.last().map_or(&name.token, |(_, field)| &field.token),
        Read::Qualified(qualident) => qualident_end(name, qualident),
    }
}

fn qualident_end<'n>(name: &'n Lexeme, qualident: &'n Qualident) -> &'n Token {
    match &qualident.end {
        Some(End::Call(call)) => &call.close.token,
        Some(End::Index(index)) => &index.close.token,
        Some(End::Dotted(_, qualified)) => match qualified.as_ref() {
            Qualified::Class(keyword) | Qualified::This(keyword) => &keyword.token,
            Qualified::Super(_, suffix) => super_end(suffix),
            Qualified::Created(inner) => instance_end(&inner.instance),
            Qualified::Invoked(invoked) => &invoked.call.close.token,
        },
        None => qualident
            .segments
            .last()
            .map_or(&name.token, |(_, segment)| match segment {
                Segment::Field(field) | Segment::Typed(_, field) => &field.token,
            }),
    }
}

fn head_end(head: &Head) -> &Token {
    match head {
        Head::Literal(literal) => &literal.token,
        Head::Negative(_, Negated(literal, _)) => &literal.token,
        Head::This(keyword, call) => call
            .as_ref()
            .map_or(&keyword.token, |call| &call.close.token),
        Head::Super(_, suffix) => super_end(suffix),
        Head::Created(creator) => match &creator.created {
            Created::Class(instance) => instance_end(instance),
            Created::Initialized { initializer, .. } => &initializer.close.token,
            Created::Sized {
                first, more, empty, ..
            } => match empty.last() {
                Some(dimension) => &dimension.close.token,
                None => &more.last().unwrap_or(first).close.token,
            },
        },
        Head::Invocation { call, .. } => &call.close.token,
        Head::Switch(switch) => &switch.block.close.token,
    }
}

pub(super) fn rest_end(rest: &Rest) -> &Token {
    match rest {
        Rest::Index(index) => &index.close.token,
        Rest::Reference(reference) => &reference.name.token,
        Rest::Dotted(_, Dotted::Super(_, call)) => &call.close.token,
        Rest::Dotted(_, Dotted::Created(inner)) => instance_end(&inner.instance),
        Rest::Dotted(_, Dotted::Select(select)) => select_end(select),
    }
}

fn super_end(suffix: &SuperSuffix) -> &Token {
    match suffix {
        SuperSuffix::Call(call) => &call.close.token,
        SuperSuffix::Reference(reference) => &reference.name.token,
        SuperSuffix::Select(_, select) => select_end(select),
    }
}

fn select_end(select: &Select) -> &Token {
    match select {
        Select::Field(name) => &name.token,
        Select::Invoked(invoked) => &invoked.call.close.token,
    }
}

fn instance_end<A>(instance: &Instance<A>) -> &Token {
    match &instance.body {
        Some(body) => &body.close.token,
        None => &instance.call.close.token,
    }
}

pub(super) fn type_end(ty: &Type) -> &Token {
    match (ty.dimensions.last(), &ty.base.kind) {
        (Some(dimension), _) => &dimension.close.token,
        (None, BaseKind::Primitive(keyword)) => &keyword.token,
        (None, BaseKind::Class(class)) => class.members.last().map_or_else(
            || named_end(&class.name.lexeme, class.arguments.as_ref()),
            |member| named_end(&member.name, member.arguments.as_ref()),
        ),
    }
}

pub(super) fn named_end<'n>(name: &'n Lexeme, arguments: Option<&'n TypeArguments>) -> &'n Token {
    match arguments.map(|arguments| &arguments.close) {
        Some(Closing::Whole(close) | Closing::Split(close)) => &close.token,
        None => &name.token,
    }
}

pub(super) fn annotation_end(annotation: &Annotation) -> &Token {
    match &annotation.arguments {
        AnnotationArguments::Bare => {
            &annotation
                .name
                .rest
                .last()
                .map_or(&annotation.name.first, |(_, name)| name)
                .token
        }
        AnnotationArguments::Closed(arguments) => &arguments.close.token,
        AnnotationArguments::Unclosed(unclosed) => {
            &unclosed
                .dimensions
                .last()
                .map_or(&unclosed.keyword, |dimension| &dimension.close)
                .token
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{annotation_end, operation_end, read_end};
    use crate::gjf::visitor::expressions::operation_start;
    use crate::parser::blocks::{BlockStatement, Executable, Statement, StatementExpression};
    use crate::parser::compilation_unit::Item;
    use crate::parser::declarations::{Body, Initializer, Member};
    use crate::parser::modifiers::Modifier;
    use crate::parser::operators::{Operand, Operation};

    #[test]
    fn when_operation_end_with_each_shape_it_ends_in_then_returns_its_last_token() {
        let expressions = [
            "a + b",
            "a instanceof B",
            "a instanceof B b",
            "a instanceof B(var c)",
            "a instanceof void",
            "a instanceof B<T>[]::m++",
            "a instanceof B<T>[]::m.n",
            "a instanceof B<T>[]::m",
            "a instanceof B<T>[]::m + c",
            "a instanceof int",
            "a instanceof int[]",
            "a instanceof B<T>",
            "a instanceof B<T>.C",
            "a instanceof B<T>.C<U>",
            "a instanceof B<T>.C[]",
            "a instanceof B<T>.C[][]",
            "a instanceof a.B",
            "a instanceof a.B<T>",
            "a instanceof B<C<D>>",
            "a instanceof B[]<T>",
            "a instanceof B[].C",
            "a instanceof B[].C<T>",
            "a instanceof B[]<T>.C[]",
            "a instanceof B[]<T>.C[][]",
            "() -> {}",
            "x -> x",
            "x -> x ? y : z",
            "x -> {}.toString()",
            "(T) x",
            "a",
            "a.b",
            "a.b()",
            "a.<T>b()",
            "a.b[0]",
            "a[0]",
            "a[0][1]",
            "A.class",
            "A.this",
            "A.super.m()",
            "A.super::m",
            "A.super.f",
            "a.new B()",
            "a.new B() {}",
            "a::b",
            "a.b::c",
            "String[].class",
            "String[][].class",
            "String[]::new",
            "List<String>::new",
            "int.class",
            "int[].class",
            "int[][].class",
            "int[]::new",
            "void.class",
            "void.class.getName()",
            "(a)",
            "(a).b",
            "(a)::b",
            "1",
            "-2147483648",
            "this",
            "this.a",
            "f().a",
            "f().b()",
            "f().new B()",
            "f().new B() {}",
            "super.m()",
            "super::m",
            "super.f",
            "new A()",
            "new A() {}",
            "new int[] {1}",
            "new int[1]",
            "new int[1][2]",
            "new int[1][]",
            "switch (a) { default -> 1; }",
            "@A B::m",
            "f().super()",
            "this()",
            "super()",
            "<T>this()",
            "-a",
            "a++",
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

            let end = operation_end(&assigned.target.condition);

            let start = operation_start(&assigned.target.condition).start;
            assert_eq!(&source[start..end.end], expression);
        }
    }

    #[test]
    fn when_operation_end_with_an_annotated_name_then_returns_its_last_token() {
        let targets = ["a.@A B", "a.@A B.c", "a.@A B.c()", "a.@A B.c().d"];
        for target in targets {
            let source = format!("void m() {{ {target} = 1; }}");
            let unit = crate::parser::parse(&source).expect("the source parses");
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{target}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{target}");
            };
            let Body::Block(block) = &method.body else {
                panic!("{target}");
            };
            let [
                BlockStatement::Read(Statement::Executable(Executable::Expression {
                    expression: StatementExpression(assigned),
                    ..
                })),
            ] = block.statements.as_slice()
            else {
                panic!("{target}");
            };

            let end = operation_end(&assigned.target.condition);

            let start = operation_start(&assigned.target.condition).start;
            assert_eq!(&source[start..end.end], target);
        }
    }

    #[test]
    fn when_read_end_with_each_read_then_returns_the_last_token_before_its_rest() {
        let cases = [
            ("String[]::new", "String[]"),
            ("String[][]::new", "String[][]"),
            ("String[].class", "String[].class"),
            ("A<T>::new", "A<T>"),
            ("A<T>[]::new", "A<T>[]"),
            ("A<T>.B::new", "A<T>.B"),
            ("A<T>.B<U>::new", "A<T>.B<U>"),
            ("A.class", "A.class"),
            ("a::b", "a"),
            ("a.b::c", "a.b"),
            ("a.b", "a.b"),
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
            let Operation::Operand(Operand::Named(named)) = &assigned.target.condition else {
                panic!("{expression}");
            };

            let end = read_end(&named.name, &named.read);

            assert_eq!(&source[11..end.end], expected, "{expression}");
        }
    }

    #[test]
    fn when_annotation_end_with_each_argument_form_then_returns_its_last_token() {
        let cases = [
            ("@A int f() {}", "@A"),
            ("@A.B int f() {}", "@A.B"),
            ("@A(1) int f() {}", "@A(1)"),
            ("<T> @A( int f() {}", "@A( int"),
            ("<T> @A( int[] f() {}", "@A( int[]"),
        ];
        for (source, annotation) in cases {
            let unit = crate::parser::parse(source).unwrap();
            let [Item::Member(member)] = unit.unit.items.as_slice() else {
                panic!("{source}");
            };
            let Member::Method(method) = member.as_ref() else {
                panic!("{source}");
            };
            let Some(Modifier::Annotation(last)) = method.modifiers.modifiers.last() else {
                panic!("{source}");
            };

            let end = annotation_end(last);

            assert_eq!(&source[last.at.token.start..end.end], annotation);
        }
    }
}
