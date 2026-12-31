use std::marker::PhantomData;

use super::grammar::{
    Ahead, Alt, COMMA, DOT, End, Expect, Fail, Failure, Grammar, IDENTIFIER, Input, Is, LEFT_BRACE,
    Lexeme, Many, Map, Message, Name, Not, Opt, RIGHT_BRACE, Ran, Refuse, Rule, SEMICOLON, STAR,
    STATIC, Seq, Word,
};
use crate::lexer::token::{Punct, TokenKind};

#[derive(Clone)]
pub(crate) struct QualifiedName {
    pub(crate) first: Lexeme,
    pub(crate) rest: Vec<(Lexeme, Lexeme)>,
}

#[derive(Clone)]
pub(crate) struct PackageBody {
    pub(crate) name: QualifiedName,
    pub(crate) semicolon: Lexeme,
}

#[derive(Clone)]
pub(crate) enum Import {
    Module {
        module: Lexeme,
        name: QualifiedName,
        semicolon: Lexeme,
    },
    Type {
        static_: Option<Lexeme>,
        first: Lexeme,
        dot: Lexeme,
        tail: ImportTail,
        semicolon: Lexeme,
    },
}

#[derive(Clone)]
pub(crate) enum ImportTail {
    Star(Lexeme),
    Names {
        name: Lexeme,
        more: Vec<(Lexeme, Lexeme)>,
        star: Option<(Lexeme, Lexeme)>,
    },
}

#[derive(Clone)]
pub(crate) struct ModuleBody {
    pub(crate) name: QualifiedName,
    pub(crate) left: Lexeme,
    pub(crate) directives: Vec<Directive>,
    pub(crate) right: Lexeme,
}

#[derive(Clone)]
pub(crate) struct Targets {
    pub(crate) to: Lexeme,
    pub(crate) first: QualifiedName,
    pub(crate) rest: Vec<(Lexeme, QualifiedName)>,
}

#[derive(Clone)]
pub(crate) enum Directive {
    Requires {
        word: Lexeme,
        modifiers: Vec<Lexeme>,
        name: QualifiedName,
        semicolon: Lexeme,
    },
    Exports {
        word: Lexeme,
        name: QualifiedName,
        targets: Option<Targets>,
        semicolon: Lexeme,
    },
    Provides {
        word: Lexeme,
        name: QualifiedName,
        with: Lexeme,
        first: QualifiedName,
        rest: Vec<(Lexeme, QualifiedName)>,
        semicolon: Lexeme,
    },
    Uses {
        word: Lexeme,
        name: QualifiedName,
        semicolon: Lexeme,
    },
}

type QualifiedNameGrammar =
    Map<Seq<Name, Many<Seq<Is, Name>>>, fn((Lexeme, Vec<(Lexeme, Lexeme)>)) -> QualifiedName>;

type QualifiedNames = Many<Seq<Is, QualifiedNameGrammar>>;

pub(super) const QUALIFIED_NAME: QualifiedNameGrammar =
    Map(Seq(Name, Many(Seq(DOT, Name))), |(first, rest)| {
        QualifiedName { first, rest }
    });

type PackageBodyGrammar =
    Map<Seq<QualifiedNameGrammar, Is>, fn((QualifiedName, Lexeme)) -> PackageBody>;

pub(super) const PACKAGE_BODY: PackageBodyGrammar =
    Map(Seq(QUALIFIED_NAME, SEMICOLON), |(name, semicolon)| {
        PackageBody { name, semicolon }
    });

type ModuleImport = Map<
    Seq<Ahead<Word, Is>, Seq<QualifiedNameGrammar, Is>>,
    fn((Lexeme, (QualifiedName, Lexeme))) -> Import,
>;

type NamesTail = Map<
    Seq<Name, Seq<Many<Seq<Ahead<Is, Not>, Name>>, Opt<Seq<Is, Is>>>>,
    fn((Lexeme, (Vec<(Lexeme, Lexeme)>, Option<(Lexeme, Lexeme)>))) -> ImportTail,
>;

type TypeImport = Map<
    Seq<Seq<Opt<Is>, Name>, Seq<Seq<Is, Alt<Map<Is, fn(Lexeme) -> ImportTail>, NamesTail>>, Is>>,
    fn(((Option<Lexeme>, Lexeme), ((Lexeme, ImportTail), Lexeme))) -> Import,
>;

pub(super) const IMPORT: Alt<ModuleImport, TypeImport> = Alt(
    Map(
        Seq(
            Ahead(Word("module"), IDENTIFIER),
            Seq(QUALIFIED_NAME, SEMICOLON),
        ),
        |(module, (name, semicolon))| Import::Module {
            module,
            name,
            semicolon,
        },
    ),
    Map(
        Seq(
            Seq(Opt(STATIC), Name),
            Seq(
                Seq(
                    DOT,
                    Alt(
                        Map(STAR, ImportTail::Star),
                        Map(
                            Seq(
                                Name,
                                Seq(
                                    Many(Seq(Ahead(DOT, Not(TokenKind::Punct(Punct::Star))), Name)),
                                    Opt(Seq(DOT, STAR)),
                                ),
                            ),
                            |(name, (more, star))| ImportTail::Names { name, more, star },
                        ),
                    ),
                ),
                SEMICOLON,
            ),
        ),
        |((static_, first), ((dot, tail), semicolon))| Import::Type {
            static_,
            first,
            dot,
            tail,
            semicolon,
        },
    ),
);

#[derive(Clone, Copy)]
pub(super) struct RequiresModifiers;

impl Grammar for RequiresModifiers {
    type Output = Vec<Lexeme>;
    type Failure = Failure;
    fn run<'a>(&self, input: Input<'a>) -> Ran<'a, Vec<Lexeme>> {
        requires_modifiers(Vec::new(), input)
    }
}

fn requires_modifiers(mut read: Vec<Lexeme>, input: Input<'_>) -> Ran<'_, Vec<Lexeme>> {
    let (word, rest) = Opt(Alt(
        Ahead(
            Ahead(Word("transitive"), Not(TokenKind::Punct(Punct::Semicolon))),
            Not(TokenKind::Punct(Punct::Dot)),
        ),
        STATIC,
    ))
    .run(input)?;
    match word {
        None => Ok((read, rest)),
        Some(modifier)
            if read
                .iter()
                .any(|earlier| earlier.token.kind == modifier.token.kind) =>
        {
            Fail(Message::RepeatedModifier, Rule::Current, PhantomData).run(input)
        }
        Some(modifier) => {
            read.push(modifier);
            requires_modifiers(read, rest)
        }
    }
}

type Requires = Map<
    Seq<Seq<Word, RequiresModifiers>, Seq<QualifiedNameGrammar, Is>>,
    fn(((Lexeme, Vec<Lexeme>), (QualifiedName, Lexeme))) -> Directive,
>;

type TargetsGrammar = Map<
    Seq<Word, Seq<QualifiedNameGrammar, QualifiedNames>>,
    fn((Lexeme, (QualifiedName, Vec<(Lexeme, QualifiedName)>))) -> Targets,
>;

type Exports = Map<
    Seq<Seq<Alt<Word, Word>, QualifiedNameGrammar>, Seq<Opt<TargetsGrammar>, Is>>,
    fn(((Lexeme, QualifiedName), (Option<Targets>, Lexeme))) -> Directive,
>;

type ProvidesOutput = (
    (Lexeme, QualifiedName),
    (
        (Lexeme, QualifiedName),
        (Vec<(Lexeme, QualifiedName)>, Lexeme),
    ),
);

type Provides = Map<
    Seq<
        Seq<Word, QualifiedNameGrammar>,
        Seq<Seq<Expect, QualifiedNameGrammar>, Seq<QualifiedNames, Is>>,
    >,
    fn(ProvidesOutput) -> Directive,
>;

type Uses = Map<
    Seq<Seq<Word, QualifiedNameGrammar>, Is>,
    fn(((Lexeme, QualifiedName), Lexeme)) -> Directive,
>;

type DirectiveGrammar = Alt<Requires, Alt<Exports, Alt<Provides, Alt<Uses, Refuse<Directive>>>>>;

const DIRECTIVE: DirectiveGrammar = Alt(
    Map(
        Seq(
            Seq(Word("requires"), RequiresModifiers),
            Seq(QUALIFIED_NAME, SEMICOLON),
        ),
        |((word, modifiers), (name, semicolon))| Directive::Requires {
            word,
            modifiers,
            name,
            semicolon,
        },
    ),
    Alt(
        Map(
            Seq(
                Seq(Alt(Word("exports"), Word("opens")), QUALIFIED_NAME),
                Seq(
                    Opt(Map(
                        Seq(
                            Word("to"),
                            Seq(QUALIFIED_NAME, Many(Seq(COMMA, QUALIFIED_NAME))),
                        ),
                        |(to, (first, rest))| Targets { to, first, rest },
                    )),
                    SEMICOLON,
                ),
            ),
            |((word, name), (targets, semicolon))| Directive::Exports {
                word,
                name,
                targets,
                semicolon,
            },
        ),
        Alt(
            Map(
                Seq(
                    Seq(Word("provides"), QUALIFIED_NAME),
                    Seq(
                        Seq(Expect(Word("with")), QUALIFIED_NAME),
                        Seq(Many(Seq(COMMA, QUALIFIED_NAME)), SEMICOLON),
                    ),
                ),
                |((word, name), ((with, first), (rest, semicolon)))| Directive::Provides {
                    word,
                    name,
                    with,
                    first,
                    rest,
                    semicolon,
                },
            ),
            Alt(
                Map(
                    Seq(Seq(Word("uses"), QUALIFIED_NAME), SEMICOLON),
                    |((word, name), semicolon)| Directive::Uses {
                        word,
                        name,
                        semicolon,
                    },
                ),
                Refuse(
                    TokenKind::Identifier,
                    Message::InvalidModuleDirective,
                    Rule::Current,
                    PhantomData,
                ),
            ),
        ),
    ),
);

type ModuleBodyOutput = ((QualifiedName, Lexeme), (Vec<Directive>, (Lexeme, ())));

type ModuleBodyGrammar = Map<
    Seq<Seq<QualifiedNameGrammar, Is>, Seq<Many<DirectiveGrammar>, Seq<Is, End>>>,
    fn(ModuleBodyOutput) -> ModuleBody,
>;

pub(super) const MODULE_BODY: ModuleBodyGrammar = Map(
    Seq(
        Seq(QUALIFIED_NAME, LEFT_BRACE),
        Seq(Many(DIRECTIVE), Seq(RIGHT_BRACE, End)),
    ),
    |((name, left), (directives, (right, ())))| ModuleBody {
        name,
        left,
        directives,
        right,
    },
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::literals::Overflow;
    use crate::parser::{Diagnostic, ParseError, Parser, Scanned};

    type Read<'c> = (&'c [&'c str], usize);

    #[test]
    fn when_requires_modifiers_with_each_list_then_returns_its_words_or_the_repeated_one() {
        let cases: [(&str, Result<Read, usize>); 18] = [
            ("a;", Ok((&[], 0))),
            ("", Ok((&[], 0))),
            ("static", Ok((&["static"], 1))),
            ("static a", Ok((&["static"], 1))),
            ("transitive a", Ok((&["transitive"], 1))),
            ("transitive", Ok((&["transitive"], 1))),
            ("transitive;", Ok((&[], 0))),
            ("transitive.a", Ok((&[], 0))),
            ("static transitive a", Ok((&["static", "transitive"], 2))),
            ("transitive static a", Ok((&["transitive", "static"], 2))),
            ("static transitive;", Ok((&["static"], 1))),
            ("transitive transitive;", Ok((&["transitive"], 1))),
            ("transitive transitive.a", Ok((&["transitive"], 1))),
            ("static static a", Err(7)),
            ("static static static", Err(7)),
            ("transitive static static", Err(18)),
            ("static transitive static", Err(18)),
            ("transitive transitive a", Err(11)),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect("the source lexes");
            let scan = Parser::from(&scanned).scan;

            let ran = requires_modifiers(
                Vec::new(),
                Input {
                    scan,
                    pos: 0,
                    severed: None,
                    overflow: Overflow::Failing,
                },
            );

            let read = ran
                .map(|(words, rest)| {
                    let texts: Vec<_> = words
                        .iter()
                        .map(|word| &source[word.token.start..word.token.end])
                        .collect();
                    (texts, rest.pos)
                })
                .map_err(|failure| scan.error(failure));
            let expected = expected
                .map(|(words, pos)| (words.to_vec(), pos))
                .map_err(|offset| {
                    ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: "repeated modifier".to_owned(),
                    })
                });
            assert_eq!(read, expected, "{source}");
        }
    }
}
