use std::marker::PhantomData;

use super::grammar::{
    Ahead, Alt, COMMA, Check, DOT, End, Expect, Failure, IDENTIFIER, Is, LEFT_BRACE, Lexeme, Many,
    Map, Message, Name, Not, Opt, Proposition, RIGHT_BRACE, Reason, Refuse, Rule, SEMICOLON, STAR,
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

type RequiresModifiers = Check<
    Many<Alt<Ahead<Ahead<Word, Not>, Not>, Is>>,
    fn(Vec<Lexeme>) -> Result<Vec<Lexeme>, Failure>,
>;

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
            Seq(
                Word("requires"),
                Check(
                    Many(Alt(
                        Ahead(
                            Ahead(Word("transitive"), Not(TokenKind::Punct(Punct::Semicolon))),
                            Not(TokenKind::Punct(Punct::Dot)),
                        ),
                        STATIC,
                    )),
                    |modifiers| {
                        let repeated = modifiers.iter().enumerate().find(|(index, modifier)| {
                            modifiers[..*index]
                                .iter()
                                .any(|earlier| earlier.token.kind == modifier.token.kind)
                        });
                        match repeated {
                            Some((_, modifier)) => Err(Failure {
                                reason: Reason::Failed(Proposition {
                                    message: Message::RepeatedModifier,
                                    rule: Rule::Current,
                                    at: modifier.at,
                                    severed: None,
                                }),
                                committed: true,
                            }),
                            None => Ok(modifiers),
                        }
                    },
                ),
            ),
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
