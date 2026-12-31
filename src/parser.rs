pub(crate) mod annotated;
pub(crate) mod blocks;
pub(crate) mod case_labels;
pub(crate) mod compilation_unit;
pub(crate) mod continued;
pub(crate) mod control;
pub(crate) mod creators;
pub(crate) mod declarations;
mod deprecation;
pub(crate) mod grammar;
pub(crate) mod instanceof;
pub(crate) mod lambdas;
pub(crate) mod literals;
pub(crate) mod modifiers;
pub(crate) mod names;
pub(crate) mod operators;
pub(crate) mod parens;
pub(crate) mod patterns;
pub(crate) mod pretty;
pub(crate) mod projection;
pub(crate) mod recovered;
pub(crate) mod selectors;
mod spelling;
pub(crate) mod switch;
pub mod syntax;
pub(crate) mod type_declarations;
pub(crate) mod types;
pub(crate) mod units;

use crate::lexer;
use crate::lexer::token::{LexError, Punct, Token, TokenClass, TokenKind};
use crate::lexer::unicode_escapes::Translated;
use crate::parser::syntax::{Element, Node};
use crate::pipeline;
use grammar::{Failure, Grammar, Input, Lexeme, Reading, Severed};
use literals::Overflow;
use projection::{Piece, Tree};
use std::cell::{Cell, RefCell};

#[derive(Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub offset: usize,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    Diagnostic(Diagnostic),
    Unplaced(String),
}

impl From<ParseError> for pipeline::Rejection {
    fn from(error: ParseError) -> Self {
        match error {
            ParseError::Diagnostic(Diagnostic { offset, message }) => pipeline::Rejection {
                position: pipeline::Position::Offset(offset),
                message,
            },
            ParseError::Unplaced(message) => pipeline::Rejection {
                position: pipeline::Position::Placed(None),
                message,
            },
        }
    }
}

const PREMATURE_EOF: &str = "reached end of file while parsing";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Within,
    End,
}

#[derive(Debug)]
struct Scanned {
    source: String,
    text: Translated,
    tokens: Vec<Token>,
    significant: Vec<usize>,
    end_of_file: usize,
    lexemes: Vec<Lexeme>,
    closing: Vec<Option<usize>>,
    severed: RefCell<Vec<Severed>>,
    asked: Cell<Asked>,
}

#[derive(Debug)]
struct Stopped {
    before: Box<Scanned>,
    error: LexError,
}

#[derive(Clone, Copy)]
struct Scan<'a> {
    scanned: &'a Scanned,
    pushback: grammar::PushBack,
    pushed: Option<usize>,
    this: grammar::ThisIdent,
    attempt: grammar::Attempt,
    mode: operators::Mode,
}

struct Parser<'a> {
    scan: Scan<'a>,
    pos: usize,
    raw: usize,
    severed: Option<usize>,
}

pub struct Unit {
    pub(crate) unit: compilation_unit::CompilationUnit,
    scanned: Scanned,
    severed: Option<usize>,
    pub text: Translated,
}

struct Split(Vec<Token>);

impl Scan<'_> {
    fn split(&self, last: Option<usize>) -> Split {
        let log = self.scanned.severed.borrow();
        let severed: Vec<&Severed> = std::iter::successors(last, |&at| log[at].earlier)
            .map(|at| &log[at])
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let raw = |cut: &&Severed| self.scanned.significant[cut.piece.at];
        let tokens = &self.scanned.tokens;
        let (mut split, kept) = severed
            .chunk_by(|earlier, later| earlier.piece.at == later.piece.at)
            .filter_map(<[&Severed]>::split_last)
            .fold(
                (Vec::with_capacity(tokens.len() + severed.len()), 0),
                |(mut split, kept), (last, earlier)| {
                    let at = raw(last);
                    split.extend_from_slice(&tokens[kept..at]);
                    split.extend(earlier.iter().map(|cut| cut.piece.token));
                    split.extend([last.piece.token, last.rest]);
                    (split, at + 1)
                },
            );
        split.extend_from_slice(&tokens[kept..]);
        Split(split)
    }
}

impl Unit {
    pub fn tokens(&self) -> Vec<Token> {
        let Split(tokens) = Parser::from(&self.scanned).scan.split(self.severed);
        tokens
    }
}

impl From<&Unit> for Node {
    fn from(unit: &Unit) -> Self {
        let mut parser = Parser {
            severed: unit.severed,
            ..Parser::from(&unit.scanned)
        };
        let Node { kind, children } = parser.weave(Tree::from(unit.unit.clone()));
        let tokens = unit.tokens();
        let rest = tokens.get(parser.raw..).unwrap_or_default();
        Node {
            kind,
            children: children
                .into_iter()
                .chain(rest.iter().map(|t| Element::Token(*t)))
                .collect(),
        }
    }
}

pub fn parse(source: &str) -> Result<Unit, ParseError> {
    match Scanned::new(source) {
        Ok((scanned, text)) => {
            let mut parser = Parser::from(&scanned);
            let unit = parser.read(compilation_unit::CompilationUnitGrammar)?;
            let severed = parser.severed;
            Ok(Unit {
                unit,
                scanned,
                severed,
                text,
            })
        }
        Err(Stopped { before, error }) => {
            let scan = Parser::from(&*before).scan;
            let parsed = compilation_unit::CompilationUnitGrammar.run(Input {
                scan,
                pos: 0,
                severed: None,
                overflow: Overflow::Failing,
            });
            match parsed.map_err(|failure| scan.reading(failure)) {
                Err(Reading::Short(first)) => Err(first),
                Ok(_) | Err(Reading::NotKnown) => Err(ParseError::Diagnostic(Diagnostic {
                    offset: error.offset,
                    message: error.kind.to_string(),
                })),
            }
        }
    }
}

impl<'a> From<&'a Scanned> for Parser<'a> {
    fn from(scanned: &'a Scanned) -> Self {
        Parser {
            scan: Scan {
                scanned,
                pushback: grammar::PushBack::Refused,
                pushed: None,
                this: grammar::ThisIdent::Refused,
                attempt: grammar::Attempt::Only,
                mode: operators::Mode::Type,
            },
            pos: 0,
            raw: 0,
            severed: None,
        }
    }
}

impl Scanned {
    fn lexeme(&self, at: usize) -> Option<Lexeme> {
        match self.lexemes.get(at) {
            Some(lexeme) => Some(*lexeme),
            None => {
                self.asked.set(Asked::End);
                None
            }
        }
    }

    fn new(source: &str) -> Result<(Self, Translated), Stopped> {
        let lexer::Read {
            lexed: lexer::Lexed { tokens, text },
            end,
        } = lexer::read(source);
        let significant = tokens
            .iter()
            .enumerate()
            .filter(|(_, t)| matches!(t.kind.class(), TokenClass::Significant))
            .map(|(i, _)| i)
            .collect::<Vec<usize>>();
        let mut closing = vec![None; significant.len()];
        let mut open = Vec::new();
        for (position, &index) in significant.iter().enumerate() {
            match tokens[index].kind {
                TokenKind::Punct(Punct::LParen) => open.push(position),
                TokenKind::Punct(Punct::RParen) => {
                    if let Some(start) = open.pop() {
                        closing[start] = Some(position);
                    }
                }
                _ => {}
            }
        }
        let lexemes = significant
            .iter()
            .enumerate()
            .map(|(at, &index)| Lexeme {
                token: tokens[index],
                at,
            })
            .collect();
        let end_of_file = tokens
            .iter()
            .rev()
            .take_while(|token| matches!(token.kind.class(), TokenClass::Trivia))
            .filter_map(|token| match token.kind {
                TokenKind::Eof => Some(token.start),
                TokenKind::Whitespace => source[token.start..token.end]
                    .match_indices(['\u{1a}', '\\'])
                    .map(|(within, _)| token.start + within)
                    .find(|&at| text.decoded(at, at + 1) == "\u{1a}"),
                _ => None,
            })
            .last()
            .unwrap_or(source.len());
        let scanned = Scanned {
            source: source.to_owned(),
            text: text.clone(),
            tokens,
            significant,
            end_of_file,
            lexemes,
            closing,
            severed: RefCell::new(Vec::new()),
            asked: Cell::new(Asked::Within),
        };
        match end {
            lexer::End::Source => Ok((scanned, text)),
            lexer::End::BadToken(error) => Err(Stopped {
                before: Box::new(scanned),
                error,
            }),
        }
    }
}

impl Parser<'_> {
    fn token(&self, n: usize) -> Option<Token> {
        match (n, self.scan.pending(self.pos, self.severed)) {
            (0, Some(rest)) => Some(rest),
            _ => self
                .scan
                .scanned
                .lexeme(self.pos + n)
                .map(|lexeme| lexeme.token),
        }
    }

    fn kind(&self, n: usize) -> TokenKind {
        match self.token(n) {
            Some(token) => token.kind,
            None => TokenKind::Eof,
        }
    }

    fn read<G: Grammar<Failure = Failure>>(&mut self, grammar: G) -> Result<G::Output, ParseError> {
        let input = Input {
            scan: self.scan,
            pos: self.pos,
            severed: self.severed,
            overflow: Overflow::Failing,
        };
        match grammar.run(input) {
            Ok((output, rest)) => {
                self.scan = rest.scan;
                self.pos = rest.pos;
                self.severed = rest.severed;
                Ok(output)
            }
            Err(failure) => Err(self.scan.error(failure)),
        }
    }

    fn weave(&mut self, tree: Tree) -> Node {
        let split = self.scan.split(self.severed);
        self.woven(tree, &split)
    }

    fn woven(&mut self, tree: Tree, split: &Split) -> Node {
        let children = tree
            .children
            .into_iter()
            .flat_map(|piece| self.thread(piece, split))
            .collect();
        Node {
            kind: tree.kind,
            children,
        }
    }

    fn thread(&mut self, piece: Piece, split: &Split) -> Vec<Element> {
        match piece {
            Piece::Token(lexeme) => {
                let Split(tokens) = split;
                let end = tokens.partition_point(|token| token.start <= lexeme.token.start);
                let woven = tokens[self.raw..end]
                    .iter()
                    .copied()
                    .map(Element::Token)
                    .collect();
                self.raw = end;
                woven
            }
            Piece::Tree(tree) => vec![Element::Node(self.woven(tree, split))],
        }
    }
}

const RECEIVER_THIS: &str =
    "as of release 8, 'this' is allowed as the parameter name for the receiver type only (...)";

const ASSERT_KEYWORD: &str =
    "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier";
const ENUM_KEYWORD: &str =
    "as of release 5, 'enum' is a keyword, and may not be used as an identifier";
const DECLARATION_EXPECTED: &str =
    "class, interface, annotation type, enum, record, method or field expected";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeContext {
    Record(grammar::Lexeme),
    Interface,
    Class(Option<grammar::Lexeme>),
    TopLevel,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::syntax::NodeKind;
    use case_labels::{Analyzed, analyze};

    #[test]
    fn when_parse_with_each_construct_then_returns_its_tree_reproducing_the_source() {
        let cases = [
            (
                r#"class A { void f() { var[] x @A [] = null; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ArrayType (ClassType) (Dimension)) (VariableDeclarator (Dimension (Annotation (QualifiedName))) (Literal))))))))"#,
            ),
            (
                r#"class A { Object f = a<b>::new; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (MethodReference (ClassType (TypeArguments (ClassType)))))))))"#,
            ),
            (
                r#"class A { Object f = a<b>.c<d>[] @A []::new; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (MethodReference (ArrayType (ClassType (TypeArguments (ClassType)) (TypeArguments (ClassType))) (Dimension) (Dimension (Annotation (QualifiedName))))))))))"#,
            ),
            (
                r#"package a.b; import java.util.List; import static a.B.c; import a.*; import module java.base; class A {}"#,
                r#"(CompilationUnit (PackageDecl (Modifiers) (QualifiedName)) (ImportDecl) (ImportDecl) (ImportDecl) (ImportDecl) (ClassDecl (Modifiers) (ClassBody)))"#,
            ),
            (
                r#"@Deprecated package a;"#,
                r#"(CompilationUnit (PackageDecl (Modifiers (Annotation (QualifiedName))) (QualifiedName)))"#,
            ),
            (
                r#"module a.b { requires transitive static c; requires d.e; exports p; exports q to r, s; opens t to u; uses V; provides W with X, Y; }"#,
                r#"(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName) (QualifiedName) (QualifiedName)) (ModuleDirective (QualifiedName) (QualifiedName)) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName) (QualifiedName) (QualifiedName))))"#,
            ),
            (
                r#"class A { void f() { a.<T>super(); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (MethodCall (Name) (TypeArguments (ClassType)) (Arguments))))))))"#,
            ),
            (
                r#"class A { void f() { f().<T>super(); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (MethodCall (MethodCall (Name) (Arguments)) (TypeArguments (ClassType)) (Arguments))))))))"#,
            ),
            (
                r#"enum E { , }"#,
                r#"(CompilationUnit (EnumDecl (Modifiers) (EnumBody)))"#,
            ),
            (
                r#"enum E { , ; int x; }"#,
                r#"(CompilationUnit (EnumDecl (Modifiers) (EnumBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))))"#,
            ),
            (
                r#"enum E { A; B x; }"#,
                r#"(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)) (FieldDecl (Modifiers) (ClassType) (VariableDeclarator)))))"#,
            ),
            (
                r#"class A { Object o = (String @A ... xs) -> {}; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Block)))))))"#,
            ),
            (
                r#"class A { Object o = (void ... x) -> {}; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (Lambda (LambdaParameters (FormalParameter (Modifiers) (VoidType))) (Block)))))))"#,
            ),
            (
                r#"open module m {}"#,
                r#"(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName)))"#,
            ),
            (
                r#"<T> void f() {}"#,
                r#"(CompilationUnit (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (VoidType) (FormalParameters) (Block)))"#,
            ),
            (
                r#"A() {}"#,
                r#"(CompilationUnit (ConstructorDecl (Modifiers) (FormalParameters) (Block)))"#,
            ),
            (
                r#"public sealed class A<T extends B & C, U> extends D<T> implements E, F permits G, H { }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers) (TypeBound (ClassType) (ClassType))) (TypeParameter (Modifiers))) (ExtendsClause (ClassType (TypeArguments (ClassType)))) (ImplementsClause (ClassType) (ClassType)) (PermitsClause (ClassType) (ClassType)) (ClassBody)))"#,
            ),
            (
                r#"sealed interface I permits J {} non-sealed class J implements I {}"#,
                r#"(CompilationUnit (InterfaceDecl (Modifiers) (PermitsClause (ClassType)) (ClassBody)) (ClassDecl (Modifiers) (ImplementsClause (ClassType)) (ClassBody)))"#,
            ),
            (
                r#"interface I<T> extends J, K { default void f() {} static int g() { return 1; } void h(); }"#,
                r#"(CompilationUnit (InterfaceDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (ExtendsClause (ClassType) (ClassType)) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)) (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (Block (ReturnStmt (Literal)))) (MethodDecl (Modifiers) (VoidType) (FormalParameters)))))"#,
            ),
            (
                r#"enum E implements I { A, @Deprecated B(1), C { void f() {} }; private int x; E() {} E(int x) { this.x = x; } }"#,
                r#"(CompilationUnit (EnumDecl (Modifiers) (ImplementsClause (ClassType)) (EnumBody (EnumConstant (Modifiers)) (EnumConstant (Modifiers (Annotation (QualifiedName))) (Arguments (Literal))) (EnumConstant (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)))) (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)) (ConstructorDecl (Modifiers) (FormalParameters) (Block)) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block (ExpressionStmt (Assignment (FieldAccess (This)) (Name))))))))"#,
            ),
            (
                r#"enum F { A, B, }"#,
                r#"(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)) (EnumConstant (Modifiers)))))"#,
            ),
            (
                r#"enum G { ; void f() {} }"#,
                r#"(CompilationUnit (EnumDecl (Modifiers) (EnumBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)))))"#,
            ),
            (
                r#"record R<T>(int x, @A String... rest) implements I { R { } R(int x) { this(x, ""); } static int y; }"#,
                r#"(CompilationUnit (RecordDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType)) (RecordComponent (Modifiers (Annotation (QualifiedName))) (ClassType))) (ImplementsClause (ClassType)) (ClassBody (CompactConstructorDecl (Modifiers) (Block)) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block (ExpressionStmt (MethodCall (This) (Arguments (Name) (Literal)))))) (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator)))))"#,
            ),
            (
                r#"@interface A { int value() default 1; String[] names() default {"a", "b"}; B nested() default @B; }"#,
                r#"(CompilationUnit (AnnotationTypeDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (DefaultValue (Literal))) (MethodDecl (Modifiers) (ArrayType (ClassType) (Dimension)) (FormalParameters) (DefaultValue (ElementValueArray (Literal) (Literal)))) (MethodDecl (Modifiers) (ClassType) (FormalParameters) (DefaultValue (Annotation (QualifiedName)))))))"#,
            ),
            (
                r#"class A { int x = 1, y[] = {1, 2}, z; static { } { } A() {} <T> A(T t) throws E, F {} <T extends Comparable<? super T>> void f(T... ts) {} int g()[] { return null; } abstract void h(); }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal)) (VariableDeclarator (Dimension) (ArrayInitializer (Literal) (Literal))) (VariableDeclarator)) (Initializer (Modifiers) (Block)) (Initializer (Modifiers) (Block)) (ConstructorDecl (Modifiers) (FormalParameters) (Block)) (ConstructorDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (ThrowsClause (ClassType) (ClassType)) (Block)) (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers) (TypeBound (ClassType (TypeArguments (Wildcard (ClassType))))))) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (Block)) (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (Dimension) (Block (ReturnStmt (Literal)))) (MethodDecl (Modifiers) (VoidType) (FormalParameters)))))"#,
            ),
            (
                r#"class A { void f(A this) {} class B { B(A A.this) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (ReceiverParameter (Modifiers) (ClassType))) (Block)) (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters (ReceiverParameter (Modifiers) (ClassType))) (Block)))))))"#,
            ),
            (
                r#"class A { @SuppressWarnings({"a", "b"}) @B(x = 1, y = "s") @C(D.E + "/f", g = H.class) void f(@A final int a, int @B [] b) {} }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (ElementValueArray (Literal) (Literal)))) (Annotation (QualifiedName) (AnnotationArguments (ElementValuePair (Literal)) (ElementValuePair (Literal)))) (Annotation (QualifiedName) (AnnotationArguments (Binary (FieldAccess (Name)) (Literal)) (ElementValuePair (ClassLiteral (ClassType)))))) (VoidType) (FormalParameters (FormalParameter (Modifiers (Annotation (QualifiedName))) (PrimitiveType)) (FormalParameter (Modifiers) (ArrayType (PrimitiveType) (Dimension (Annotation (QualifiedName)))))) (Block)))))"#,
            ),
            (
                r#"class A { List<? extends Number> a; Map<String, List<int[]>> b; Map<?, ?> c; java.util.@A List<@B String> d; int @A [] @B [] e; a.b.C<D>.E<F> g; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (TypeArguments (Wildcard (ClassType)))) (VariableDeclarator)) (FieldDecl (Modifiers) (ClassType (TypeArguments (ClassType) (ClassType (TypeArguments (ArrayType (PrimitiveType) (Dimension)))))) (VariableDeclarator)) (FieldDecl (Modifiers) (ClassType (TypeArguments (Wildcard) (Wildcard))) (VariableDeclarator)) (FieldDecl (Modifiers) (ClassType (Annotation (QualifiedName)) (TypeArguments (ClassType (Annotation (QualifiedName))))) (VariableDeclarator)) (FieldDecl (Modifiers) (ArrayType (PrimitiveType) (Dimension (Annotation (QualifiedName))) (Dimension (Annotation (QualifiedName)))) (VariableDeclarator)) (FieldDecl (Modifiers) (ClassType (TypeArguments (ClassType)) (TypeArguments (ClassType))) (VariableDeclarator)))))"#,
            ),
            (
                r#"class A { void f() { int a; final var b = 1; List<String> c = new ArrayList<>(); int[] d = new int[3]; int e[] = new int[] {1}; long[][] f = new long[2][]; String g = new String @A [2] @B []; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator)) (LocalVariableDecl (Modifiers) (ClassType) (VariableDeclarator (Literal))) (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (ClassType))) (VariableDeclarator (NewClass (ClassType (TypeArguments)) (Arguments)))) (LocalVariableDecl (Modifiers) (ArrayType (PrimitiveType) (Dimension)) (VariableDeclarator (NewArray (PrimitiveType) (Dimension (Literal))))) (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Dimension) (NewArray (ArrayType (PrimitiveType) (Dimension)) (ArrayInitializer (Literal))))) (LocalVariableDecl (Modifiers) (ArrayType (PrimitiveType) (Dimension) (Dimension)) (VariableDeclarator (NewArray (PrimitiveType) (Dimension (Literal)) (Dimension)))) (LocalVariableDecl (Modifiers) (ClassType) (VariableDeclarator (NewArray (ClassType) (Dimension (Annotation (QualifiedName)) (Literal)) (Dimension (Annotation (QualifiedName)))))))))))"#,
            ),
            (
                r#"class A { void f() { r = B<A>.C<void>::m; r = B<A>[]::new; r = a.B<A>::m; r = B<A>.C.D::m; r = B<C<D>>::m; r = B<C<D<E>>>::m; r = B<C<D> >::m; b = a < ((c)) > d; r = B<? extends A>::m; b = a < (c) > d; b = a < c; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType)) (TypeArguments (VoidType)))))) (ExpressionStmt (Assignment (Name) (MethodReference (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType)))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType)))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType (TypeArguments (ClassType)))))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType (TypeArguments (ClassType (TypeArguments (ClassType)))))))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType (TypeArguments (ClassType)))))))) (ExpressionStmt (Assignment (Name) (Binary (Binary (Name) (Parenthesized (Parenthesized (Name)))) (Name)))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (Wildcard (ClassType))))))) (ExpressionStmt (Assignment (Name) (Binary (Binary (Name) (Parenthesized (Name))) (Name)))) (ExpressionStmt (Assignment (Name) (Binary (Name) (Name)))))))))"#,
            ),
            (
                r#"class A { void f() { var x @A [] = null; for (var y @B [] : z) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ClassType) (VariableDeclarator (Dimension (Annotation (QualifiedName))) (Literal))) (ForEachStmt (LocalVariableDecl (Modifiers) (ClassType) (Dimension (Annotation (QualifiedName)))) (Name) (Block)))))))"#,
            ),
            (
                r#"class A { void f() { try (A x[] = null) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (Dimension) (Literal))) (Block)))))))"#,
            ),
            (
                r#"class A { <T> @Q void m() {} }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers))) (VoidType (Annotation (QualifiedName))) (FormalParameters) (Block)))))"#,
            ),
            (
                r#"class A { void f() { r = (_, _) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { r = (var @A [] a) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))))) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { r = (var b @B []) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType) (Dimension (Annotation (QualifiedName))))) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { r = (var[] @C [] c) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension) (Dimension (Annotation (QualifiedName)))))) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { r = (record @D [] d) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))))) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { r = (int _) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { a.@A B.c(); a.b.@A C.d(); a.@A B.c = 1; a.@A B.c++; a.@A B.@C D.e(); a.@A B.c().d(); a.b(); a.<T>b(); f(); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (MethodCall (ClassType (Annotation (QualifiedName))) (Arguments))) (ExpressionStmt (MethodCall (ClassType (Annotation (QualifiedName))) (Arguments))) (ExpressionStmt (Assignment (FieldAccess (ClassType (Annotation (QualifiedName)))) (Literal))) (ExpressionStmt (Postfix (FieldAccess (ClassType (Annotation (QualifiedName)))))) (ExpressionStmt (MethodCall (ClassType (Annotation (QualifiedName)) (Annotation (QualifiedName))) (Arguments))) (ExpressionStmt (MethodCall (MethodCall (ClassType (Annotation (QualifiedName))) (Arguments)) (Arguments))) (ExpressionStmt (MethodCall (Name) (Arguments))) (ExpressionStmt (MethodCall (Name) (TypeArguments (ClassType)) (Arguments))) (ExpressionStmt (MethodCall (Name) (Arguments))))))))"#,
            ),
            (
                r#"class A { void f() { x = @A "s"::length; x = @A this::m; x = @A super::m; x = @A new B()::m; x = @A 'c'::m; x = @A 1::m; x = @A null::m; x = @A new B[0]::m; x = @A "s".length()::m; x = @A a.f()::m; x = @A B::m; x = @A B[]::new; x = @A int[]::new; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (Literal)))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (This)))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (Super)))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (NewClass (ClassType) (Arguments))))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (Literal)))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (Literal)))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (Literal)))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (NewArray (ClassType) (Dimension (Literal)))))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (MethodCall (Literal) (Arguments))))) (ExpressionStmt (Assignment (Name) (MethodReference (Annotation (QualifiedName)) (MethodCall (Name) (Arguments))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (Annotation (QualifiedName)))))) (ExpressionStmt (Assignment (Name) (MethodReference (ArrayType (ClassType (Annotation (QualifiedName))) (Dimension))))) (ExpressionStmt (Assignment (Name) (MethodReference (ArrayType (PrimitiveType (Annotation (QualifiedName))) (Dimension))))))))))"#,
            ),
            (
                r#"class B<T extends void> { void f() { List<@A void> l; x = (A & void) y; r = (void x) -> {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (TypeParameters (TypeParameter (Modifiers) (TypeBound (VoidType)))) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (VoidType (Annotation (QualifiedName))))) (VariableDeclarator)) (ExpressionStmt (Assignment (Name) (Cast (ClassType) (VoidType) (Name)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (VoidType))) (Block)))))))))"#,
            ),
            (
                r#"class A { void f() { b = x instanceof void v; c = o instanceof R(void w); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (InstanceOf (Name) (TypePattern (Modifiers) (VoidType))))) (ExpressionStmt (Assignment (Name) (InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (VoidType)))))))))))"#,
            ),
            (
                r#"class A { void f() { x = (void) y; b = x instanceof void; List<void> l; List<? extends void> m; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Cast (VoidType) (Name)))) (ExpressionStmt (Assignment (Name) (InstanceOf (Name) (Modifiers) (VoidType)))) (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (VoidType))) (VariableDeclarator)) (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (Wildcard (VoidType)))) (VariableDeclarator)))))))"#,
            ),
            (
                r#"class A { void f() { var @A [] x = null; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))) (VariableDeclarator (Literal))))))))"#,
            ),
            (
                r#"record R(a @A ... x) {}"#,
                r#"(CompilationUnit (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (ClassType) (Annotation (QualifiedName)))) (ClassBody)))"#,
            ),
            (
                r#"class A { void f(a @A ... b) { x = c @A []::new; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType) (Annotation (QualifiedName)))) (Block (ExpressionStmt (Assignment (Name) (MethodReference (ArrayType (ClassType) (Dimension (Annotation (QualifiedName))))))))))))"#,
            ),
            (
                r#"class A { void f() { final a @A [] b; @A int @B [] c; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ArrayType (ClassType) (Dimension (Annotation (QualifiedName)))) (VariableDeclarator)) (LocalVariableDecl (Modifiers (Annotation (QualifiedName))) (ArrayType (PrimitiveType) (Dimension (Annotation (QualifiedName)))) (VariableDeclarator)))))))"#,
            ),
            (
                r#"class A { void f() { try (int[].class; a[].class) {} a<b> @A [] c; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (ClassLiteral (ArrayType (PrimitiveType) (Dimension)))) (Resource (ClassLiteral (ArrayType (ClassType) (Dimension))))) (Block)) (LocalVariableDecl (Modifiers) (ArrayType (ClassType (TypeArguments (ClassType))) (Dimension (Annotation (QualifiedName)))) (VariableDeclarator)))))))"#,
            ),
            (
                r#"class A { void f() { try (a<b>.c) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (ResourceSpecification (Resource (ClassType (TypeArguments (ClassType))))) (Block)))))))"#,
            ),
            (
                r#"class A { void f() { if (o instanceof R(var s)) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (IfStmt (Parenthesized (InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType))))) (Block)))))))"#,
            ),
            (
                r#"class A { int f() [] [] { return null; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (Dimension) (Dimension) (Block (ReturnStmt (Literal)))))))"#,
            ),
            (
                r#"class A { void f() { sealed = 1; sealed.f(); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Literal))) (ExpressionStmt (MethodCall (Name) (Arguments))))))))"#,
            ),
            (
                r#"class A { void f() { class L {} record M(int x) {} enum N { X } interface O {} @interface P {} abstract static class Q {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (ClassDecl (Modifiers) (ClassBody))) (LocalClassDecl (RecordDecl (Modifiers) (RecordHeader (RecordComponent (Modifiers) (PrimitiveType))) (ClassBody))) (LocalClassDecl (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers))))) (LocalClassDecl (InterfaceDecl (Modifiers) (ClassBody))) (LocalClassDecl (AnnotationTypeDecl (Modifiers) (ClassBody))) (LocalClassDecl (ClassDecl (Modifiers) (ClassBody))))))))"#,
            ),
            (
                r#"class A { void f() { if (a) b(); else if (c) { d(); } else e(); while (x) y(); do z(); while (w); for (int i = 0, j = 1; i < j; i++, j--) {} for (;;) break; for (i = 0; ; ) continue; for (var x : xs) {} for (final int @A [] y : ys) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (IfStmt (Parenthesized (Name)) (ExpressionStmt (MethodCall (Name) (Arguments))) (IfStmt (Parenthesized (Name)) (Block (ExpressionStmt (MethodCall (Name) (Arguments)))) (ExpressionStmt (MethodCall (Name) (Arguments))))) (WhileStmt (Parenthesized (Name)) (ExpressionStmt (MethodCall (Name) (Arguments)))) (DoStmt (ExpressionStmt (MethodCall (Name) (Arguments))) (Parenthesized (Name))) (ForStmt (ForInit (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal)) (VariableDeclarator (Literal)))) (Binary (Name) (Name)) (ForUpdate (Postfix (Name)) (Postfix (Name))) (Block)) (ForStmt (ForInit) (ForUpdate) (BreakStmt)) (ForStmt (ForInit (Assignment (Name) (Literal))) (ForUpdate) (ContinueStmt)) (ForEachStmt (LocalVariableDecl (Modifiers) (ClassType)) (Name) (Block)) (ForEachStmt (LocalVariableDecl (Modifiers) (ArrayType (PrimitiveType) (Dimension (Annotation (QualifiedName))))) (Name) (Block)))))))"#,
            ),
            (
                r#"class A { void f() { try { a(); } catch (final E | F e) { } catch (G _) { } finally { b(); } try (var x = open(); Y y = z(); w; this.v) { } } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (TryStmt (Block (ExpressionStmt (MethodCall (Name) (Arguments)))) (CatchClause (Modifiers) (CatchType (ClassType) (ClassType)) (Block)) (CatchClause (Modifiers) (CatchType (ClassType)) (Block)) (FinallyClause (Block (ExpressionStmt (MethodCall (Name) (Arguments)))))) (TryStmt (ResourceSpecification (Resource (Modifiers) (ClassType) (MethodCall (Name) (Arguments))) (Resource (Modifiers) (ClassType) (MethodCall (Name) (Arguments))) (Resource (Name)) (Resource (FieldAccess (This)))) (Block)))))))"#,
            ),
            (
                r#"class A { void f() { switch (x) { case 1: case 2, 3: a(); break; default: b(); } switch (y) { case A -> a(); case B, C -> { b(); } default -> throw new E(); } } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchGroup (SwitchLabel (Literal))) (SwitchGroup (SwitchLabel (Literal) (Literal)) (ExpressionStmt (MethodCall (Name) (Arguments))) (BreakStmt)) (SwitchGroup (SwitchLabel) (ExpressionStmt (MethodCall (Name) (Arguments)))))) (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (Name)) (ExpressionStmt (MethodCall (Name) (Arguments)))) (SwitchRule (SwitchLabel (Name) (Name)) (Block (ExpressionStmt (MethodCall (Name) (Arguments))))) (SwitchRule (SwitchLabel) (ThrowStmt (NewClass (ClassType) (Arguments)))))))))))"#,
            ),
            (
                r#"class A { int f(Object o) { return switch (o) { case null, default -> 0; case Integer i when i > 0 -> i; case String s -> s.length(); case Point(int x, var y) -> x; case Box(Point(var a, _), _) -> 1; case E.A -> 2; default -> { yield 3; } }; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (Block (ReturnStmt (SwitchExpr (Name) (SwitchBlock (SwitchRule (SwitchLabel (Literal)) (ExpressionStmt (Literal))) (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType)) (Guard (Binary (Name) (Literal)))) (ExpressionStmt (Name))) (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType))) (ExpressionStmt (MethodCall (Name) (Arguments)))) (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType)) (TypePattern (Modifiers) (ClassType)))) (ExpressionStmt (Name))) (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType)) (MatchAllPattern)) (MatchAllPattern))) (ExpressionStmt (Literal))) (SwitchRule (SwitchLabel (FieldAccess (Name))) (ExpressionStmt (Literal))) (SwitchRule (SwitchLabel) (Block (YieldStmt (Literal))))))))))))"#,
            ),
            (
                r#"class A { void f() { return; label: for (;;) { break label; continue label; } throw e; synchronized (this) { } assert a; assert b : "c"; yield 1; yield = 2; ; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ReturnStmt) (LabeledStmt (ForStmt (ForInit) (ForUpdate) (Block (BreakStmt) (ContinueStmt)))) (ThrowStmt (Name)) (SynchronizedStmt (Parenthesized (This)) (Block)) (AssertStmt (Name)) (AssertStmt (Name) (Literal)) (YieldStmt (Literal)) (ExpressionStmt (Assignment (Name) (Literal))) (EmptyStmt))))))"#,
            ),
            (
                r#"class A { void f() { a = b += c -= d; x = y ? z : w ? v : u; a = b || c && d | e ^ f & g == h != i < j > k <= l >= m << n >> o >>> p + q - r * s / t % u; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Assignment (Name) (Assignment (Name) (Name))))) (ExpressionStmt (Assignment (Name) (Conditional (Name) (Name) (Conditional (Name) (Name) (Name))))) (ExpressionStmt (Assignment (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Name) (Binary (Binary (Name) (Name)) (Binary (Binary (Binary (Binary (Name) (Name)) (Name)) (Name)) (Binary (Binary (Binary (Name) (Name)) (Name)) (Binary (Binary (Name) (Name)) (Binary (Binary (Binary (Name) (Name)) (Name)) (Name))))))))))))))))))"#,
            ),
            (
                r#"class A { void f() { a = -b + +c - ++d * --e / !f % ~g; h++; i--; j = (int) k; l = (String) m; n = (List<String>) o; p = (A & B) q; r = (int) -s; t = (u) + v; w = (x); y = (z) -> 1; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Binary (Binary (Unary (Name)) (Unary (Name))) (Binary (Binary (Binary (Unary (Name)) (Unary (Name))) (Unary (Name))) (Unary (Name)))))) (ExpressionStmt (Postfix (Name))) (ExpressionStmt (Postfix (Name))) (ExpressionStmt (Assignment (Name) (Cast (PrimitiveType) (Name)))) (ExpressionStmt (Assignment (Name) (Cast (ClassType) (Name)))) (ExpressionStmt (Assignment (Name) (Cast (ClassType (TypeArguments (ClassType))) (Name)))) (ExpressionStmt (Assignment (Name) (Cast (ClassType) (ClassType) (Name)))) (ExpressionStmt (Assignment (Name) (Cast (PrimitiveType) (Unary (Name))))) (ExpressionStmt (Assignment (Name) (Binary (Parenthesized (Name)) (Name)))) (ExpressionStmt (Assignment (Name) (Parenthesized (Name)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters) (Literal)))))))))"#,
            ),
            (
                r#"class A { void f() { a = b instanceof C; d = e instanceof final F f; g = h instanceof I(var j, K k); l = m instanceof N<O> p && p.q(); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (InstanceOf (Name) (Modifiers) (ClassType)))) (ExpressionStmt (Assignment (Name) (InstanceOf (Name) (TypePattern (Modifiers) (ClassType))))) (ExpressionStmt (Assignment (Name) (InstanceOf (Name) (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (ClassType)) (TypePattern (Modifiers) (ClassType)))))) (ExpressionStmt (Assignment (Name) (Binary (InstanceOf (Name) (TypePattern (Modifiers) (ClassType (TypeArguments (ClassType))))) (MethodCall (Name) (Arguments))))))))))"#,
            ),
            (
                r#"class A { void f() { r = () -> {}; s = x -> x; t = (x, y) -> x + y; u = (int x, final String y) -> x; v = (var a, var b) -> a; w = _ -> 1; z = (String... args) -> 0; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters) (Block)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters) (Name)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters) (Binary (Name) (Name))))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (PrimitiveType)) (FormalParameter (Modifiers) (ClassType))) (Name)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType)) (FormalParameter (Modifiers) (ClassType))) (Name)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters) (Literal)))) (ExpressionStmt (Assignment (Name) (Lambda (LambdaParameters (FormalParameter (Modifiers) (ClassType))) (Literal)))))))))"#,
            ),
            (
                r#"class A { void f() { a = b.c.d; e = f.g(h, i); j = k[l][m]; n = this.o; p = super.q(); r = A.this.s; t = A.super.u(); v = w.<X>y(); z = new B<>() { }; c = d.new E(); f = int.class; g = String[].class; h = void.class; i = A.class; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (FieldAccess (FieldAccess (Name))))) (ExpressionStmt (Assignment (Name) (MethodCall (Name) (Arguments (Name) (Name))))) (ExpressionStmt (Assignment (Name) (ArrayAccess (ArrayAccess (Name) (Name)) (Name)))) (ExpressionStmt (Assignment (Name) (FieldAccess (This)))) (ExpressionStmt (Assignment (Name) (MethodCall (Super) (Arguments)))) (ExpressionStmt (Assignment (Name) (FieldAccess (This (Name))))) (ExpressionStmt (Assignment (Name) (MethodCall (Super (Name)) (Arguments)))) (ExpressionStmt (Assignment (Name) (MethodCall (Name) (TypeArguments (ClassType)) (Arguments)))) (ExpressionStmt (Assignment (Name) (NewClass (ClassType (TypeArguments)) (Arguments) (ClassBody)))) (ExpressionStmt (Assignment (Name) (NewClass (Name) (ClassType) (Arguments)))) (ExpressionStmt (Assignment (Name) (ClassLiteral (PrimitiveType)))) (ExpressionStmt (Assignment (Name) (ClassLiteral (ArrayType (ClassType) (Dimension))))) (ExpressionStmt (Assignment (Name) (ClassLiteral (VoidType)))) (ExpressionStmt (Assignment (Name) (ClassLiteral (ClassType)))))))))"#,
            ),
            (
                r#"class A { A() { this(1); } A(int x) { super(); } A(long y) { <T>this(); } void f() { g = List<String>::size; h = String[]::new; i = int[]::new; j = this::k; l = super::m; n = A::<T>o; p = @B C::new; q = r::s; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ConstructorDecl (Modifiers) (FormalParameters) (Block (ExpressionStmt (MethodCall (This) (Arguments (Literal)))))) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block (ExpressionStmt (MethodCall (Super) (Arguments))))) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block (ExpressionStmt (MethodCall (TypeArguments (ClassType)) (Arguments))))) (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (TypeArguments (ClassType)))))) (ExpressionStmt (Assignment (Name) (MethodReference (ArrayType (ClassType) (Dimension))))) (ExpressionStmt (Assignment (Name) (MethodReference (ArrayType (PrimitiveType) (Dimension))))) (ExpressionStmt (Assignment (Name) (MethodReference (This)))) (ExpressionStmt (Assignment (Name) (MethodReference (Super)))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType) (TypeArguments (ClassType))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType (Annotation (QualifiedName)))))) (ExpressionStmt (Assignment (Name) (MethodReference (ClassType)))))))))"#,
            ),
            (
                r#"class A { void f() { a = 1 + 2L + 3.0f + 'c' + "s" + """
    t
    """ + true + false + null; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Binary (Binary (Binary (Binary (Binary (Binary (Binary (Binary (Literal) (Literal)) (Literal)) (Literal)) (Literal)) (Literal)) (Literal)) (Literal)) (Literal)))))))))"#,
            ),
            (
                r#"int x = 1; void main() { }"#,
                r#"(CompilationUnit (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal))) (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block)))"#,
            ),
            (
                r#"class A { void f() { java.util.List<String> a; a.b.C c = null; A<B>.C d; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (ClassType))) (VariableDeclarator)) (LocalVariableDecl (Modifiers) (ClassType) (VariableDeclarator (Literal))) (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (ClassType))) (VariableDeclarator)))))))"#,
            ),
            (
                r#"class A { Map<String,List<String>> m; List<List<List<A>>> n; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (TypeArguments (ClassType) (ClassType (TypeArguments (ClassType))))) (VariableDeclarator)) (FieldDecl (Modifiers) (ClassType (TypeArguments (ClassType (TypeArguments (ClassType (TypeArguments (ClassType))))))) (VariableDeclarator)))))"#,
            ),
            (
                r#"class A { void f() { x = y >>= z >>>= w; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Assignment (Name) (Assignment (Name) (Name))))))))))"#,
            ),
            (
                r#"class A { void f(int... x) {} }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)))))"#,
            ),
            (
                r#"class A { void f() { if (x instanceof final A a) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (IfStmt (Parenthesized (InstanceOf (Name) (TypePattern (Modifiers) (ClassType)))) (Block)))))))"#,
            ),
            (
                r#"class A { void f() { record R() {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (RecordDecl (Modifiers) (RecordHeader) (ClassBody))))))))"#,
            ),
            (
                r#"package a; ; ; class A {}"#,
                r#"(CompilationUnit (PackageDecl (Modifiers) (QualifiedName)) (EmptyDecl) (EmptyDecl) (ClassDecl (Modifiers) (ClassBody)))"#,
            ),
            (
                r#"class A { void f() { new A().<T>g(); } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (MethodCall (NewClass (ClassType) (Arguments)) (TypeArguments (ClassType)) (Arguments))))))))"#,
            ),
            (
                r#"class A { void f() { int[] a = {}; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (ArrayType (PrimitiveType) (Dimension)) (VariableDeclarator (ArrayInitializer))))))))"#,
            ),
            (
                r#"class A { void f() { x = cond ? a -> 1 : b -> 2; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Conditional (Name) (Lambda (LambdaParameters) (Literal)) (Lambda (LambdaParameters) (Literal))))))))))"#,
            ),
            (
                r#"class A { void f() { x = (Runnable) () -> {}; y = (int) (a) + b; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Cast (ClassType) (Lambda (LambdaParameters) (Block))))) (ExpressionStmt (Assignment (Name) (Binary (Cast (PrimitiveType) (Parenthesized (Name))) (Name)))))))))"#,
            ),
            (
                r#"class A { void f() { a = b < c; d = e > f; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ExpressionStmt (Assignment (Name) (Binary (Name) (Name)))) (ExpressionStmt (Assignment (Name) (Binary (Name) (Name)))))))))"#,
            ),
            (
                r#"interface I { default int x = 1; }"#,
                r#"(CompilationUnit (InterfaceDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (PrimitiveType) (VariableDeclarator (Literal))))))"#,
            ),
            (
                r#"class A { Object f = new B<C>(); }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType) (VariableDeclarator (NewClass (ClassType (TypeArguments (ClassType))) (Arguments)))))))"#,
            ),
            (
                r#"class A { List<@B ? extends C> f; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers) (ClassType (TypeArguments (Wildcard (Annotation (QualifiedName)) (ClassType)))) (VariableDeclarator)))))"#,
            ),
            (
                r#"class A { @Ann(x = {@B, @C}) int f; }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (FieldDecl (Modifiers (Annotation (QualifiedName) (AnnotationArguments (ElementValuePair (ElementValueArray (Annotation (QualifiedName)) (Annotation (QualifiedName))))))) (PrimitiveType) (VariableDeclarator)))))"#,
            ),
            (
                r#"class A { void f() { for (Map.Entry<K, V> e : m.entrySet()) {} } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (ForEachStmt (LocalVariableDecl (Modifiers) (ClassType (TypeArguments (ClassType) (ClassType)))) (MethodCall (Name) (Arguments)) (Block)))))))"#,
            ),
            (
                r#"class A { void f() { int a = x.y[0].z; } }"#,
                r#"(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalVariableDecl (Modifiers) (PrimitiveType) (VariableDeclarator (FieldAccess (ArrayAccess (FieldAccess (Name)) (Literal))))))))))"#,
            ),
        ];
        for (source, expected) in cases {
            let tree = parse(source).map(|unit| Node::from(&unit));

            let shown = tree.map(|t| {
                let text: String = t
                    .tokens()
                    .iter()
                    .map(|token| &source[token.start..token.end])
                    .collect();
                (t.to_string(), text == source)
            });
            assert_eq!(shown, Ok((expected.to_owned(), true)), "{source}");
        }
    }

    #[test]
    fn when_analyze_pattern_with_each_case_label_then_returns_javac_s_decision() {
        let cases = [
            ("R(_ x) ->", Analyzed::Pattern),
            ("R(_) ->", Analyzed::Pattern),
            ("_ x ->", Analyzed::Pattern),
            ("_ + 1 ->", Analyzed::Expression),
            ("List<String> l ->", Analyzed::Pattern),
            ("Map<K, List<V>> m ->", Analyzed::Pattern),
            ("A<B<C<D>>> x ->", Analyzed::Pattern),
            ("Outer<T>.Inner i ->", Analyzed::Pattern),
            ("A<B> ->", Analyzed::Expression),
            ("x > 0 ->", Analyzed::Expression),
            ("Map<List<A>, B> m ->", Analyzed::Pattern),
            ("R(@A String s) ->", Analyzed::Pattern),
            ("String[] a ->", Analyzed::Pattern),
            ("String[][] a ->", Analyzed::Pattern),
            ("a[0] ->", Analyzed::Expression),
            ("g(() -> 1) ->", Analyzed::Expression),
            ("R() ->", Analyzed::Pattern),
            ("R(int x) when x > 0 ->", Analyzed::Pattern),
            ("f(x -> 1) ->", Analyzed::Expression),
            ("final x ->", Analyzed::Expression),
            ("R(final Q(int y)) ->", Analyzed::Pattern),
            ("R(static int x) ->", Analyzed::Expression),
            ("A ->", Analyzed::Expression),
        ];

        for (label, expected) in cases {
            let (scanned, _) = Scanned::new(label).expect("the label lexes");
            let parser = Parser::from(&scanned);
            let decision = analyze(&parser, 0, 0, 0, Analyzed::Expression);

            assert_eq!(decision, expected, "{label}");
        }
    }

    #[test]
    fn when_parse_with_a_var_declaration_javac_restricts_then_returns_javac_s_error() {
        let array = "'var' is not allowed as an element type of an array";
        let compound = "'var' is not allowed in a compound declaration";
        let cases = [
            (
                "class A { void f() { var @A [] x = null, y = null; } }",
                compound,
            ),
            (
                "class A { void f() { var[] x @A [] = null, y = null; } }",
                compound,
            ),
            ("class A { void f() { var x = 1, y = 2; } }", compound),
            ("class A { void f() { var[] x = null; } }", array),
            ("class A { void f() { var[] x[] = null; } }", array),
            ("class A { void f() { var x[] @A [] = null; } }", array),
            (
                "class A { void f() { var @A [] x[] @B [] = null; } }",
                array,
            ),
            ("class A { void f() { for (var x[] @A [] : y) {} } }", array),
            (
                "class A { void f() { try (var[] x[] @A [] = a) {} } }",
                array,
            ),
        ];
        for (source, message) in cases {
            let error = parse(source)
                .map(|_| ())
                .map_err(|e| pipeline::Rejection::from(e).message);

            assert_eq!(error, Err(message.to_owned()), "{source}");
        }
    }

    #[test]
    fn when_weave_with_each_piece_then_returns_the_node_with_its_trivia_before_each_token() {
        let source = " a /* c */ b";
        let (scanned, _) = Scanned::new(source).expect("the source lexes");
        let tokens = scanned.tokens.clone();
        let tree = Tree {
            kind: NodeKind::PackageDecl,
            children: vec![
                Piece::Token(scanned.lexemes[0]),
                Piece::Tree(Tree {
                    kind: NodeKind::QualifiedName,
                    children: vec![Piece::Token(scanned.lexemes[1])],
                }),
            ],
        };
        let mut parser = Parser::from(&scanned);
        parser.raw = 1;

        let woven = Element::Node(parser.weave(tree));

        assert_eq!(
            (woven, parser.raw),
            (
                Element::Node(Node {
                    kind: NodeKind::PackageDecl,
                    children: vec![
                        Element::Token(tokens[1]),
                        Element::Node(Node {
                            kind: NodeKind::QualifiedName,
                            children: vec![
                                Element::Token(tokens[2]),
                                Element::Token(tokens[3]),
                                Element::Token(tokens[4]),
                                Element::Token(tokens[5])
                            ],
                        }),
                    ],
                }),
                6,
            )
        );
    }

    #[test]
    fn when_tokens_with_nested_type_arguments_then_returns_each_closing_greater_than_alone() {
        let seeds = std::iter::successors(Some(0x9e37_79b9_7f4a_7c15u64), |s| {
            Some(
                s.wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407),
            )
        });
        let shapes: [&[&str]; 9] = [
            &["T", "f", ";"],
            &[
                "T", "f", ";", "int", "g", "=", "a", ">>", "b", ">>>", "c", ";",
            ],
            &["Object", "o", "=", "(", "T", ")", "y", ";"],
            &["Object", "m", "=", "T", "::", "new", ";"],
            &[
                "T", "f", ";", "{", "a", ">>=", "1", ";", "a", ">>>=", "2", ";", "}",
            ],
            &[
                "{", "a", ".", "@", "B", "(", "c", "=", "(", "T", ")", "d", ")", "C", ".", "e",
                "(", ")", ";", "}",
            ],
            &[
                "Object", "v", "=", "this", ".", "<", "T", ">", "m", "(", ")", ";",
            ],
            &["void", "m", "(", "T", "...", "x", ")", "{", "}"],
            &[
                "<", "U", "extends", "T", ">", "void", "m", "(", ")", "{", "}",
            ],
        ];
        for seed in seeds.take(256) {
            let depth = (seed % 4) as usize + 1;
            let ty = std::iter::repeat_n(["List", "<"], depth)
                .flatten()
                .chain(["X"])
                .chain(std::iter::repeat_n(">", depth));
            let shape = shapes[(seed >> 8) as usize % shapes.len()];
            let expected: Vec<&str> = ["class", "A", "{"]
                .into_iter()
                .chain(shape.iter().flat_map(|&text| match text {
                    "T" => ty.clone().collect::<Vec<_>>(),
                    _ => vec![text],
                }))
                .chain(["}"])
                .collect();
            let source = expected
                .iter()
                .enumerate()
                .fold(String::new(), |text, (at, &token)| {
                    let glued = at > 0 && token == ">" && expected[at - 1] == ">";
                    let separator = match (glued, seed >> (16 + at % 40) & 1) {
                        (true, 1) => "",
                        (_, 1) => " ",
                        _ => " /* c */ ",
                    };
                    text + separator + token
                });
            let unit = parse(&source).expect("the source parses");

            let tokens = unit.tokens();

            let texts: Vec<&str> = tokens
                .iter()
                .filter(|token| matches!(token.kind.class(), TokenClass::Significant))
                .map(|token| &source[token.start..token.end])
                .collect();
            assert_eq!(texts, expected, "{source}");
        }
    }

    #[test]
    fn when_from_unit_with_split_closings_then_returns_each_greater_than_in_its_type_arguments() {
        let cases = [
            "class A { List<List<X>> f; }",
            "class A { List<List<List<X>>> f; }",
            "class A { Object o = (List<List<X>>) y; }",
            "class A { List<List<X> /* c */ > f; }",
        ];
        for source in cases {
            let unit = parse(source).expect("the source parses");
            let expected: Vec<(usize, usize)> = source
                .match_indices('>')
                .map(|(at, _)| (at, at + 1))
                .rev()
                .collect();

            let node = Node::from(&unit);

            let mut pending = vec![&node];
            let mut closes = Vec::new();
            while let Some(visited) = pending.pop() {
                if visited.kind == NodeKind::TypeArguments {
                    closes.extend(visited.children.iter().rev().find_map(|child| match child {
                        Element::Token(token) => Some((token.start, token.end)),
                        Element::Node(_) => None,
                    }));
                }
                pending.extend(
                    visited
                        .children
                        .iter()
                        .rev()
                        .filter_map(|child| match child {
                            Element::Node(inner) => Some(inner),
                            Element::Token(_) => None,
                        }),
                );
            }
            assert_eq!(closes, expected, "{source}");
        }
    }

    #[test]
    fn when_parse_with_invalid_input_then_returns_an_error_at_its_offset() {
        let cases = [
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-this-after-newline/input.java"
                ),
                31,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-this-after-newline/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-annotated-index/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-select-annotated-index/input.java"
                ),
                36,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-annotated-method-reference/input.java"
                ),
                34,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-after-call/input.java"),
                35,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-after-class-literal/input.java"
                ),
                41,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-after-this/input.java"),
                36,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-before-select/input.java"),
                35,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-index-lambda-after-comment/input.java"
                ),
                81,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-index-lambda-after-newline/input.java"
                ),
                81,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-select-index-lambda-after-newline/input.java"
                ),
                83,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-call/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-call-after-newline/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-class-literal/input.java"
                ),
                49,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-class-literal-after-newline/input.java"
                ),
                54,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-method-reference/input.java"
                ),
                41,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-method-reference-after-newline/input.java"
                ),
                46,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-name/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-name-after-newline/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-select/input.java"
                ),
                40,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-select-after-newline/input.java"
                ),
                45,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-annotated-record-pattern-after-newline/input.java"
                ),
                60,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-argument-dimension-record-pattern-after-newline/input.java"
                ),
                60,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-array-select/input.java"
                ),
                50,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-qualified-generic-array-select/input.java"
                ),
                52,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-member-record-pattern/input.java"
                ),
                50,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-dimension-record-pattern/input.java"
                ),
                46,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-array-select-malformed-dimension/input.java"
                ),
                56,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotated-index-unclosed/input.java"),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-unclosed-after-newline/input.java"
                ),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-unclosed-after-newline/input.java"
                ),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-array-class-literal/input.java"
                ),
                39,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-array-class-literal-after-newline/input.java"
                ),
                63,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-generic-method-reference-after-newline/input.java"
                ),
                49,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-after-newline/input.java"
                ),
                46,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-index-lambda-after-newline/input.java"
                ),
                78,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-index-lambda-after-comment/input.java"
                ),
                78,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-var-type/input.java"),
                39,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-record-type/input.java"),
                39,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-yield-type/input.java"),
                39,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-var-bound/input.java"),
                43,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-parenthesized-index-lambda/input.java"
                ),
                80,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-parenthesized-names-plus/input.java"),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-names-statement/input.java"
                ),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-qualified-names-plus/input.java"
                ),
                28,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-legacy-array-after-newline/input.java"
                ),
                47,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-legacy-array-after-comment/input.java"
                ),
                79,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-constant-guard-at-end-of-file/input.java"
                ),
                67,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-constant-guard-at-end-of-file-after-newline/input.java"
                ),
                67,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-broken-lambda/input.java"),
                31,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-case-constant-guard/input.java"),
                67,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-primitive-parameter-without-name-after-comment/input.java"
                ),
                65,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-primitive-parameter-without-name-after-newline/input.java"
                ),
                39,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-varargs-after-name/input.java"
                ),
                47,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-void-parameter/input.java"
                ),
                48,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-final-parameter-without-name-after-comment/input.java"
                ),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-final-parameter-without-name-after-newline/input.java"
                ),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-generic-parameter-without-name-after-comment/input.java"
                ),
                66,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-generic-parameter-without-name-after-newline/input.java"
                ),
                40,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-annotation-before-name-after-comment/input.java"
                ),
                72,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-annotation-before-name-after-newline/input.java"
                ),
                40,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-after-comment/input.java"
                ),
                62,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-after-newline/input.java"
                ),
                36,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-before-primitive-after-comment/input.java"
                ),
                23,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-generic-parameter-without-name-after-comment/input.java"
                ),
                24,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-generic-parameter-without-name-after-newline/input.java"
                ),
                24,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-parameter-without-name-after-comment/input.java"
                ),
                24,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-parameter-without-name-after-newline/input.java"
                ),
                24,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-parameter-without-name-after-comment/input.java"
                ),
                28,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-parameter-without-name-after-newline/input.java"
                ),
                28,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-lambda-void-parameter/input.java"),
                45,
            ),
            (
                r#"class A { void g() { b = a instanceof final void.<T>x; } }"#,
                44,
            ),
            (
                r#"class A { void g() { b = a instanceof final B.<T>x; } }"#,
                46,
            ),
            (
                r#"class A { void g() { b = a instanceof final B[].x; } }"#,
                44,
            ),
            (
                r#"class A { void g() { b = a instanceof final B @A [ b; } }"#,
                50,
            ),
            (r#"class A { void g() { b = a instanceof final B<; } }"#, 46),
            (
                r#"class A { void g() { b = a instanceof final B[ b; } }"#,
                46,
            ),
            (r#"class A { void g() { b = a instanceof final B.; } }"#, 46),
            (r#"class A { void g() { x = new <@A a .B>C[1]; } }"#, 35),
            (r#"class A { void g() { x = new <a. @X B>C[1]; } }"#, 33),
            (r#"class A { void g() { x = new <B @X []>C[1]; } }"#, 32),
            (r#"class A { void g() { x = new <@A B <C>>D[1]; } }"#, 35),
            (r#"class A { void g() { x = new <int @X []>C[1]; } }"#, 37),
            (r#"class A { void g() { x = new A<>.(); } }"#, 32),
            (r#"class A { void g() { x = new <a .B>C[1]; } }"#, 32),
            (r#"class A { void g() { x = new A[1][] @B; } }"#, 36),
            (r#"class A { void g() { x = new int[] @A(1 2) {}; } }"#, 39),
            (r#"class A { Object f = new int[1] {}"#, 32),
            (r#"class A { Object f = new A<>[1]"#, 26),
            (r#"class A { Object f = new <T>A[1]"#, 26),
            (r#"class A { Object f = new int[] @A"#, 31),
            (r#"class A { void g() { x = new A[1] @B; } }"#, 38),
            (r#"class A { void g() { x = a.new B[1]; } }"#, 32),
            (r#"class A { void g() { x = a.new int[1]; } }"#, 30),
            (r#"class A { void g() { x = f().new B[] {}; } }"#, 34),
            (r#"class A { void g() { int[] y = {1 2}; } }"#, 33),
            (r#"class A { void g() { x = new <T>A[1]; } }"#, 30),
            (r#"class A { void g() { x = new A<>[1]; } }"#, 30),
            (r#"class A { void g() { x = new A<>.B(); } }"#, 32),
            (r#"class A { void g() { x = new A[][1]; } }"#, 33),
            (r#"class A { void g() { x = a.new B<?>(); } }"#, 33),
            (r#"class A { void g() { x = new A[1][][2]; } }"#, 36),
            (r#"class A { void g() { x = a.new B.C(); } }"#, 32),
            (r#"class A { Object f = new <? extends T>A(); }"#, 26),
            (r#"class A { void g() { x = new int[]; } }"#, 34),
            (r#"class A { void g() { x = new int[1] {}; } }"#, 36),
            (r#"class A { void g() { x = new int[] @A {}; } }"#, 35),
            (r#"class A { void g() { x = new int[] {,1}; } }"#, 37),
            (r#"class A { void g() { x = new A.(); } }"#, 31),
            (r#"class A { void g() { x = new A; } }"#, 30),
            (r#"class A { void g() { x = new int; } }"#, 32),
            (r#"class A { void g() { x = new int @A; } }"#, 35),
            ("class A { A() { <? extends T>this(); } }", 17),
            ("class A { <T> A() { <T> this\n .x(); } }", 30),
            ("class A { <T> A() { <T> super // c\n\n .x(); } }", 37),
            (r#"class A { void f() { x = f().<T>g ; } }"#, 34),
            (r#"class A { void f() { x = f().super ; } }"#, 35),
            (r#"class A { void f() { x = A.super.<T>f ; } }"#, 38),
            (r#"class A { void f() { x = super.<T>f ; } }"#, 36),
            (r#"class A { void f() { x = a.<T>super .g(); } }"#, 36),
            (r#"class A { void f() { a.<? extends T>f(); } }"#, 24),
            (r#"class A { Object f = A::<? extends T>f; }"#, 25),
            (r#"class A { void f() { x = f().super; } }"#, 34),
            (r#"class A { void f() { x = A.super; } }"#, 32),
            (r#"class A { void f() { x = a.this(); } }"#, 31),
            (r#"class A { void f() { x = f().this; } }"#, 29),
            (r#"class A { void f() { x = f().class; } }"#, 29),
            (
                r#"class A { void f() { var @A [] x = null, y = null; } }"#,
                21,
            ),
            (r#"class A { void f() { var @A [] x[] = null; } }"#, 21),
            (r#"class A { void f() { var x[] @A [] = null; } }"#, 21),
            (
                r#"class A { void f() { var[] x @A [] = null, y = null; } }"#,
                21,
            ),
            (r#"class A { void f() { var[] x[] = null; } }"#, 21),
            (r#"class A { void f() { for (var x[] @A [] : y) {} } }"#, 26),
            (
                r#"class A { void f() { for (var[] x[] @A [] : y) {} } }"#,
                26,
            ),
            (r#"class A { void f() { try (var x[] @A [] = a) {} } }"#, 26),
            (
                r#"class A { void f() { try (var[] x[] @A [] = a) {} } }"#,
                26,
            ),
            (
                r#"class A { void f() { var @A [] x[] @B [] = null; } }"#,
                21,
            ),
            (r#"class A { Object f = -@A x; }"#, 22),
            (r#"class A { Object f = -@A(; }"#, 25),
            (r#"class A { void f() { List<A>= b; } }"#, 25),
            (r#"class A { void f() { bar; } }"#, 21),
            (r#"class A { void f() { int; } }"#, 21),
            (r#"class A { void f() { x -> 1; } }"#, 21),
            (
                r#"class A { void f() { switch (x) { case A a when a.b() -> 1; } } }"#,
                57,
            ),
            (r#"class A { void f() { for (i; ; j) {} } }"#, 26),
            (r#"class A { void f() { for (;; j) {} } }"#, 29),
            (r#"class A { void f() { (a); } }"#, 21),
            (r#"class A { void f() { -a; } }"#, 21),
            (r#"class A { /* open"#, 10),
            (r#"class A { void g() { <T>f(); } }"#, 24),
            (
                r#"class A {}
import a.B;"#,
                11,
            ),
            (r#"class A {"#, 9),
            (r#"class A { void f() {"#, 20),
            (r#"enum E { A"#, 10),
            (r#"class A { int x = 1 }"#, 19),
            (r#"module m { bad x; }"#, 11),
            (r#"module m { provides A B; }"#, 22),
            (r#"class A { void f() { case 1: } }"#, 21),
            (r#"class A { void f() { else {} } }"#, 21),
            (r#"class A { void f() { x = ; } }"#, 25),
            (r#"class A { void f() { switch (x) { case 1 x(); } } }"#, 40),
            (r#"class A { void f() { switch (x) { foo; } } }"#, 34),
            (r#"class A { void f() { switch (x) { case 1: f(); "#, 46),
            (r#"class 1 {}"#, 5),
            ("class A {\n  int /* c\n  */ ;\n}", 15),
            ("class A { void f() { a.<T\n>>b(); } }", 27),
            (
                "class A {\n  boolean f() {\n    return o instanceof R(int\n    );\n  }\n}",
                55,
            ),
            (
                "class A {\n  boolean f() {\n    return o instanceof R(S(int\n    ));\n  }\n}",
                57,
            ),
            (
                "class A {\n  boolean f() {\n    return o instanceof R(int a, int // c\n    );\n  }\n}",
                62,
            ),
            ("enum E {\n  A\n  1\n}", 12),
            ("class A { void f() { try {} catch (E\n) {} } }", 36),
            ("enum E { @X\n1 }", 11),
            ("enum E {\n1 }", 9),
            ("class A { void f() { a.\n; } }", 23),
            ("import\n;", 6),
            ("class A { void\n() {} }", 14),
            ("package\n;", 7),
            ("class A { void f(int\n) {} }", 20),
            ("record R(int\n) {}", 12),
            ("class A { void f() { g(a::\n); } }", 26),
            ("class\n{}", 5),
            ("class A<\n> {}", 8),
            (r#"@ int x;"#, 1),
            (r#"class A<T> { List<T x; }"#, 20),
            (r#"class A { int x = <T>; }"#, 21),
            (r#"class A { void f() { a = new int[1][ ; } }"#, 37),
            (r#"import a.;"#, 9),
            (r#"package a._;"#, 10),
            (r#"import static a._;"#, 16),
            (r#"import static a._.b;"#, 16),
            (r#"import a._.*;"#, 9),
            (r#"import _;"#, 7),
            (r#"class A { @_ int x; }"#, 11),
            (r#"class A { @a._.b int x; }"#, 13),
            (r#"class A { @a._(1) int x; }"#, 13),
            (r#"class A { void f() { @a._ int x; } }"#, 24),
            (r#"class A { void f(@a._ int x) {} }"#, 20),
            (r#"@a._ class A {}"#, 3),
            (r#"class A { void f() { g(1, ; } }"#, 26),
            (r#"class A { sealed x; non-sealed y; }"#, 10),
            (r#"class A { int x; non-sealed y; }"#, 20),
            (r#"class A { var x; }"#, 10),
            (r#"class A { var[] x; }"#, 13),
            (r#"class A { yield m() {} }"#, 10),
            (r#"class A { void f(permits[] x) {} }"#, 24),
            (r#"record R(var x) {}"#, 9),
            (r#"enum E { A,, B }"#, 11),
            (r#"enum E { A; B; }"#, 12),
            (r#"enum E { A; _(1); }"#, 12),
            (r#"enum E { A; B, C; }"#, 12),
            (r#"enum E { , x }"#, 10),
            (r#"enum E { <T> void f() {} }"#, 9),
            (r#"enum E { A, @X <T> B }"#, 15),
            (r#"enum E { 1 }"#, 9),
            (r#"enum E { record R() {} }"#, 9),
            (r#"class A { void f() { x = a.<T>new B(); } }"#, 30),
            (r#"class A { void f() { x = a.<T>class; } }"#, 30),
            (r#"class A { void f() { x = f().<T>new B(); } }"#, 32),
            (r#"class A { void f() { x = a.<T>super.g(); } }"#, 35),
            (r#"class A { void f() { x = f().<T>super.g(); } }"#, 37),
            (r#"class A { void f() { x = a.<T>b.c; } }"#, 32),
            (r#"class A { void f() { x = a.<T>b; } }"#, 31),
            (r#"class A { void f() { x = a.<T>b[0]; } }"#, 34),
            (r#"class A { void f() { x = f().<T>b; } }"#, 33),
            (r#"class A { void f() { x = f().<T>b.c; } }"#, 33),
            (r#"class A { void f() { g((A this) -> 1); } }"#, 25),
            (r#"class A { void f() { g((a.this, b) -> 1); } }"#, 30),
            (r#"class A { a.this x; }"#, 12),
            (r#"class A { void f() { x = a.<T>this; } }"#, 30),
            (r#"class A { void f() { x = a.b.<T>this; } }"#, 32),
            (r#"class A { void f() { x = a.<T>b.<T>this; } }"#, 35),
            (r#"class A { void f() { x = f().<T>this; } }"#, 32),
            (r#"class A { void f() { x = a[0].<T>this; } }"#, 33),
            (r#"class A { void f() { a.@B c.<T>this; } }"#, 31),
            (r#"class A { void f() { x = this.<T>this; } }"#, 33),
            (r#"package a.this;"#, 10),
            (r#"import a.this;"#, 9),
            (r#"class A { void f() { a.@B this x; } }"#, 26),
            (r#"class A { void f() { g((final A this) -> 1); } }"#, 32),
            (r#"class A { void f() { g(a::this); } }"#, 26),
            (r#"class A { void f() throws this {} }"#, 26),
            (r#"class A extends enum {}"#, 16),
            (r#"class A implements assert {}"#, 19),
            (r#"class A { void f() throws enum {} }"#, 26),
            (r#"class A { a.enum x; }"#, 12),
            (r#"class A { void f(a.enum x) {} }"#, 19),
            (r#"class A { void f() { try {} catch (a.enum e) {} } }"#, 37),
            (r#"class A { void f() { x = new enum(); } }"#, 29),
            (r#"class A { void f() { x = new a.assert(); } }"#, 31),
            (r#"class A { void f() { x = (a.assert) b; } }"#, 28),
            (r#"class A { a<enum> x; }"#, 12),
            (r#"class A { a<b.enum> x; }"#, 14),
            (r#"class A { a<? extends enum> x; }"#, 22),
            (r#"class A { void f() { x = a instanceof enum; } }"#, 38),
            (
                r#"class A { void f() { x = a instanceof interface; } }"#,
                38,
            ),
            (
                r#"class A { void f() { x = a instanceof final enum; } }"#,
                44,
            ),
            (
                r#"class A { void f() { x = a instanceof final String; } }"#,
                44,
            ),
            (
                r#"class A { void f() { x = a instanceof public enum; } }"#,
                45,
            ),
            (
                r#"class A { void f() { x = a instanceof static interface; } }"#,
                45,
            ),
            (
                r#"class A { void f() { x = a instanceof default interface; } }"#,
                46,
            ),
            (
                r#"class A { void f() { x = a instanceof final @A String; } }"#,
                47,
            ),
            (r#"class A { void f() { x = assert; } }"#, 25),
            (r#"class A { void f() { x = enum; } }"#, 25),
            (r#"class A { void f() { f(assert); } }"#, 23),
            (r#"class A { void f() { x = 1 + enum; } }"#, 29),
            (r#"class A { void f() { x = -assert; } }"#, 26),
            (r#"class A { void f() { x = (a) assert; } }"#, 29),
            (r#"class A { void f() { x = assert -> 1; } }"#, 25),
            (r#"class A { void f() { f(a,); } }"#, 25),
            (r#"class A { void f() { new A(a,); } }"#, 29),
            (r#"class A { void f() { this.f(a,); } }"#, 30),
            (r#"class A { void f() { x = (f(a,)) - 1; } }"#, 30),
            (
                r#"class A { void f(Object o) { switch (o) { case default -> {} } } }"#,
                47,
            ),
            (
                r#"class A { void f(Object o) { switch (o) { case 1, default -> {} } } }"#,
                50,
            ),
            (
                r#"class A { void f(Object o) { switch (o) { case default: break; } } }"#,
                47,
            ),
            (
                r#"class A { void f(Object o) { switch (o) { case default native String s -> {} } } }"#,
                47,
            ),
            (r#"package a; x = 1;"#, 11),
            (r#"int x; import a.B;"#, 7),
            (r#"void f() {} import a.B;"#, 12),
            (r#"package a; class B {} }"#, 22),
            (r#"package a; int x;"#, 0),
            (r#"@A package a; int x;"#, 3),
            (r#"package a; class B {} int x;"#, 0),
            (r#"package a; int x; void f( {}"#, 26),
            (r#"package a; void f() {}"#, 0),
            (r#"package a; <T> void f() {}"#, 0),
            (r#"class A {} if (true) {}"#, 11),
            (r#"class A {} while (x) {}"#, 11),
            (r#"@A return 1;"#, 3),
            (r#"class A {} if (x {}"#, 16),
            (r#"void f() [] {}"#, 8),
            (r#"class A { void f() [] {} }"#, 18),
            (r#"class A { A() [] {} }"#, 13),
            (r#"interface I { void f() []; }"#, 22),
            (r#"class A { void f() { try {} catch (sealed e) {} } }"#, 35),
            (r#"class A { void f() { try {} catch (var e) {} } }"#, 35),
            (
                r#"class A { void f() { try {} catch (sealed[] e) {} } }"#,
                41,
            ),
            (
                r#"class A { void f() { try {} catch (A | sealed e) {} } }"#,
                39,
            ),
            (
                r#"class A { void f() { try {} catch (sealed | A e) {} } }"#,
                35,
            ),
            (
                r#"class A { void f() { try {} catch (final permits e) {} } }"#,
                41,
            ),
            (
                r#"class A { void f() { if (o instanceof sealed s) {} } }"#,
                38,
            ),
            (r#"class A { void f() { if (o instanceof var s) {} } }"#, 38),
            (
                r#"class A { void f() { if (o instanceof sealed[] s) {} } }"#,
                44,
            ),
            (
                r#"class A { void f() { if (o instanceof final yield s) {} } }"#,
                44,
            ),
            (
                r#"class A { void f() { if (o instanceof R(sealed s)) {} } }"#,
                40,
            ),
            (
                r#"class A { void f() { switch (o) { case sealed s -> {} default -> {} } } }"#,
                39,
            ),
            (
                r#"class A { void f() { if (o instanceof sealed) {} } }"#,
                38,
            ),
            (r#"class A { void f() { final yield x; } }"#, 27),
            (r#"class A { void f() { final permits x; } }"#, 27),
            (r#"class A { void f() { permits x; } }"#, 21),
            (r#"class A { void f() { record[] x; } }"#, 21),
            (r#"class A { void f() { final record[] x; } }"#, 33),
            (r#"class A { void f() { yield[] x; } }"#, 21),
            (r#"class A { void f() { x = int @A [].class; } }"#, 40),
            (r#"class A { void f() { x = a.b @A [].class; } }"#, 40),
            (r#"class A { void f() { x = a @A [] @B [].class; } }"#, 44),
            (r#"class A { void f() { static int x; } }"#, 21),
            (r#"class A { void f() { public int x; } }"#, 21),
            (r#"class A { void f() { native int x; } }"#, 21),
            (r#"class A { void f() { int _; } }"#, 26),
            (r#"class A { void f() { a<b> _; } }"#, 27),
            (r#"class A { void f() { if (x) int _; } }"#, 33),
            (r#"class A { void f() { int _ = 1, _; } }"#, 33),
            (r#"class A { void f() { for (int _; ;) {} } }"#, 31),
            (r#"class A { void f() { int _[]; } }"#, 25),
            (r#"class A { void f() { if (x) class B {} } }"#, 28),
            (r#"class A { void f() { while (x) interface B {} } }"#, 31),
            (r#"class A { void f() { if (x) abstract class B {} } }"#, 37),
            (r#"class A { void f() { x: record B() {} } }"#, 24),
            (
                r#"class A { void f() { switch (x) { case 1 -> class B {} } } }"#,
                44,
            ),
            (r#"class A { void f() { if (x) sealed class B {} } }"#, 28),
            (r#"class A { void f() { if (x) enum B {} } }"#, 28),
            (r#"class A { void f() { if (x) @A class B {} } }"#, 31),
            (
                r#"class A { void f() { if (x) class B { int y = ; } } }"#,
                46,
            ),
            (r#"class A { void f() { try (f()) {} } }"#, 27),
            (r#"class A { void f() { try (a.b()) {} } }"#, 29),
            (r#"class A { void f() { try (a[0]) {} } }"#, 27),
            (r#"class A { void f() { try (x = y) {} } }"#, 28),
            (r#"class A { void f() { try (a ? b : c) {} } }"#, 28),
            (r#"class A { void f() { try (a++) {} } }"#, 27),
            (r#"class A { void f() { try ((a)) {} } }"#, 26),
            (r#"class A { void f() { try (new A()) {} } }"#, 26),
            (r#"class A { void f() { try (a + b) {} } }"#, 28),
            (r#"class A { void f() { try ("s") {} } }"#, 26),
            (r#"class A { void f() { try (x -> y) {} } }"#, 26),
            (r#"class A { void f() { try (-a) {} } }"#, 26),
            (r#"class A { void f() { try ((A) a) {} } }"#, 26),
            (r#"class A { void f() { try (a instanceof B) {} } }"#, 28),
            (r#"class A { void f() { try (a += 1) {} } }"#, 28),
            (r#"class A { void f() { try (a<b>[].class) {} } }"#, 30),
            (r#"class A { void f() { try (a[] + 1) {} } }"#, 27),
            (r#"class A { void f() { try (a[]::f) {} } }"#, 26),
            (r#"class A { void f() { try (a<b>[]::new) {} } }"#, 26),
            (r#"class A { void f() { try (int[] = x) {} } }"#, 29),
            (r#"class A { void f() { try (a::f) {} } }"#, 26),
            (r#"class A { void f() { try (f(x)) {} } }"#, 27),
            (r#"class A { void f() { var x, y = null; } }"#, 21),
            (r#"class A { void f() { var x = null, y; } }"#, 21),
            (
                r#"class A { void f() { for (var x = 1, y = 2;;) {} } }"#,
                26,
            ),
            (r#"class A { void f() { try (var x[] = null) {} } }"#, 26),
            (r#"class A { void f() { var x[] = null; } }"#, 21),
            (r#"class A { void f() { var x[], y = null; } }"#, 21),
            (r#"class A { void f() { for (var x[] : xs) {} } }"#, 26),
            (r#"class A { void f() { var x[] = ); } }"#, 31),
            (r#"class A { record x; }"#, 18),
            (r#"class A { record x = null; }"#, 18),
            (r#"class A { static record x {} }"#, 25),
            (r#"class A { void f() { default: ; } }"#, 21),
            ("class A {\n  void f() throws @B\n  {}\n}", 30),
            ("module m {\n  foo\n}", 13),
            ("module m {\n  1\n}", 10),
            ("class A { void f() { a = new\n; } }", 28),
            ("class A { void f() { try (final R\n) {} } }", 33),
            ("class A { void f() throws\nint {} }", 25),
            ("class A { void f() { a = new <T>\nint[1]; } }", 32),
            ("class A { void f() { final R\n; } }", 28),
            ("class A { void f() { @B R\n; } }", 25),
            ("class A { void f() { static R\n; } }", 21),
            ("class A { void f() { try (static R\n) {} } }", 26),
            ("class A { void f() { abstract\n; } }", 30),
            ("class A { void f() { abstract final R\n; } }", 36),
            ("class A { void f() { final @\n1 x; } }", 28),
            ("class A { void f() { abstract @\n1 class B {} } }", 31),
            ("class A { void f() { a.b<? super _> x; } }", 33),
            ("class A { void f() { a < 1; } }", 25),
            ("class A { void f() { a<b>::_; } }", 22),
            ("class A { void f() { a<b>.c::_; } }", 25),
            ("class A { void f() { a.@B b<? extends _> x; } }", 38),
            ("class A { void f() { for (a<b>::_;;) {} } }", 27),
            ("class A { void f() { x: a<b>::_; } }", 25),
            ("class A { void f() { if (x) a<b>::_; } }", 29),
            (
                "class A { void f() { switch (x) { case 1 -> a<b>::_; } } }",
                45,
            ),
            ("class A { void f() { for (;; a<b>::_) {} } }", 35),
            ("class A { void f() { a<b>[]::_; } }", 29),
            ("class A { public static public void f() {} }", 24),
            ("sealed sealed class B {}", 7),
            ("class A { void f() { a<? b> x; } }", 23),
            ("class A { void f() { try (a\n<b>) {} } }", 28),
            ("class A { void f() { try (a<b>.c()) {} } }", 32),
            ("class A { void f() { try (a<b>.c<d>) {} } }", 32),
            ("class A { void f() { try (a[]) {} } }", 27),
            ("class A { void f() { try (int[]; b) {} } }", 29),
            ("class A { void f() { try (a.b[]) {} } }", 29),
            ("class A { void f() { try (a<b>[] @A []) {} } }", 30),
            ("class A { void f() { a<b> @A @B [0]; } }", 33),
            ("class A { void f() { try (a @A []) {} } }", 28),
            ("class A { void f() { try (a.b @A []) {} } }", 30),
            ("class A { void f() { try (a<b> @A []) {} } }", 31),
            ("class A { void f() { try (int @A []) {} } }", 33),
            ("class A { void f() { try (a<b>[] = x) {} } }", 30),
            ("class A { void f() { a<b> @A []; } }", 26),
            ("class A { void f() { a.b<c> @A []; } }", 28),
            ("class A { void f() { a<b>[].class; } }", 25),
            ("class A { void f() { a<b>[][0]; } }", 28),
            ("class A { void f() { a<b> @A x; } }", 26),
            ("class A { void f() { final a<b> @A x; } }", 32),
            ("class A { a @A x; }", 12),
            ("class A { void f(final int @A @B x) {} }", 27),
            ("record R(a @A x) {}", 11),
            ("class A { void f() { int @A x; } }", 25),
            ("class A { void f() { a.b @A x; } }", 25),
            ("class A { void f() { var[] @A [] x = null; } }", 21),
            ("class A { void f() { x = void; } }", 25),
            ("class A { void f() { x = void.x; } }", 30),
            ("class A { void f() { r = B<void>::m; } }", 27),
            ("class A { void f() { r = B<C<void>>::m; } }", 29),
            ("class A { void f() { x = B<void>.class; } }", 27),
            ("class A { void f() { r = B<void>[]::new; } }", 27),
            ("class A { void f() { r = B<A, void>::m; } }", 28),
            ("class A { void f() { r = B<? extends C<void>>::m; } }", 27),
            ("class A { void f() { x = B<A>.class; } }", 30),
            ("class A { void f() { x = B<A>[].class; } }", 31),
            ("class A { void f() { x = B<A>.C; } }", 31),
            ("class A { void f() { x = B<A>.this; } }", 30),
            ("class A { void f() { x = @A void; } }", 28),
            ("class A { void f() { r = B<C>.@A D::m; } }", 30),
            ("class A { void f() { r = B<C>.enum::m; } }", 30),
            ("class A { void f() { x = a < b > [0]; } }", 34),
            ("class A { void f() { x = a < (b; } }", 31),
            ("class A { void f() { x = a.@A B<void>::m; } }", 27),
            ("class A { void f() { x = a.@A B<C>::m; } }", 27),
            ("class A { void f() { x = a.@A B::m; } }", 27),
            ("class A { void f() { x = a.b.@A C<D>::m; } }", 29),
            ("class A { void f() { a.@A B.c = a.@A B.d; } }", 34),
            ("class A { void f() { a.@A B; } }", 23),
            ("class A { void f() { this.@A B.c(); } }", 26),
            ("class A { void f() { r = B<C>[] @A [0]::m; } }", 36),
            ("class A { void f() { r = B<@A void>::m; } }", 30),
            ("class A { a @1 x; }", 13),
            ("class A { a @interface B {} }", 13),
            ("sealed class A permits int {}", 22),
            ("sealed class A permits @A B {}", 22),
            ("sealed class A permits B, int {}", 25),
            ("sealed class A permits B<C> {}", 24),
            ("sealed interface I permits void {}", 26),
            ("class A { void f() { r = (int a b) -> {}; } }", 31),
            ("class A { void f() { r = (int x @A) -> {}; } }", 32),
            ("class A { void f() { r = (int a, int b c) -> {}; } }", 38),
            ("class A { void f() { r = (final int) -> {}; } }", 35),
            ("class A { void f() { r = (int assert) -> {}; } }", 30),
            ("class A { void f() { r = (int enum) -> {}; } }", 30),
            ("class A { void f() { r = (var a, int b) -> {}; } }", 25),
            ("class A { void f() { r = (int a, var b) -> {}; } }", 25),
            ("class A { void f() { r = (var a, b) -> {}; } }", 25),
            ("class A { void f() { r = (a, var b) -> {}; } }", 25),
            ("class A { void f() { r = (a, int b) -> {}; } }", 25),
            ("class A { void f() { r = (a.b) -> {}; } }", 26),
            ("class A { void f() { r = (a b, c) -> {}; } }", 25),
            ("class A { void f() { r = (List<A> a, b) -> {}; } }", 25),
            ("class A { void f() { r = (var[] a, int b) -> {}; } }", 32),
            ("class A { void f() { r = (var a, var[] b) -> {}; } }", 39),
            (
                "class A { void f() { r = (int a, var b, var[] c) -> {}; } }",
                25,
            ),
            ("class A { void f() { r = (var a, record b) -> {}; } }", 33),
            ("class A { void f() { r = (var a, var) -> {}; } }", 25),
            ("class Ma { <T> @Q Ma() {} }", 15),
            ("class Ma { <T> @Q @R(1) Ma() {} }", 15),
            ("record Ma() { <T> @Q Ma {} }", 18),
            ("class A { void f(int... a, int b) {} }", 24),
            ("class A { void f(int... a, int b c) {} }", 24),
            ("class A { void f(int a, int... b, int... c) {} }", 31),
            ("class A { A(int... a, int b) {} }", 19),
            ("record R(int... a, int b) {}", 16),
            ("class A { void f() { r = (int... a, int b) -> {}; } }", 33),
            (
                "class A { void f() { r = (var a, var @A [] b) -> {}; } }",
                25,
            ),
            ("class A { void f() { r = (yield a) -> {}; } }", 26),
            ("class A { void f() { r = (final var[] a) -> {}; } }", 38),
            ("class A { void f() { r = (a, 1) -> {}; } }", 28),
            ("class A { void f() { r = (a.) -> {}; } }", 28),
            ("class A { void f() { r = (a, b -> {}; } }", 30),
            ("class A { void f() { r = (int a,) -> {}; } }", 32),
            ("class A { void f(int @A [] @1 x) {} }", 28),
            ("class A { void f(a @A [] @B x) {} }", 25),
            ("class A { void f() { x = @A a @B y; } }", 30),
            ("class A { void f() { a<b> @interface B {} } }", 27),
            ("class A { void f() { final a @A ... x; } }", 29),
            ("class A { a @A ... x; }", 12),
            ("class A { List<a @A ...> x; }", 17),
            ("class A { void f() { for (@A int @B @C x : y) {} } }", 33),
            ("class A { void f() { try (final a @A x = null) {} } }", 34),
            (
                "class A { void f() { try (a<b>[] @A @B x = null) {} } }",
                33,
            ),
            ("class A { void f() { a<b>.super.f(); } }", 26),
            ("class A { void f() { a<b>.@A 1; } }", 28),
            ("class A { void f() { for (a<b>[0];;) {} } }", 31),
            ("class A { void f() { a < b > c > d; } }", 30),
            (
                "class A { void f() { switch (o) { case static static String s -> {} default -> {} } } }",
                46,
            ),
            (
                "class A { void f() { try (sealed final B b = null) {} } }",
                32,
            ),
            ("class A { non-/* c */sealed class B {} }", 13),
            ("class A { void f() { non - sealed class B {} } }", 25),
            ("class A { void f() { non-/* c */sealed class B {} } }", 24),
            (
                "class A { void f() { switch (o) { case final final String s -> {} default -> {} } } }",
                45,
            ),
            (
                "class A { void f() { for (sealed final int x = 0;;) {} } }",
                26,
            ),
            ("non-sealed sealed sealed class B {}", 18),
            ("class A { void f() { final @X final int x; } }", 30),
            ("class A { void f() { sealed final class B {} } }", 21),
            ("class A { void f() { non-sealed class B {} } }", 21),
            ("class A { void f() { non-sealed @interface B {} } }", 21),
            ("class A { void f() { x = a @A; } }", 27),
            ("class A { void f() { try (sealed x = null) {} } }", 26),
            ("class A { void f() { for (sealed x = 1;;) {} } }", 26),
            ("class A { void f() { if (true) sealed x; } }", 31),
            ("<T> int x;", 0),
            ("void x;", 0),
            ("class A { void f() throws\nB, _ {} }", 29),
            ("class A { void f() { final\n; } }", 27),
            ("class A extends _ {}", 16),
            ("class A { void f() throws a._ {} }", 28),
            ("class A { void f() { b = (_) a; } }", 26),
            ("class A { void f() { _ x = null; } }", 21),
            (
                "class A { void f(Object o) { switch (o) { case static String s -> {} } } }",
                54,
            ),
            (
                "class A { void f(Object o) { switch (o) { case final R(int x) -> {} } } }",
                47,
            ),
            ("class A { void f() { x = (List<?\n_>) y; } }", 33),
            ("class A ) {}", 7),
            (
                "class A { void f(Object o) { switch (o) { case R(int\n) when x -> {} } } }",
                52,
            ),
            (
                "class A { void f(Object o) { switch (o) { case final String\n-> {} } } }",
                59,
            ),
            ("class A { void f() { x = String[].length; } }", 34),
            ("class A { void f() { int.length; } }", 25),
            ("class A { void f() { for (int.length; ;) {} } }", 30),
            ("class A { void f() { for (int @A x; ;) {} } }", 30),
            ("class A { void f() { int[]::new; } }", 21),
            ("class A { void f() { x = int.length; } }", 29),
            ("class A { void f() { f(int); } }", 26),
            ("class A { void f() { for (int; ;) {} } }", 26),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-after-newline/input.java"
                ),
                40,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-after-comment/input.java"
                ),
                72,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-member-type-after-newline/input.java"
                ),
                40,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-member-type-after-comment/input.java"
                ),
                72,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-primitive-array-type-after-newline/input.java"
                ),
                39,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-primitive-array-type-after-comment/input.java"
                ),
                71,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-type-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-type-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-reference-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-reference-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-binary-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-binary-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-access-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-access-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-conditional-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-conditional-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-instanceof-after-newline/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-instanceof-after-comment/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-binary-after-newline/input.java"
                ),
                42,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-binary-after-comment/input.java"
                ),
                74,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-binary-after-newline/input.java"
                ),
                46,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-binary-after-comment/input.java"
                ),
                78,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-after-newline/input.java"
                ),
                42,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-after-comment/input.java"
                ),
                74,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-init-type-before-colon/input.java"),
                32,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-type-before-colon-after-newline/input.java"
                ),
                32,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-init-name-before-colon/input.java"),
                32,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-select-before-colon/input.java"
                ),
                32,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-before-colon/input.java"
                ),
                32,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-primitive-type/input.java"),
                32,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-type-after-newline/input.java"
                ),
                41,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-annotated-head/input.java"),
                34,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-annotated-head-after-newline/input.java"
                ),
                43,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-annotated-head-after-comment/input.java"
                ),
                75,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-try-without-catch/input.java"),
                27,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-try-without-catch-after-newline/input.java"
                ),
                27,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-finally-without-try/input.java"),
                27,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-catch-without-try/input.java"),
                27,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-orphaned-default/input.java"),
                27,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-break-underscore-label/input.java"),
                33,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-break-underscore-label-after-newline/input.java"
                ),
                41,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-continue-enum-label/input.java"),
                36,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-continue-enum-label-after-newline/input.java"
                ),
                44,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-else-before-brace/input.java"),
                44,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-before-brace/input.java"),
                38,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-catch-static-parameter/input.java"),
                54,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-static-parameter-after-newline/input.java"
                ),
                62,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-return-instanceof-final-after-newline/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-return-instanceof-final-after-comment/input.java"
                ),
                64,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-yield-parenthesized-pair/input.java"),
                78,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-yield-without-value/input.java"),
                83,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-if/input.java"),
                61,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-rule-if-after-newline/input.java"
                ),
                71,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-label/input.java"),
                61,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-empty/input.java"),
                61,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-return/input.java"),
                61,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-yield/input.java"),
                61,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-unqualified-yield-call/input.java"),
                31,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-statement-after-newline/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-statement-after-comment/input.java"
                ),
                101,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-expression-after-newline/input.java"
                ),
                78,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-expression-after-comment/input.java"
                ),
                110,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-case-record-pattern-after-comment/input.java"
                ),
                59,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-case-record-pattern-after-newline/input.java"
                ),
                59,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-label-after-comment/input.java"
                ),
                101,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-label-after-newline/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-native-pattern-after-comment/input.java"
                ),
                101,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-native-pattern-after-newline/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-type-argument/input.java"
                ),
                69,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-without-name-after-comment/input.java"
                ),
                99,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-without-name-after-newline/input.java"
                ),
                77,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-colon-after-comment/input.java"
                ),
                57,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-colon-after-newline/input.java"
                ),
                57,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-primitive-without-name-after-comment/input.java"
                ),
                70,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-primitive-without-name-after-newline/input.java"
                ),
                70,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-type-without-name-after-comment/input.java"
                ),
                71,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-type-without-name-after-newline/input.java"
                ),
                71,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-binding-after-comment/input.java"
                ),
                99,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-binding-after-newline/input.java"
                ),
                77,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-after-comment/input.java"
                ),
                99,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-after-newline/input.java"
                ),
                77,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-guard-after-comment/input.java"
                ),
                66,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-guard-after-newline/input.java"
                ),
                66,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-after-comment/input.java"
                ),
                97,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-after-newline/input.java"
                ),
                75,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-pattern-after-comment/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-pattern-after-newline/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-primitive-after-comment/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-primitive-after-newline/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-second-label-after-comment/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-second-label-after-newline/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-unnamed-after-comment/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-unnamed-after-newline/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-colon-after-comment/input.java"
                ),
                97,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-colon-after-newline/input.java"
                ),
                75,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-guard-after-comment/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-guard-after-newline/input.java"
                ),
                64,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-second-primitive-without-name-after-comment/input.java"
                ),
                71,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-second-primitive-without-name-after-newline/input.java"
                ),
                71,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-nested-record-annotated-type-after-comment/input.java"
                ),
                111,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-nested-record-annotated-type-after-newline/input.java"
                ),
                79,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-nested-record-pattern-after-comment/input.java"
                ),
                61,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-nested-record-pattern-after-newline/input.java"
                ),
                61,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-record-pattern-after-comment/input.java"
                ),
                59,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-record-pattern-after-newline/input.java"
                ),
                59,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-record-pattern-after-comment/input.java"
                ),
                44,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-record-pattern-after-newline/input.java"
                ),
                44,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-void-record-pattern-after-comment/input.java"
                ),
                44,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-void-record-pattern-after-newline/input.java"
                ),
                44,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-record-pattern-after-comment/input.java"
                ),
                44,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-record-pattern-after-newline/input.java"
                ),
                44,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-sealed-pattern-after-comment/input.java"
                ),
                84,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-sealed-pattern-after-newline/input.java"
                ),
                52,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-static-pattern-after-comment/input.java"
                ),
                91,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-static-pattern-after-newline/input.java"
                ),
                59,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-public-case-label-pattern-after-comment/input.java"
                ),
                108,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-public-case-label-pattern-after-newline/input.java"
                ),
                76,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-label-pattern-after-comment/input.java"
                ),
                108,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-label-pattern-after-newline/input.java"
                ),
                76,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-nested-pattern-after-comment/input.java"
                ),
                61,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-nested-pattern-after-newline/input.java"
                ),
                61,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-interface-modifier/input.java"
                ),
                41,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-annotation-interface-modifier/input.java"
                ),
                47,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon/input.java"
                ),
                9,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon-after-newline/input.java"
                ),
                9,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon-after-comment/input.java"
                ),
                44,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-module-without-name/input.java"),
                6,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-without-name-after-newline/input.java"
                ),
                6,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-without-name-after-comment/input.java"
                ),
                6,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-module/input.java"),
                7,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-module-after-newline/input.java"),
                7,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-module-after-comment/input.java"),
                42,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotated-public-package/input.java"),
                10,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package-after-newline/input.java"
                ),
                10,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package-after-comment/input.java"
                ),
                45,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-open-class/input.java"),
                5,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-module-after-class/input.java"),
                11,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-semicolon-before-import/input.java"),
                0,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-semicolon-before-module/input.java"),
                0,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-package/input.java"),
                7,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-type-argument-annotated-creator/input.java"
                ),
                37,
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-type-argument-annotated-creator-then-argument/input.java"
                ),
                42,
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-varargs-receiver-parameter/input.java"),
                29,
            ),
        ];
        for (source, offset) in cases {
            let error = parse(source).map_err(|e| pipeline::Rejection::from(e).position);

            assert_eq!(
                error.map(|_| ()),
                Err(pipeline::Position::Offset(offset)),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_top_level_declaration_javac_rejects_then_returns_javac_s_error() {
        let cases = [
            ("import a;\nclass A {}\n", 8, "'.' expected"),
            (
                "import module a.*;\nclass A {}\n",
                16,
                "<identifier> expected",
            ),
            ("module m {}\nclass A {}\n", 11, "<end of input> expected"),
            (
                "module m { requires transitive transitive a; }\n",
                31,
                "repeated modifier",
            ),
            (
                "module m { requires static static a; }\n",
                27,
                "repeated modifier",
            ),
            ("module m { provides a b; }\n", 22, "'with' expected"),
            (
                "module m { x; }\n",
                11,
                "module directive keyword or '}' expected",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_input_ending_inside_braces_then_returns_javac_s_premature_end() {
        let cases = [
            ("class A {", 9),
            ("class A { void f() {", 20),
            ("enum E { A; int x;", 18),
            ("class A { void f() { switch (x) { case 1:", 41),
            ("class A { void f() { switch (x) { case 1 -> {}", 46),
        ];
        for (source, offset) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: "reached end of file while parsing".to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_ignorable_characters_in_a_keyword_then_returns_javac_s_error() {
        let premature_end = "reached end of file while parsing";
        let no_declaration =
            "class, interface, annotation type, enum, record, method or field expected";
        let cases = [
            ("@B @interface\u{1a}", 14, premature_end),
            ("@B @interface\u{ad}", 15, premature_end),
            ("class A { } class\u{1a}", 18, premature_end),
            ("class A { } @B @interface\u{1a}", 26, premature_end),
            ("class A { } @B i\u{1a}", 15, premature_end),
            ("int\u{1a}", 0, no_declaration),
            ("class A { } true\u{1a}", 12, no_declaration),
            (
                "class A { int _\u{ad}; }",
                14,
                "underscore not allowed here",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_word_javac_knows_by_its_name_spelled_otherwise_then_returns_its_error() {
        let cases = [
            ("class va\u{ad}r { }", 6, "'var' not allowed here (...)"),
            ("class v\\u0061r { }", 6, "'var' not allowed here (...)"),
            ("class var\u{1a}", 6, "reached end of file while parsing"),
            (
                "interface yi\u{ad}eld { }",
                10,
                "'yield' not allowed here (...)",
            ),
            (
                "enum rec\u{ad}ord { }",
                5,
                "'record' not allowed here (...)",
            ),
            (
                "record seal\u{ad}ed(int x) { }",
                7,
                "'sealed' not allowed here (...)",
            ),
            (
                "class A<per\u{ad}mits> { }",
                8,
                "'permits' not allowed here (...)",
            ),
            ("class A { rec\u{ad}ord x; }", 20, "'(' expected"),
            ("class A { r\\u0065cord x; }", 23, "'(' expected"),
            (
                "class A { va\u{ad}r x = 1; }",
                10,
                "'var' is not allowed here",
            ),
            (
                "class A { yie\u{ad}ld x = 1; }",
                10,
                "'yield' is not allowed here",
            ),
            (
                "class A { per\u{ad}mits x = 1; }",
                10,
                "'permits' is not allowed here",
            ),
            (
                "class A { seal\u{ad}ed x = 1; }",
                10,
                "'sealed' is not allowed here",
            ),
            (
                "class A { void f(va\u{ad}r a) { } }",
                17,
                "'var' is not allowed here",
            ),
            (
                "class A { void f() { va\u{ad}r[] x = 1; } }",
                21,
                "'var' is not allowed as an element type of an array",
            ),
            (
                "class A { void f() { va\u{ad}r x = 1, y = 2; } }",
                21,
                "'var' is not allowed in a compound declaration",
            ),
            (
                "class A { void f() { rec\u{ad}ord x; } }",
                31,
                "'(' expected",
            ),
            (
                "class A { void f() { yie\u{ad}ld(); } }",
                21,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                "class A { void f() { x = yie\u{ad}ld(1) + 2; } }",
                25,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                "class A { void f() { x = @X yie\u{ad}ld(1); } }",
                28,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                "class A { void f() { x = o instanceof va\u{ad}r y; } }",
                38,
                "'var' is not allowed here",
            ),
            (
                "class A { Object o = (va\u{ad}r x, int y) -> 1; }",
                21,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "class A per\u{ad}mits B { }",
                8,
                "invalid permits clause (...)",
            ),
            (
                "class A { void f() { seal\u{ad}ed class R { } } }",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { non\u{ad}-seal\u{ad}ed class R { } } }",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f(Object o) { switch (o) { case 1 wh\u{ad}en b -> { } } } }",
                49,
                "guards are only allowed for case with a pattern",
            ),
            (
                "class A { void f(Object o) { switch (o) { case R(int\n ) when\u{1a} ",
                52,
                "<identifier> expected",
            ),
            ("module\u{1a} a {", 11, "reached end of file while parsing"),
            (
                "module a { exports\u{1a}",
                19,
                "reached end of file while parsing",
            ),
            (
                "module a { requires trans\u{ad}itive trans\u{ad}itive b; }",
                33,
                "repeated modifier",
            ),
            ("op\u{ad}en class a { }", 7, "expected 'module'"),
            (
                "enum E { rec\u{ad}ord R() { } }",
                9,
                "enum constant expected here",
            ),
            (
                "class A\u{ad} { <T> @X A(int x) { } }",
                16,
                "illegal start of type",
            ),
            (
                "class A { <T> @X A\u{ad}(int x) { } }",
                14,
                "illegal start of type",
            ),
            (
                "record \\u0052(int x) { <T> @X R { } }",
                27,
                "illegal start of type",
            ),
            (
                "record R\u{ad}(int x) { \\u0052 throws E { } }",
                27,
                "invalid compact constructor in record R (...)",
            ),
            (
                "record R(int x) { R\u{ad} throws E { } }",
                22,
                "invalid compact constructor in record R (...)",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_word_javac_knows_by_its_name_spelled_otherwise_then_returns_its_tree() {
        let cases = [
            (
                "seal\u{ad}ed class A permits B { }",
                "(CompilationUnit (ClassDecl (Modifiers) (PermitsClause (ClassType)) (ClassBody)))",
            ),
            (
                "sealed class A per\u{ad}mits B { }",
                "(CompilationUnit (ClassDecl (Modifiers) (PermitsClause (ClassType)) (ClassBody)))",
            ),
            (
                "non\u{ad}-sealed class A { }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody)))",
            ),
            (
                "non-seal\u{ad}ed class A { }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody)))",
            ),
            (
                "class A { non\\u002dsealed class B { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "rec\u{ad}ord R() { }",
                "(CompilationUnit (RecordDecl (Modifiers) (RecordHeader) (ClassBody)))",
            ),
            (
                "class A { r\\u0065cord R() { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (RecordDecl (Modifiers) (RecordHeader) (ClassBody)))))",
            ),
            (
                "class A { void f() { record\u{1a} R() { } } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters) (Block (LocalClassDecl (RecordDecl (Modifiers) (RecordHeader) (ClassBody))))))))",
            ),
            (
                "class A { int f() { return switch (1) { default -> { y\\u0069eld 1; } }; } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (PrimitiveType) (FormalParameters) (Block (ReturnStmt (SwitchExpr (Literal) (SwitchBlock (SwitchRule (SwitchLabel) (Block (YieldStmt (Literal))))))))))))",
            ),
            (
                "class A { void f(Object o) { switch (o) { case B b wh\u{ad}en c -> { } } } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (TypePattern (Modifiers) (ClassType)) (Guard (Name))) (Block)))))))))",
            ),
            (
                "class A { void f(Object o) { switch (o) { case R(int x) wh\u{ad}en c -> { } } } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (MethodDecl (Modifiers) (VoidType) (FormalParameters (FormalParameter (Modifiers) (ClassType))) (Block (SwitchStmt (Parenthesized (Name)) (SwitchBlock (SwitchRule (SwitchLabel (RecordPattern (Modifiers) (ClassType) (TypePattern (Modifiers) (PrimitiveType))) (Guard (Name))) (Block)))))))))",
            ),
            (
                "mod\u{ad}ule a { }",
                "(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName)))",
            ),
            (
                "op\u{ad}en mod\\u0075le a { }",
                "(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName)))",
            ),
            (
                "module a { req\u{ad}uires trans\u{ad}itive b; exp\u{ad}orts b t\u{ad}o c; op\u{ad}ens d; us\u{ad}es e; prov\u{ad}ides f wi\u{ad}th g; }",
                "(CompilationUnit (ModuleDecl (Modifiers) (QualifiedName) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName) (QualifiedName)) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName)) (ModuleDirective (QualifiedName) (QualifiedName))))",
            ),
            ("import mod\u{ad}ule a.b;", "(CompilationUnit (ImportDecl))"),
            (
                "enum E { B; E\u{ad}(int x) { } }",
                "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)))))",
            ),
            (
                "enum E\u{1a} { B; E(int x) { } }",
                "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)))))",
            ),
            (
                "enum E { B; \\u0045(int x) { } }",
                "(CompilationUnit (EnumDecl (Modifiers) (EnumBody (EnumConstant (Modifiers)) (ConstructorDecl (Modifiers) (FormalParameters (FormalParameter (Modifiers) (PrimitiveType))) (Block)))))",
            ),
        ];
        for (source, expected) in cases {
            let tree = parse(source).map(|unit| Node::from(&unit).to_string());

            assert_eq!(tree.as_deref(), Ok(expected), "{source:?}");
        }
    }

    #[test]
    fn when_parse_with_another_word_where_javac_knows_one_by_its_name_then_returns_its_error() {
        let cases = [
            ("class A foo B { }", 7, "'{' expected"),
            (
                "class A { void f() { abstract foo R() { } } }",
                30,
                DECLARATION_EXPECTED,
            ),
            ("sealed class A foo B { }", 14, "'{' expected"),
            ("class A fo\u{ad}o B { }", 7, "'{' expected"),
            ("sealed foo A() { }", 0, DECLARATION_EXPECTED),
            ("class A { } public foo bar", 19, DECLARATION_EXPECTED),
            (
                "class A { void f() { switch (o) { case f(a) foo -> { } } } }",
                43,
                ": or -> expected",
            ),
            (
                "class A { void f() { switch (o) { case R(a) foo b -> { } } } }",
                42,
                "<identifier> expected",
            ),
            (
                "class A { void f() { switch (o) { case f(a) when -> { } } } }",
                42,
                "<identifier> expected",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_the_end_character_then_returns_javac_s_error_at_it_or_behind_the_last_token()
    {
        let ended = "reached end of file while parsing";
        let cases = [
            ("class A { int x = \u{1a}; }", 18, ended),
            ("class A { int x = \u{1a}", 18, ended),
            ("class A { void f(\u{1a}) { } }", 17, ended),
            ("@A(b = \u{1a}) class B { }", 7, ended),
            (
                "class A { Object o = @A b.class \u{1a}; }",
                32,
                "no annotations are allowed in the type of a class literal",
            ),
            (
                "class A { void f(A ... this \u{1a}) { } }",
                28,
                "varargs notation not allowed on receiver parameter",
            ),
            (
                "module m { provides a.B \u{1a} with c.D; }",
                24,
                "'with' expected",
            ),
            ("class A { \u{1a} }", 9, ended),
            ("class A { int x = 1 \u{1a}", 19, ended),
            ("class A { int x = \\u001a; }", 18, ended),
            ("class A { int x = \\uuu001A y", 18, ended),
            ("class A { int x = \\u0020\\u001a y", 24, ended),
            ("class A { int x = \\u0009\u{1a}", 24, ended),
            ("class A { int x = \u{1a}\u{1a} \u{1a}\n\u{1a}", 18, ended),
            ("class A { int x = \u{1a}\nb;\n\n}\n", 18, ended),
            ("class A { int x = \u{1a} \\u12", 18, ended),
            ("class A { int x = \u{1a} \\u001a \\u12", 18, ended),
            ("class A { int x = \u{1a} /* \" #", 18, ended),
            ("class A { int x =\n\n  \u{1a}\n;", 21, ended),
            ("class A { int x =\r\n\u{1a};", 19, ended),
            ("class A { int x = /* c */\u{1a}; }", 25, ended),
            ("class A { int x = /* c */ \u{1a}; }", 26, ended),
            (
                "class A { int x = /* \u{1a} */ // \u{1a}\n \u{1a};",
                32,
                ended,
            ),
            ("class A { int x = /* \u{1a} */ ", 26, ended),
            ("class A { String s = \"\u{1a}\" + \u{1a};", 27, ended),
            ("class A { int x = \n ", 20, ended),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_syntax_error_in_front_of_a_bad_token_javac_had_not_read_then_returns_the_syntax_error()
     {
        let cases = [
            (
                "class A { int 1; int x = 1_; }",
                13,
                "<identifier> expected",
            ),
            (
                "class A { int 1; int x = \"a; }",
                13,
                "<identifier> expected",
            ),
            ("class A { int 1; # }", 13, "<identifier> expected"),
            ("class A { int 1 # }", 13, "<identifier> expected"),
            ("class A { int 1; /* open", 13, "<identifier> expected"),
            ("class A { int 1;\\u12 }", 13, "<identifier> expected"),
            ("class A { a b c; char d = ''; }", 13, "';' expected"),
            (
                "class A { int x = 1 + ; # }",
                22,
                "illegal start of expression",
            ),
            (
                "class A { void f() { a + b; int x = #; } }",
                23,
                "not a statement",
            ),
            (
                "class A { void f() { g(a b, #); } }",
                24,
                "')' or ',' expected",
            ),
            (
                "class A { Object x = (A<B, C>) ) d; int y = #; }",
                31,
                "illegal start of expression",
            ),
            (
                "class A { void f(Object o) { switch (o) { case A(B b, , C c) -> 1; default -> #; } } }",
                54,
                "illegal start of type",
            ),
            (
                "class A { void f() { if (x instanceof A(B b, , C c) && #) { } } }",
                45,
                "illegal start of type",
            ),
            (
                "class A { void f() { a < b , > :: c; x = #; } }",
                29,
                "illegal start of type",
            ),
            (
                "class A { void f() { yield (a b); x = #; } }",
                32,
                "-> expected",
            ),
            (
                "class A { void f() { x = enum; y = #; } }",
                25,
                ENUM_KEYWORD,
            ),
            ("class A { record 1 # }", 10, "'record' is not allowed here"),
            ("enum E { A, B c # }", 13, "',', '}', or ';' expected"),
            (
                "class A { void f() { var x = 1, y = 2; } int z = #; }",
                21,
                "'var' is not allowed in a compound declaration",
            ),
            ("class A { sealed 1 # }", 10, "'sealed' is not allowed here"),
            ("class A { non 1 # }", 13, "<identifier> expected"),
            ("class A { default : # }", 18, "illegal start of type"),
            (
                "class A { default -> 1; int x = #; }",
                18,
                "illegal start of type",
            ),
            ("class A { non - sealed # }", 13, "<identifier> expected"),
            ("class A { non-sealed 1 # }", 13, "<identifier> expected"),
            ("class A { default @B { } } #", 21, "illegal start of type"),
            (
                "class A { default final { } } #",
                24,
                "illegal start of type",
            ),
            ("class A { default 1 } #", 18, "illegal start of type"),
            ("class A { static 1 # }", 17, "illegal start of type"),
            ("class A { @B 1 # }", 13, "illegal start of type"),
            ("class A { B { # }", 11, "<identifier> expected"),
            ("enum E ; # }", 6, "'{' expected"),
            ("enum E <> { } #", 7, "enums cannot be generic"),
            ("enum E <T> { } #", 8, "enums cannot be generic"),
            ("class A { non-x 1 # }", 13, "<identifier> expected"),
            (
                "@A(x = (int a, b) -> 1) void f() { } class A { } #",
                7,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "<T> @A(x = (int a, b) -> 1) void f() { } class A { } #",
                11,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "class A { Object x = (int a, b) -> 1; int y = #; }",
                21,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "int [ ( ; class A { } #",
                0,
                "class, interface, annotation type, enum, record, method or field expected",
            ),
            (
                "x 1 class A { } #",
                0,
                "class, interface, annotation type, enum, record, method or field expected",
            ),
            (
                "class A { void f() { break a; . # } }",
                30,
                "illegal start of expression",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_repeated_word_of_requires_and_a_bad_token_then_returns_what_javac_meets_first()
     {
        let cases = [
            (
                "module m { requires static static #",
                27,
                "repeated modifier",
            ),
            (
                "module m { requires static static static #",
                27,
                "repeated modifier",
            ),
            (
                "module m { requires transitive transitive #",
                42,
                "illegal character: '#'",
            ),
            (
                "module m { requires transitive static static a; #",
                38,
                "repeated modifier",
            ),
            ("module m { requires static static", 27, "repeated modifier"),
            (
                "module m { requires static static a; }",
                27,
                "repeated modifier",
            ),
            ("module m { requires static #", 27, "illegal character: '#'"),
            (
                "module m { requires transitive static static #",
                38,
                "repeated modifier",
            ),
            (
                "module m { requires static transitive static #",
                38,
                "repeated modifier",
            ),
            (
                "module m { requires transitive static transitive #",
                49,
                "illegal character: '#'",
            ),
            (
                "module m { requires transitive transitive transitive #",
                31,
                "repeated modifier",
            ),
            (
                "module m { requires transitive transitive static #",
                31,
                "repeated modifier",
            ),
            (
                "module m { requires transitive transitive ;#",
                43,
                "illegal character: '#'",
            ),
            (
                "module m { requires static /* c */ static /* d */ #",
                35,
                "repeated modifier",
            ),
            (
                "module m { requires static static \"",
                27,
                "repeated modifier",
            ),
            (
                "module m { requires a; requires static static #",
                39,
                "repeated modifier",
            ),
            (
                "@A open module m { requires static static #",
                35,
                "repeated modifier",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_bad_token_javac_reads_before_its_parser_reports_then_returns_the_bad_token()
     {
        let cases = [
            ("class A { int x = 1_ }", 19, "illegal underscore"),
            ("class A { int x\\u12 }", 19, "illegal unicode escape"),
            (
                "class A { void f() { a + b # } }",
                27,
                "illegal character: '#'",
            ),
            ("a # b; class A { }", 2, "illegal character: '#'"),
            (
                "class A { Object x = (A<B, , C> #) d; }",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { void f(Object o) { switch (o) { case A(B b, , C c, #) -> 1; } } }",
                61,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { a < b , # > :: c; } }",
                29,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = enum # } }",
                30,
                "illegal character: '#'",
            ),
            ("class A { record # }", 17, "illegal character: '#'"),
            (
                "class A { void f() { yield (a b #",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { Object x = (@B(c 1 2 #) D) e; }",
                31,
                "illegal character: '#'",
            ),
            ("class A { } #", 12, "illegal character: '#'"),
            ("enum E < #", 9, "illegal character: '#'"),
            ("enum E <T #", 10, "illegal character: '#'"),
            ("class A { } x #", 14, "illegal character: '#'"),
            (
                "class A { void f() { switch (x) { x #",
                36,
                "illegal character: '#'",
            ),
            ("class A { List<? x #", 19, "illegal character: '#'"),
            ("class var #", 10, "illegal character: '#'"),
            (
                "class A { void f() { x = _ # } }",
                27,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = assert # } }",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = y # } }",
                27,
                "illegal character: '#'",
            ),
            ("class A { non # }", 14, "illegal character: '#'"),
            ("class A { non - # }", 16, "illegal character: '#'"),
            ("class A { sealed # }", 17, "illegal character: '#'"),
            ("class A { @ # }", 12, "illegal character: '#'"),
            ("class A { default # }", 18, "illegal character: '#'"),
            ("class A { default { } } #", 24, "illegal character: '#'"),
            (
                "class A { static default { } } #",
                31,
                "illegal character: '#'",
            ),
            ("class A { static record # }", 24, "illegal character: '#'"),
            ("class A { B # }", 12, "illegal character: '#'"),
            (
                "class A { void f() { record # } }",
                28,
                "illegal character: '#'",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static #",
                54,
                "illegal character: '#'",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_error_javac_reports_before_it_peeks_at_a_bad_token_then_returns_the_error()
     {
        let cases = [
            (
                "class A { void f() { abstract record 1 #",
                30,
                DECLARATION_EXPECTED,
            ),
            ("class A { Object v = (A<B> c ) 1; }", 26, "')' expected"),
            ("class A { Object v = (a < b, c); }", 27, "')' expected"),
            (
                "class A { Object v = (A<B> ; #",
                27,
                "illegal start of expression",
            ),
            (
                "class A { Object v = (A & B c # }",
                23,
                "',', ')', or '[' expected",
            ),
            ("class A { Object v = (A 1 # }", 23, "')' expected"),
            ("class A { Object v = (A<B 1 # }", 25, "')' expected"),
            ("class A { Object v = (A<B> c 1 # }", 28, "')' expected"),
            ("class A { Object v = (A , ( #", 23, "')' expected"),
            ("class A { Object v = (A , ) #", 23, "')' expected"),
            (
                "class A { Object v = (A [ . #",
                26,
                "illegal start of expression",
            ),
            (
                "class A { Object v = (> #",
                22,
                "illegal start of expression",
            ),
            (
                "class A { Object v = (A<B> _ 1 #",
                27,
                "underscore not allowed here",
            ),
            ("class A { Object v = (A<B> assert 1 #", 27, ASSERT_KEYWORD),
            ("class A { Object v = (A<B> enum 1 #", 27, ENUM_KEYWORD),
            ("class A { Object v = (A assert #", 24, ASSERT_KEYWORD),
            ("class A { Object v = (A enum #", 24, ENUM_KEYWORD),
            ("class A { Object v = (@B ) #", 25, "illegal start of type"),
            (
                "class A { void f(Object o) { switch (o) { case R(static #",
                49,
                "illegal start of expression",
            ),
            (
                "class A { void f(Object o) { switch (o) { case R(static /*",
                49,
                "illegal start of expression",
            ),
            (
                "class A { void f(Object o) { switch (o) { case ( ) #",
                47,
                "illegal start of type",
            ),
            (
                "class A { void f(Object o) { switch (o) { case > #",
                47,
                "illegal start of expression",
            ),
            (
                "class A { void f(Object o) { switch (o) { case A [ . #",
                51,
                "illegal start of expression",
            ),
            (
                "class A { void f(Object o) { switch (o) { case R ( ( ) 1 #",
                51,
                "illegal start of type",
            ),
            ("class A { } 1 #", 12, DECLARATION_EXPECTED),
            ("class A { } void 1 #", 12, DECLARATION_EXPECTED),
            ("class A { } A<B> 1 #", 12, DECLARATION_EXPECTED),
            ("@A 1 #", 3, DECLARATION_EXPECTED),
            ("<T> 1 #", 0, DECLARATION_EXPECTED),
            ("int[] . 1 #", 0, DECLARATION_EXPECTED),
            ("<T> < 1 #", 0, DECLARATION_EXPECTED),
            ("A[] < 1 #", 0, DECLARATION_EXPECTED),
            ("a :: #", 0, DECLARATION_EXPECTED),
            ("int < #", 0, DECLARATION_EXPECTED),
            ("A<B>[] :: 1 #", 0, DECLARATION_EXPECTED),
            ("class A { } int 1 #", 12, DECLARATION_EXPECTED),
            ("class A { } A 1 #", 12, DECLARATION_EXPECTED),
            ("record 1 #", 0, DECLARATION_EXPECTED),
            ("class A { } <T> void 1 #", 12, DECLARATION_EXPECTED),
            ("class A { } A[] 1 #", 12, DECLARATION_EXPECTED),
            ("enum E { 1 # }", 9, "enum constant expected here"),
            ("enum E { X; 1 # }", 12, "illegal start of type"),
            ("enum E { < #", 9, "illegal start of type"),
            ("enum E { ) #", 9, "enum constant expected here"),
            ("enum E { X; ) #", 12, "illegal start of type"),
            (
                "class A { void f() { abstract 1 #",
                30,
                DECLARATION_EXPECTED,
            ),
            (
                "class A { void f() { abstract a 1 #",
                30,
                DECLARATION_EXPECTED,
            ),
            (
                "class A { void f() { abstract _ #",
                30,
                "underscore not allowed here",
            ),
            ("class A { void f() { abstract assert #", 30, ASSERT_KEYWORD),
            (
                "class A { void f() { abstract a",
                30,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { strictfp 1 #",
                30,
                DECLARATION_EXPECTED,
            ),
            ("class A { void f() { sealed 1 #", 21, "not a statement"),
            (
                "class A { void f() { sealed class #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { sealed enum #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { sealed final #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { sealed abstract #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { sealed strictfp #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { non-sealed @ #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            (
                "class A { void f() { non-sealed class #",
                21,
                "sealed or non-sealed local classes are not allowed",
            ),
            ("class A { void f() { non-sealed 1 #", 24, "not a statement"),
            ("class A { void f() { for (int assert #", 30, ASSERT_KEYWORD),
            ("class A { void f() { for (int enum #", 30, ENUM_KEYWORD),
            (
                "class A { void f() { for (int _ [ #",
                30,
                "the underscore keyword '_' is not allowed to be followed by brackets",
            ),
            (
                "class A { void f() { for (int _ [] #",
                30,
                "the underscore keyword '_' is not allowed to be followed by brackets",
            ),
            (
                "class A { void f() { for (final int assert #",
                36,
                ASSERT_KEYWORD,
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_an_error_javac_reports_behind_its_place_then_returns_what_javac_meets_first()
    {
        let cases = [
            (
                "class A { void f() { if (x) int y; #",
                35,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { if (x) int y;",
                32,
                "variable declaration not allowed here",
            ),
            (
                "class A { void f() { if (x) int y; } int z = #",
                32,
                "variable declaration not allowed here",
            ),
            (
                "class A { void f() { if (x) class B { } #",
                40,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { if (x) final class B { }",
                34,
                "class, interface or enum declaration not allowed here",
            ),
            (
                "class A { void f() { switch (x) { case 1 -> ; #",
                46,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { switch (x) { case 1 -> ;",
                44,
                "unexpected statement in case, expected is an expression, a block or a throw statement",
            ),
            (
                "class A { void f() { switch (x) { case 1 -> a: b(); #",
                52,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { switch (x) { case 1 -> a: b();",
                44,
                "unexpected statement in case, expected is an expression, a block or a throw statement",
            ),
            (
                "class A { void f() { finally { } #",
                33,
                "illegal character: '#'",
            ),
            ("class A { return; #", 18, "illegal character: '#'"),
            ("class A { return;", 10, "reached end of file while parsing"),
            (
                "class A { return; }",
                10,
                "statements not expected outside of methods and initializers",
            ),
            ("class A { while (x) { } #", 24, "illegal character: '#'"),
            ("return; #", 8, "illegal character: '#'"),
            (
                "return;",
                0,
                "statements not expected outside of methods and initializers",
            ),
            ("package a; return; #", 19, "illegal character: '#'"),
            (
                "package a; return;",
                11,
                "statements not expected outside of methods and initializers",
            ),
            ("enum E<T> #", 10, "illegal character: '#'"),
            ("enum E<T>", 7, "enums cannot be generic"),
            ("enum E<@A T> #", 13, "illegal character: '#'"),
            ("enum E<> #", 9, "illegal character: '#'"),
            ("enum E<>", 6, "enums cannot be generic"),
            (
                "class A { void f() { x = yield(1) #",
                34,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = yield(1)",
                25,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                "class A { void f() { x = yield(1).a #",
                25,
                "invalid use of a restricted identifier 'yield' (...)",
            ),
            (
                "class A { void f() { x = o instanceof @B R() #",
                45,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = o instanceof @B R()",
                38,
                "annotations not allowed on record patterns",
            ),
            (
                "class A { void f() { x = o instanceof @B final R() #",
                51,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = o instanceof final R() #",
                48,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = o instanceof final R()",
                38,
                "modifier final not allowed here",
            ),
            (
                "class A { void f() { x = o instanceof final R<B<C>>() #",
                54,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = o instanceof a.@B R() #",
                47,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = o instanceof final R #",
                46,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = o instanceof @B final R #",
                49,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { switch (o) { case @B R() #",
                46,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { switch (o) { case @B R()",
                39,
                "annotations not allowed on record patterns",
            ),
            (
                "class A { void f() { switch (o) { case R(final Q(int y) #",
                56,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { switch (o) { case R(final Q(int y)",
                41,
                "modifier final not allowed here",
            ),
            (
                "class A { void f() { switch (o) { case R(a.@B Q() #",
                50,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { switch (o) { case R(@B Q(), 1 #",
                41,
                "annotations not allowed on record patterns",
            ),
            (
                "class A { void f() { switch (o) { case @B R() -> #",
                39,
                "annotations not allowed on record patterns",
            ),
            (
                "class A { void f() { x = o instanceof @B R() ; #",
                38,
                "annotations not allowed on record patterns",
            ),
            (
                "class A { void f() { x = (var[] a) #",
                35,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = (var[] a)",
                32,
                "'var' is not allowed as an element type of an array",
            ),
            (
                "class A { void f() { x = (var... a) #",
                36,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = (a, b c) #",
                34,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { x = (a, b c)",
                25,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "class A { void f() { x = (a, b c) } #",
                25,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "class A { void f() { var[] a",
                21,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { x = (a [], b) -> 1; #",
                41,
                "illegal character: '#'",
            ),
            ("@A((var[] a) #", 13, "illegal character: '#'"),
            (
                "@A((var[] a)",
                10,
                "'var' is not allowed as an element type of an array",
            ),
            ("@A((a, b c) #", 12, "illegal character: '#'"),
            (
                "@A((a, b c)",
                3,
                "invalid lambda parameter declaration (...)",
            ),
            ("@A(() -> { 1 #", 13, "illegal character: '#'"),
            ("@A(() -> { 1 ; #", 11, "not a statement"),
            ("<T> @A((var[] a) #", 17, "illegal character: '#'"),
            (
                "<T> @A((var[] a)",
                14,
                "'var' is not allowed as an element type of an array",
            ),
            ("<T> @A((a, b c) #", 16, "illegal character: '#'"),
            (
                "<T> @A((a, b c)",
                7,
                "invalid lambda parameter declaration (...)",
            ),
            (
                "<T> @A((a, b c) -> 1) #",
                7,
                "invalid lambda parameter declaration (...)",
            ),
            ("<T> @A(() -> { 1 #", 17, "illegal character: '#'"),
            ("<T> @A(() -> { return; 1 #", 25, "illegal character: '#'"),
            (
                "class A { void f() { x = o instanceof R(D[] @X(@Y(_ #",
                50,
                "underscore not allowed here",
            ),
            (
                "class A { void f() { x = o instanceof R(D @X(_ #",
                45,
                "underscore not allowed here",
            ),
            (
                "class A { void f() { x = o instanceof R(D @X(assert #",
                45,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                "class A { void f() { x = o instanceof R(D @X(enum #",
                45,
                "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
            ),
            (
                "class A { void f() { x = o instanceof R(D @X(_ = #",
                45,
                "underscore not allowed here",
            ),
            (
                "class A { void f() { x = o instanceof R(D @X(a #",
                47,
                "illegal character: '#'",
            ),
            ("class A { @X(_ #", 15, "illegal character: '#'"),
            (
                "class A { @X(_ = 1) int x; }",
                13,
                "underscore not allowed here",
            ),
            (
                "class A { @X(assert = 1) int x; }",
                13,
                "as of release 1.4, 'assert' is a keyword, and may not be used as an identifier",
            ),
            (
                "class A { @X(enum = 1) int x; }",
                13,
                "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
            ),
            (
                "class A { void f() { g((int a .b) #",
                34,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { g((int a .b) -> 1) #",
                40,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { g((int a .b, int c) #",
                41,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { g((int a .b []) #",
                32,
                "',', ')', or '[' expected",
            ),
            (
                "class A { void f() { g((int a .b #",
                33,
                "illegal character: '#'",
            ),
            ("record R(int a.b) #", 18, "illegal character: '#'"),
            (
                "class A { void f(int a, A... b.c) #",
                34,
                "illegal character: '#'",
            ),
            (
                "class A { void f(int a, A... b.c; #",
                32,
                "',', ')', or '[' expected",
            ),
            (
                "class A { void f() { try { } catch (E a.b) #",
                43,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { try { } catch (E a.b[]) #",
                41,
                "')' expected",
            ),
            (
                "class A { void f() { try { } catch (E a.b, #",
                41,
                "')' expected",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_bad_token_javac_peeks_at_before_its_parser_reports_then_returns_the_bad_token()
     {
        let cases = [
            (
                "class A { Object v = (A[] ) #",
                28,
                "illegal character: '#'",
            ),
            (
                "class A { Object v = (A ) -> #",
                29,
                "illegal character: '#'",
            ),
            (
                "class A { void f(Object o) { switch (o) { case A [ ] #",
                53,
                "illegal character: '#'",
            ),
            (
                "class A { void f(Object o) { switch (o) { case R ( ( ) #",
                55,
                "illegal character: '#'",
            ),
            (
                "class A { void f(Object o) { switch (o) { case A<B> #",
                52,
                "illegal character: '#'",
            ),
            ("int[] . #", 8, "illegal character: '#'"),
            ("<T> < #", 6, "illegal character: '#'"),
            ("A[] < #", 6, "illegal character: '#'"),
            ("int . #", 6, "illegal character: '#'"),
            ("A<B>[] :: #", 10, "illegal character: '#'"),
            ("<T> switch #", 11, "illegal character: '#'"),
            ("class A { } void #", 17, "illegal character: '#'"),
            ("class A { } void x #", 19, "illegal character: '#'"),
            ("class A { } A<B> #", 17, "illegal character: '#'"),
            ("class A { } A<B> x #", 19, "illegal character: '#'"),
            ("enum E { X #", 11, "illegal character: '#'"),
            ("enum E { _ #", 11, "illegal character: '#'"),
            (
                "class A { void f() { abstract a #",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { sealed @ #",
                30,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { for (int _ #",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { void f() { for (int a[] #",
                34,
                "illegal character: '#'",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_token_sealed_cannot_stand_before_then_returns_javac_s_error() {
        let cases = [
            (
                "class A { sealed @interface B { } }",
                18,
                "<identifier> expected",
            ),
            ("sealed record B() { }", 0, DECLARATION_EXPECTED),
            (
                "class A { sealed record B() { } }",
                10,
                "'sealed' is not allowed here",
            ),
            (
                "class A { sealed record #",
                10,
                "'sealed' is not allowed here",
            ),
            ("class A { sealed enum #", 22, "illegal character: '#'"),
            ("class A { sealed non #", 21, "illegal character: '#'"),
            (
                "class A { sealed non-sealed 1 #",
                20,
                "<identifier> expected",
            ),
            (
                "class A { non-sealed record B() { } }",
                13,
                "<identifier> expected",
            ),
            (
                "class A { non-sealed @interface #",
                32,
                "illegal character: '#'",
            ),
            (
                "class A { sealed volatile class C { } }",
                10,
                "'sealed' is not allowed here",
            ),
            (
                "class A { sealed sealed class C { } }",
                17,
                "repeated modifier",
            ),
            (
                "class A { sealed non; }",
                10,
                "'sealed' is not allowed here",
            ),
            ("sealed non ; #", 13, "illegal character: '#'"),
            ("sealed enum #", 12, "illegal character: '#'"),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_switch_as_a_type_then_returns_the_missing_parenthesis_or_the_bad_token() {
        let cases = [
            ("class A { void f(switch #", 24, "illegal character: '#'"),
            ("class A { void f(switch x) { } }", 23, "'(' expected"),
            (
                "class A { void f(switch",
                23,
                "reached end of file while parsing",
            ),
            ("class A { List<switch> a; }", 21, "'(' expected"),
            (
                "class A { void f() { final switch #",
                34,
                "illegal character: '#'",
            ),
            (
                "class A { Object v = (A<B> < switch #",
                36,
                "illegal character: '#'",
            ),
            (
                "class A { Object o = a instanceof switch #",
                41,
                "illegal character: '#'",
            ),
            ("<T> switch (", 0, DECLARATION_EXPECTED),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_token_sealed_can_stand_before_then_returns_its_tree() {
        let cases = [
            (
                "sealed enum B { }",
                "(CompilationUnit (EnumDecl (Modifiers) (EnumBody)))",
            ),
            (
                "class A { non-sealed enum B { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (EnumDecl (Modifiers) (EnumBody)))))",
            ),
            (
                "class A { non-sealed @interface B { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (AnnotationTypeDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed interface C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (InterfaceDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed non-sealed class B { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { non-sealed sealed class B { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed @B class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers (Annotation (QualifiedName))) (ClassBody)))))",
            ),
            (
                "class A { non-sealed @B class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers (Annotation (QualifiedName))) (ClassBody)))))",
            ),
            (
                "class A { sealed public class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed protected class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed private class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed static class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed abstract class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed final class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
            (
                "class A { sealed strictfp class C { } }",
                "(CompilationUnit (ClassDecl (Modifiers) (ClassBody (ClassDecl (Modifiers) (ClassBody)))))",
            ),
        ];
        for (source, expected) in cases {
            let tree = parse(source).map(|unit| Node::from(&unit).to_string());

            assert_eq!(tree, Ok(expected.to_owned()), "{source}");
        }
    }

    #[test]
    fn when_parse_with_a_top_level_member_javac_reads_on_speculatively_then_returns_the_bad_token()
    {
        let cases = [
            ("int x = 1 + ; #", 14, "illegal character: '#'"),
            ("var x = 1, y = 2; #", 18, "illegal character: '#'"),
            ("record [ (int a) { } #", 21, "illegal character: '#'"),
            (
                "package a.b; record [ (int a) { } #",
                34,
                "illegal character: '#'",
            ),
        ];
        for (source, offset, message) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned()
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_line_and_message() {
        let cases = [
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-annotated-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-annotated-class-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-assignment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-assignment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-provided-service/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-provided-service/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-variable-arity-receiver/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-character-behind-variable-arity-receiver/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-escaped-end-character-behind-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-escaped-end-character-behind-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/unused-imports/reject-end-character-behind-assignment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/unused-imports/reject-end-character-behind-assignment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-class-named-var-at-end/input.java"),
                include_str!("../tests/fixtures/gjf/reject-class-named-var-at-end/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-before-colon-in-class/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-before-colon-in-class/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-behind-default-initializer/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-behind-default-initializer/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-behind-top-level-member-error/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-behind-top-level-member-error/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-read-behind-expression/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-read-behind-expression/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-read-by-cast-look-ahead/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-read-by-cast-look-ahead/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-read-by-pattern-look-ahead/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-read-by-pattern-look-ahead/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-non-before-illegal-character/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-non-before-illegal-character/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-not-a-statement-before-illegal-character/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-not-a-statement-before-illegal-character/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-before-illegal-character/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-before-illegal-character/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-before-illegal-character/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-static-before-illegal-character/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-body-wrong-token-at-end/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-body-wrong-token-at-end/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-syntax-error-before-empty-character-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-syntax-error-before-empty-character-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-syntax-error-before-illegal-character/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-syntax-error-before-illegal-character/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-syntax-error-before-unclosed-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-syntax-error-before-unclosed-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-wildcard-name-at-end/input.java"),
                include_str!("../tests/fixtures/gjf/reject-wildcard-name-at-end/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-illegal-character-ascii/input.java"),
                include_str!("../tests/fixtures/gjf/reject-illegal-character-ascii/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-supplementary/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-illegal-character-supplementary/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/ident-illegal-arrow/input.java"),
                include_str!("../tests/fixtures/gjf/ident-illegal-arrow/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/ident-illegal-bullet/input.java"),
                include_str!("../tests/fixtures/gjf/ident-illegal-bullet/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/ident-illegal-ideographic-space/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/ident-illegal-ideographic-space/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-explicit-type-arguments-brackets/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-explicit-type-arguments-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-type-arguments-brackets/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-type-arguments-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-explicit-type-arguments-brackets/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-explicit-type-arguments-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-explicit-type-arguments-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-explicit-type-arguments-class-literal/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-bad-annotation/input.java"),
                include_str!("../tests/fixtures/gjf/reject-bad-annotation/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-binary-integer-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-binary-integer-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-type-argument-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-type-argument-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-case-without-switch/input.java"),
                include_str!("../tests/fixtures/gjf/reject-case-without-switch/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-class-member-throws/input.java"),
                include_str!("../tests/fixtures/gjf/reject-class-member-throws/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-type-parameter-void-array-bound/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-type-parameter-void-array-bound/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-unclosed-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-unclosed-type-parameters/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-modifiers-throws/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-modifiers-throws/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-compact-constructor-throws/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws-other-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws-other-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-throws-semicolon/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-type-parameters-throws/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-compact-constructor-type-parameters-throws/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-double-literal-too-small/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-double-literal-too-small/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-else-without-if/input.java"),
                include_str!("../tests/fixtures/gjf/reject-else-without-if/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-of-file-after-assignment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-of-file-after-assignment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-of-file-after-enum-constant/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-of-file-after-enum-constant/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-end-of-file-after-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-end-of-file-after-type-parameters/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-enum-member-throws/input.java"),
                include_str!("../tests/fixtures/gjf/reject-enum-member-throws/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-extra-brace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-extra-brace/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-argument-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-argument-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-float-literal-too-large/input.java"),
                include_str!("../tests/fixtures/gjf/reject-float-literal-too-large/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-chained-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-chained-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-chained-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-chained-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-double-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-double-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-double-literal-too-small/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-double-literal-too-small/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-float-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-float-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-float-literal-too-small/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-float-literal-too-small/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-integer-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-integer-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-long-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-hexadecimal-long-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-block-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-block-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-in-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-identifier-expected-in-parameters/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-illegal-escape/input.java"),
                include_str!("../tests/fixtures/gjf/reject-illegal-escape/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-after-type-declaration/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-after-type-declaration/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-method-reference-record/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-array-method-reference-record/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-empty-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-empty-type-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-type-arguments-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-type-arguments-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-type-arguments-record/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-array-type-arguments-record/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-array-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-array-type-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-record-annotated-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-record-annotated-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-record-annotated-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-record-annotated-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-primitive-array-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-primitive-array-type-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-qualified-array-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-qualified-array-method-reference/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-integer-literal-too-large/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-integer-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-record-compact-constructor-throws/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-interface-record-compact-constructor-throws/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-synchronized-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-synchronized-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-synchronized-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-synchronized-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-long-literal-too-large/input.java"),
                include_str!("../tests/fixtures/gjf/reject-long-literal-too-large/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-reference-type-argument-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-reference-type-argument-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-missing-paren/input.java"),
                include_str!("../tests/fixtures/gjf/reject-missing-paren/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-missing-semicolon/input.java"),
                include_str!("../tests/fixtures/gjf/reject-missing-semicolon/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-negated-parenthesized-integer-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-negated-parenthesized-integer-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-integer-literal-too-large-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-integer-literal-too-large-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-long-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-negative-long-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-nested-record-compact-constructor-throws/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-nested-record-compact-constructor-throws/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-octal-integer-literal-too-large/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-octal-integer-literal-too-large/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-statement-name-then-greater-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-statement-name-then-greater-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-statement-name-then-greater-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-statement-name-then-greater-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-generic-member-throws/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-generic-member-throws/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-member-without-header-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-member-without-header-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-member-without-header-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-member-without-header-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-annotated-later-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-pattern-annotated-later-dimension/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-qualified-member-throws/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-qualified-member-throws/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-field-unclosed-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-field-unclosed-type-parameters/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-annotated-empty-type-parameter/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-annotated-empty-type-parameter/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-empty-bound/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-empty-bound/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-empty-second-bound/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-empty-second-bound/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-empty-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-empty-type-parameters/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-missing-comma/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-missing-comma/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-trailing-comma/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-type-parameters-trailing-comma/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-second-type-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-second-type-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-type-parameters/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-type-parameters/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-type-parameters-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-type-parameters-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-type-parameters-int/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-method-unclosed-type-parameters-int/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-type-argument-class-literal/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-class-literal/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-type-argument-index/input.java"),
                include_str!("../tests/fixtures/gjf/reject-type-argument-index/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-unfinished-annotated-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-unfinished-annotated-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-unfinished-brackets/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-unfinished-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-unbalanced-brace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unbalanced-brace/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-unclosed-comment/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unclosed-comment/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-unterminated-text-block/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unterminated-text-block/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-array-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-array-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-array-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-array-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-intersection-array-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-intersection-array-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-intersection-array-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-cast-intersection-array-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-instanceof-array-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-instanceof-array-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-instanceof-array-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-instanceof-array-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-bound-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-bound-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-super-bound-unfinished-brackets/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-super-bound-unfinished-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-brackets/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-annotated-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-annotated-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-select-annotated-index/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-select-annotated-index/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-annotated-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-head-annotated-method-reference/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-after-call/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotation-after-call/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-after-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-after-class-literal/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-after-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-annotation-after-this/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotation-before-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-before-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-index-lambda-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-index-lambda-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-index-lambda-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-index-lambda-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-select-index-lambda-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-annotated-select-index-lambda-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-call/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-call-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-class-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-annotated-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-annotated-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-nested-annotated-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-argument-dimension-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-argument-dimension-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-generic-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-qualified-generic-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-qualified-generic-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-member-record-pattern/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-member-record-pattern/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-dimension-record-pattern/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-dimension-record-pattern/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-array-select-malformed-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-array-select-malformed-dimension/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotated-index-unclosed/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-unclosed/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-unclosed-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-unclosed-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-unclosed-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-unclosed-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-array-class-literal/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-array-class-literal/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-array-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-array-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-generic-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-typed-segment-generic-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-index-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-index-lambda-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-index-lambda-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-index-lambda-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-index-lambda-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-var-type/input.java"),
                include_str!("../tests/fixtures/gjf/reject-cast-var-type/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-record-type/input.java"),
                include_str!("../tests/fixtures/gjf/reject-cast-record-type/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-yield-type/input.java"),
                include_str!("../tests/fixtures/gjf/reject-cast-yield-type/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-cast-var-bound/input.java"),
                include_str!("../tests/fixtures/gjf/reject-cast-var-bound/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-parenthesized-index-lambda/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-guard-parenthesized-index-lambda/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-parenthesized-names-plus/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-names-plus/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-names-statement/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-names-statement/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-qualified-names-plus/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-qualified-names-plus/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-receiver-wrong-name/input.java"),
                include_str!("../tests/fixtures/gjf/reject-receiver-wrong-name/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-receiver-wrong-name-after-this/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-receiver-wrong-name-after-this/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-receiver-legacy-array/input.java"),
                include_str!("../tests/fixtures/gjf/reject-receiver-legacy-array/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-nested-receiver-varargs/input.java"),
                include_str!("../tests/fixtures/gjf/reject-nested-receiver-varargs/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-receiver-keyword-name/input.java"),
                include_str!("../tests/fixtures/gjf/reject-receiver-keyword-name/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-receiver-underscore-qualifier/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-receiver-underscore-qualifier/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-parameter-underscore/input.java"),
                include_str!("../tests/fixtures/gjf/reject-parameter-underscore/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-later-parameter-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-later-parameter-this/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-record-component-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-record-component-this/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-qualified-this/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-qualified-this/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-catch-parameter-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-catch-parameter-this/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-legacy-array-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-legacy-array-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-legacy-array-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-legacy-array-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-constant-guard-at-end-of-file/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-constant-guard-at-end-of-file/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-constant-guard-at-end-of-file-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-constant-guard-at-end-of-file-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-broken-lambda/input.java"),
                include_str!("../tests/fixtures/gjf/reject-broken-lambda/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-case-constant-guard/input.java"),
                include_str!("../tests/fixtures/gjf/reject-case-constant-guard/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-primitive-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-primitive-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-primitive-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-primitive-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-varargs-after-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-varargs-after-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-void-parameter/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-void-parameter/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-final-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-final-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-final-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-final-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-generic-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-generic-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-generic-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-generic-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-before-primitive-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-without-name-before-primitive-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-generic-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-generic-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-generic-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-generic-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-parameter-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-parameter-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-parameter-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-varargs-parameter-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-lambda-void-parameter/input.java"),
                include_str!("../tests/fixtures/gjf/reject-lambda-void-parameter/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-void-generic-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-void-generic-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-generic-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-generic-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-array-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-array-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-annotated-malformed-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-annotated-malformed-dimension/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-malformed-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-malformed-type-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-malformed-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-malformed-dimension/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-malformed-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-malformed-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-member-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-member-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-dimension-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-dimension-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-generic-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-annotated-generic-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-primitive-dimension-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-primitive-dimension-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-select-after-diamond-without-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-select-after-diamond-without-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-after-empty-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-after-empty-dimension/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-malformed-annotation-before-initializer/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-malformed-annotation-before-initializer/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-dimension-and-initializer-at-end/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-dimension-and-initializer-at-end/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-diamond-at-end/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-diamond-at-end/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-at-end/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments-at-end/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-before-initializer-at-end/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-before-initializer-at-end/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-after-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-after-dimension/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-qualified-creator-array/input.java"),
                include_str!("../tests/fixtures/gjf/reject-qualified-creator-array/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-creator-primitive-array/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-creator-primitive-array/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-qualified-creator-array-initializer/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-qualified-creator-array-initializer/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-initializer-missing-comma/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-initializer-missing-comma/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-type-arguments/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-array-creation-diamond/input.java"),
                include_str!("../tests/fixtures/gjf/reject-array-creation-diamond/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-select-after-diamond/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-select-after-diamond/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-sized-after-empty-first/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-sized-after-empty-first/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-qualified-creator-wildcard/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-creator-wildcard/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-sized-after-empty/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-sized-after-empty/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-qualified-creator-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-creator-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-dimension-missing/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-dimension-missing/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-dimension-and-initializer/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-dimension-and-initializer/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-before-initializer/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-creation-annotation-before-initializer/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-initializer-leading-comma-element/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-initializer-leading-comma-element/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-creator-dot-without-name/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-dot-without-name/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-creator-without-arguments/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-without-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-creator-without-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-creator-without-dimension/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-creator-annotation-without-dimension/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-creator-annotation-without-dimension/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-constructor-invocation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-constructor-invocation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-this-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-this-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-super-select-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-super-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-select-type-arguments-without-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-select-type-arguments-without-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-select-super-without-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-select-super-without-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-super-select-type-arguments-without-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-super-select-type-arguments-without-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-select-type-arguments-without-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-select-type-arguments-without-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-generic-super-without-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-generic-super-without-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-wildcard-type-argument-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-method-reference/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-type-argument-method-reference/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-select-super-without-arguments/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-select-super-without-arguments/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-super-without-suffix/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-super-without-suffix/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-qualified-this-call/input.java"),
                include_str!("../tests/fixtures/gjf/reject-qualified-this-call/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-call-select-this/input.java"),
                include_str!("../tests/fixtures/gjf/reject-call-select-this/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-call-select-class/input.java"),
                include_str!("../tests/fixtures/gjf/reject-call-select-class/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-type-argument/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-type-argument/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-array-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-primitive-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-primitive-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-primitive-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-primitive-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-type-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-type-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-type-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-final-type-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-binding-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-binding-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-binding-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-binding-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-guard-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-guard-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-guard-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-nested-primitive-without-name-guard-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-primitive-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-primitive-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-primitive-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-primitive-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-second-label-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-second-label-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-second-label-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-second-label-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-unnamed-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-unnamed-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-unnamed-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-before-unnamed-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-colon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-colon-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-colon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-colon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-guard-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-guard-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-guard-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-primitive-without-name-guard-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-second-primitive-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-second-primitive-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-second-primitive-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-second-primitive-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-empty-type-arguments-field/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-empty-type-arguments-field/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-empty-type-arguments-parameter/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-empty-type-arguments-parameter/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-empty-type-arguments-local/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-empty-type-arguments-local/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-empty-type-arguments-split-lines/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-empty-type-arguments-split-lines/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-selector-type-arguments-this-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-selector-type-arguments-this-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-selector-type-arguments-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-selector-type-arguments-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-selector-type-arguments-this-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-selector-type-arguments-this-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-selector-type-arguments-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-selector-type-arguments-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-this-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-this-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-this-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-qualified-this-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-typed-this-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-typed-this-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-typed-this-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-typed-this-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-after-selector-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-after-selector-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-after-selector-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-after-selector-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-after-selector-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-after-selector-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-after-selector-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-after-selector-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-call-selector-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-call-selector-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-call-selector-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-call-selector-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-selector-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-selector-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-selector-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-after-selector-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-call-selector-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-call-selector-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-call-selector-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-call-selector-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-selector-type-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-selector-type-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-selector-type-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-super-field-after-selector-type-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-among-enum-constants-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-among-enum-constants-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-among-enum-constants-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-among-enum-constants-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-constant-after-enum-body-leading-comma-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-constant-after-enum-body-leading-comma-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-constant-after-enum-body-leading-comma-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-constant-after-enum-body-leading-comma-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-after-semicolon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-after-semicolon-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-after-semicolon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-after-semicolon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-arguments-after-semicolon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-arguments-after-semicolon-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-arguments-after-semicolon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-arguments-after-semicolon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-body-after-semicolon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-body-after-semicolon-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-body-after-semicolon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constant-with-body-after-semicolon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constants-double-comma-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constants-double-comma-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constants-double-comma-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-constants-double-comma-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-body-end-of-file-after-brace/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-body-end-of-file-after-brace/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-body-end-of-file-after-comma/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-body-end-of-file-after-comma/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-body-end-of-file-after-constant/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-enum-body-end-of-file-after-constant/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-incomplete-explicit-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-incomplete-explicit-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-incomplete-explicit-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-incomplete-explicit-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-implicit-explicit-parameters-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-implicit-explicit-parameters-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-implicit-explicit-parameters-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-implicit-explicit-parameters-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-this-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-this-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-this-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-this-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-name-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-name-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-name-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-name-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-name-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-name-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-name-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-name-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-first-name-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-first-name-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-first-name-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-first-name-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-static-name-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-static-name-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-import-static-name-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-import-static-name-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-name-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-module-name-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-name-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-module-name-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-requires-name-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-requires-name-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-requires-name-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-requires-name-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-exports-to-name-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-exports-to-name-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-exports-to-name-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-exports-to-name-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-access-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-access-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-access-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-access-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-field-access-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-field-access-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-call-field-access-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-call-field-access-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-call-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-call-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-call-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-call-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-this-field-access-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-this-field-access-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-this-field-access-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-this-field-access-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-call-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-call-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-call-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-call-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-reference-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-reference-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-reference-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-reference-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-method-reference-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-local-type-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-local-type-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-local-type-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-local-type-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-name-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-name-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-name-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotation-name-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-annotation-name-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-annotation-name-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-annotation-name-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-annotation-name-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-field-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-parameter-type-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-parameter-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-parameter-type-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-parameter-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-catch-type-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-catch-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-catch-type-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-catch-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-new-type-enum-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-new-type-enum-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-new-type-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-new-type-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-new-type-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-new-type-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-cast-type-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-cast-type-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-cast-type-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-cast-type-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-argument-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-argument-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-argument-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-type-argument-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-bound-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-bound-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-bound-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-bound-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-assert-operand-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-assert-operand-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-assert-operand-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-assert-operand-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-enum-operand-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-enum-operand-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-enum-operand-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-enum-operand-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-qualified-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-qualified-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-qualified-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-annotated-qualified-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-annotation-argument-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-annotation-argument-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-annotation-argument-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-annotation-argument-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-generic-select-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-generic-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-generic-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-generic-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-trailing-comma-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-trailing-comma-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-trailing-comma-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parenthesized-call-trailing-comma-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-label-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-label-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-label-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-label-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-native-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-native-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-native-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-default-native-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-static-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-static-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-static-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-static-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-record-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-record-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-record-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-record-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-void-record-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-void-record-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-void-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotated-void-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-public-case-label-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-public-case-label-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-public-case-label-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-public-case-label-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-nested-record-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-nested-record-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-nested-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-nested-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-nested-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-nested-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-nested-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-nested-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-case-record-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-case-record-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-case-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-case-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-non-sealed-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-non-sealed-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-non-sealed-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-non-sealed-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-closing-brace-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-closing-brace-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-closing-brace-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-closing-brace-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-field-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-field-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-field-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-field-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-method-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-method-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-method-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-package-then-method-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-var-field-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-var-field-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-var-field-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-var-field-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-statement-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-statement-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-statement-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-statement-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-dimensions-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-dimensions-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-dimensions-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-dimensions-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-type-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-type-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-type-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-type-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-array-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-array-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-array-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-permits-array-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-record-array-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-record-array-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-record-array-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-record-array-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-array-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-array-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-array-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-array-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-sealed-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-sealed-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-sealed-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-sealed-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-sealed-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-sealed-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-sealed-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-sealed-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-sealed-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-sealed-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-sealed-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-sealed-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-final-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-final-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-final-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-yield-final-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-literal-annotated-dimension-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-literal-annotated-dimension-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-class-literal-annotated-dimension-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-class-literal-annotated-dimension-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-local-static-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-static-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-local-static-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-static-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-generic-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-generic-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-generic-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-generic-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-int-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-int-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-int-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-unnamed-local-int-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-generic-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-generic-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-generic-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-generic-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-int-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-int-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-int-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-unnamed-int-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-interface-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-interface-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-interface-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-interface-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-abstract-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-abstract-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-abstract-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-abstract-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-record-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-record-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-record-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-record-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-sealed-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-sealed-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-sealed-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-sealed-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-call-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-call-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-call-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-qualified-call-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-qualified-call-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-qualified-call-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-qualified-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-access-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-access-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-access-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-access-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-assignment-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-assignment-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-assignment-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-assignment-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-type-operand-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-type-operand-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-type-operand-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-type-operand-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-generic-array-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-array-assignment-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-array-assignment-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-array-assignment-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-array-assignment-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declarator-dimensions-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declarator-dimensions-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declarator-dimensions-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declarator-dimensions-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-compound-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-resource-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-resource-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-resource-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-resource-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-first-of-two-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-first-of-two-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-first-of-two-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-first-of-two-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-for-each-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-for-each-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-for-each-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-declarator-dimensions-for-each-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-field-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-field-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-field-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-field-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-sealed-field-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-sealed-field-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-sealed-field-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-sealed-field-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-sealed-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-sealed-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-sealed-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-sealed-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-constructor-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-constructor-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-constructor-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-constructor-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-compact-constructor-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-varargs-not-last-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-varargs-not-last-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-varargs-not-last-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-varargs-not-last-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-record-component-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-record-component-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-record-component-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-record-component-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-lambda-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-lambda-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-lambda-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-not-last-lambda-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-before-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-before-semicolon/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-type-arguments-before-call/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-arguments-before-call/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-colon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-colon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-colon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-label-colon-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-label-colon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-label-colon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-label-colon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-label-colon-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-expression-label-arrow-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-expression-label-arrow-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-expression-label-arrow-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-expression-label-arrow-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-directive-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-module-directive-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-directive-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-module-directive-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-throws-type-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-throws-type-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-new-type-after-newline/input.java"),
                include_str!("../tests/fixtures/gjf/reject-new-type-after-newline/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-new-type-after-comment/input.java"),
                include_str!("../tests/fixtures/gjf/reject-new-type-after-comment/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-extends-type-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-extends-type-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-try-resource-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-underscore-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-underscore-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-underscore-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-underscore-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-new-underscore-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-underscore-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-new-underscore-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-new-underscore-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-abstract-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-abstract-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-abstract-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-abstract-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-strictfp-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-strictfp-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-strictfp-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-strictfp-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-final-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-annotation-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-modifier-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-modifier-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-modifier-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-modifier-annotation-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-select-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-qualified-cast-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-qualified-cast-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-qualified-cast-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-qualified-cast-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-wildcard-bound-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-wildcard-bound-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-wildcard-bound-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-wildcard-bound-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-repeated-modifier-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-repeated-modifier-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-repeated-modifier-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-repeated-modifier-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-unclosed-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-unclosed-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-unclosed-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-unclosed-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-qualified-unclosed-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-qualified-unclosed-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-qualified-unclosed-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-qualified-unclosed-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-wildcard-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-wildcard-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-wildcard-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-wildcard-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-array-index-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-array-index-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-array-index-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-array-index-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-this-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-this-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-this-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-this-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-generic-call-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-generic-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-generic-call-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-generic-call-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-new-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-new-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-new-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-new-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-resource-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-resource-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-resource-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-resource-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-bracket-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-bracket-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-bracket-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-bracket-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-type-resource-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-type-resource-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-type-resource-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-type-resource-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-annotation-brackets-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-annotation-brackets-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-annotation-brackets-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-annotation-brackets-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-array-access-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-array-access-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-array-access-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-array-access-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-call-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-call-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-call-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-comparison-operand-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-comparison-operand-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-comparison-operand-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-comparison-operand-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-explicit-generic-call-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-explicit-generic-call-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-explicit-generic-call-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-explicit-generic-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-call-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-call-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-call-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-call-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-integer-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-integer-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-integer-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-integer-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-negative-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-negative-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-negative-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-negative-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-parenthesized-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-parenthesized-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-parenthesized-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-parenthesized-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-select-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-generic-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-generic-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-generic-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-void-generic-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-generic-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-generic-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-generic-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-generic-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-void-generic-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-void-generic-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-void-generic-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-qualified-void-generic-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-permits-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-permits-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-permits-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-permits-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-parameters-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-parameters-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-parameters-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-mixed-parameters-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-primitive-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-array-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-array-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-array-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-array-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-unnamed-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-unnamed-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-unnamed-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-annotated-unnamed-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-array-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-array-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-array-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-array-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-varargs-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-varargs-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-varargs-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-varargs-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-trailing-dimension-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-trailing-dimension-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-trailing-dimension-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-var-trailing-dimension-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-array-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-array-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-array-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-lambda-record-array-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-lambda-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-lambda-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-lambda-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-lambda-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-varargs-lambda-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-varargs-lambda-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-varargs-lambda-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-varargs-lambda-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-intersection-annotation-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-intersection-annotation-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-intersection-annotation-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-cast-intersection-annotation-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-bound-intersection-annotation-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-bound-intersection-annotation-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-bound-intersection-annotation-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-bound-intersection-annotation-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-annotated-array-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-annotated-array-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-annotated-array-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-annotated-array-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-less-than-annotated-operand-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-less-than-annotated-operand-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-less-than-annotated-operand-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-less-than-annotated-operand-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-generic-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-generic-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-generic-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-generic-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-array-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-array-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-array-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotated-array-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-conditional-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-conditional-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-conditional-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-conditional-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-for-variable-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-for-variable-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-for-variable-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-for-variable-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-local-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-local-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-method-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-parenthesized-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-parenthesized-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-parenthesized-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-parenthesized-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-return-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-return-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-return-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-return-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-select-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-select-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-statement-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-statement-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-statement-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-statement-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-unterminated-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-unterminated-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-unterminated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-unterminated-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-annotation-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-annotation-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-annotation-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-annotation-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotation-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotation-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotation-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-annotation-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-argument-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-argument-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-argument-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-argument-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-class-literal-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-class-literal-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-class-literal-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-array-class-literal-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-expression-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-expression-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-void-expression-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-expression-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-operand-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-operand-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-void-operand-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-void-operand-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-array-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-array-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-array-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-var-array-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-for-variable-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-for-variable-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-for-variable-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-for-variable-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-var-array-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-var-array-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-array-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-array-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-field-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-field-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-field-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-field-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-field-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-field-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-field-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-field-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-return-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-return-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-method-return-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-method-return-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-field-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-field-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-field-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-field-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-method-return-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-method-return-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-method-return-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-method-return-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-primitive-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-record-component-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-array-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-for-variable-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-for-variable-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-for-variable-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-for-variable-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-resource-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-resource-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-resource-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-generic-resource-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-primitive-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-for-variable-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-for-variable-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-for-variable-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-for-variable-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-array-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-array-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-array-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-array-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-for-variable-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-for-variable-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-for-variable-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-for-variable-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-member-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-member-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-member-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-member-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-resource-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-resource-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-resource-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-resource-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-two-dimension-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-two-dimension-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-two-dimension-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-generic-two-dimension-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-for-variable-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-for-variable-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-for-variable-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-for-variable-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-local-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-local-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-local-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-primitive-local-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-resource-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-resource-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-resource-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-resource-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-trailing-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-trailing-annotation-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-trailing-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-resource-trailing-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-select-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-array-statement-annotation-before-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-member-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-trailing-annotation-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-trailing-annotation-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-trailing-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-resource-trailing-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-select-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-select-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-select-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-statement-annotation-before-select-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-two-dimension-statement-annotation-before-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-two-dimension-statement-annotation-before-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-two-dimension-statement-annotation-before-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-generic-two-dimension-statement-annotation-before-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-malformed-generic/input.java"),
                include_str!("../tests/fixtures/gjf/reject-malformed-generic/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-keyword-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-keyword-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-keyword-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-keyword-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-local-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-local-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-local-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-local-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-type-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-type-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-type-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-annotation-type-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-exports-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-exports-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-exports-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-exports-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-keyword-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-keyword-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-keyword-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-keyword-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-module-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-module-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-module-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-module-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-static-keyword-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-static-keyword-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-static-keyword-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-import-static-keyword-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-module-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-module-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-module-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-module-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-keyword-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-keyword-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-keyword-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-keyword-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-package-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-parameter-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-parameter-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-parameter-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-parameter-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-requires-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-requires-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-requires-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-requires-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-uses-missing-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-uses-missing-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-uses-missing-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-qualified-name-uses-missing-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-arguments-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-arguments-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-arguments-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-arguments-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-first-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-first-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-first-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-first-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-qualified-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-qualified-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-qualified-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-qualified-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-annotation-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-to-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-to-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-to-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-exports-to-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-first-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-first-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-first-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-first-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-module-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-module-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-module-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-module-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-star-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-star-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-star-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-star-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-member-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-member-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-member-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-import-static-member-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-module-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-module-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-module-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-module-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-to-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-to-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-to-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-opens-to-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-package-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-package-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-package-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-package-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-with-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-with-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-with-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-provides-with-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-requires-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-requires-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-requires-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-requires-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-uses-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-uses-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-uses-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-uses-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-extends-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-extends-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-extends-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-extends-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-implements-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-implements-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-implements-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-implements-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-bound-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-bound-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-bound-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-bound-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-field-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-field-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-field-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-field-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-parameter-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-parameter-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-local-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-local-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-local-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-local-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-instanceof-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-instanceof-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-instanceof-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-instanceof-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-cast-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-cast-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-cast-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-cast-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-argument-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-argument-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-argument-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-type-argument-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-catch-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-catch-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-catch-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-catch-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-new-qualified-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-new-qualified-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-new-qualified-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-new-qualified-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-throws-qualified-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-throws-qualified-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-throws-qualified-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-throws-qualified-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-final-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-do-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-do-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-do-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-do-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-else-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-else-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-else-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-else-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-for-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-for-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-for-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-for-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-array-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-array-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-array-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-array-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-initialized-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-initialized-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-initialized-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-initialized-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-qualified-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-qualified-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-qualified-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-qualified-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-type-argument-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-type-argument-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-type-argument-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-type-argument-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-wildcard-bound-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-wildcard-bound-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-wildcard-bound-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-if-wildcard-bound-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-initialized-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-initialized-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-initialized-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-label-initialized-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-type-argument-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-type-argument-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-type-argument-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-type-argument-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-wildcard-bound-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-wildcard-bound-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-wildcard-bound-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-switch-rule-wildcard-bound-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-initialized-declaration-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-initialized-declaration-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-initialized-declaration-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-embedded-while-initialized-declaration-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotated-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotated-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotated-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotated-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotation-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotation-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotation-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-annotation-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-array-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-array-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-array-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-array-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-compound-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-compound-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-compound-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-compound-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-final-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-final-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-final-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-final-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-for-each-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-for-each-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-for-each-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-for-each-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-initialized-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-initialized-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-initialized-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-initialized-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-non-sealed-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-non-sealed-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-non-sealed-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-non-sealed-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-sealed-class-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-sealed-class-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-sealed-class-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-sealed-class-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-type-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-type-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-type-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-sealed-type-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-spaced-non-sealed-top-level-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-spaced-non-sealed-top-level-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-spaced-non-sealed-top-level-after-minus/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-spaced-non-sealed-top-level-after-minus/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-spaced-non-sealed-top-level-after-space/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-spaced-non-sealed-top-level-after-space/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-label-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-label-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-label-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-static-case-label-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-record-pattern-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-record-pattern-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-record-pattern-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-final-case-record-pattern-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-in-cast-type-argument-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-in-cast-type-argument-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-in-cast-type-argument-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-underscore-in-cast-type-argument-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-wildcard-then-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-wildcard-then-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-wildcard-then-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-creator-wildcard-then-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-wildcard-then-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-wildcard-then-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-wildcard-then-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-wildcard-then-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-wildcard-then-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-wildcard-then-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-wildcard-then-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-wildcard-then-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-assert-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-assert-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-assert-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-assert-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-enum-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-enum-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-enum-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-wildcard-then-enum-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-member-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-member-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-member-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-member-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-primitive-array-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-primitive-array-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-primitive-array-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-primitive-array-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-reference-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-generic-type-reference-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-binary-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-binary-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-binary-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-binary-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-access-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-access-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-access-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-access-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-conditional-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-conditional-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-conditional-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-conditional-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-instanceof-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-instanceof-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-instanceof-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-instanceof-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-binary-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-binary-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-binary-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-binary-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-binary-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-binary-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-binary-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-binary-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-init-type-before-colon/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-type-before-colon/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-type-before-colon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-type-before-colon-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-init-name-before-colon/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-name-before-colon/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-select-before-colon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-select-before-colon/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-before-colon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-init-generic-type-before-colon/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-primitive-type/input.java"),
                include_str!("../tests/fixtures/gjf/reject-resource-primitive-type/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-primitive-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-annotated-head/input.java"),
                include_str!("../tests/fixtures/gjf/reject-resource-annotated-head/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-annotated-head-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-annotated-head-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-annotated-head-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-annotated-head-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-try-without-catch/input.java"),
                include_str!("../tests/fixtures/gjf/reject-try-without-catch/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-try-without-catch-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-try-without-catch-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-finally-without-try/input.java"),
                include_str!("../tests/fixtures/gjf/reject-finally-without-try/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-catch-without-try/input.java"),
                include_str!("../tests/fixtures/gjf/reject-catch-without-try/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-orphaned-default/input.java"),
                include_str!("../tests/fixtures/gjf/reject-orphaned-default/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-break-underscore-label/input.java"),
                include_str!("../tests/fixtures/gjf/reject-break-underscore-label/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-break-underscore-label-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-break-underscore-label-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-continue-enum-label/input.java"),
                include_str!("../tests/fixtures/gjf/reject-continue-enum-label/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-continue-enum-label-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-continue-enum-label-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-else-before-brace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-else-before-brace/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-for-before-brace/input.java"),
                include_str!("../tests/fixtures/gjf/reject-for-before-brace/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-catch-static-parameter/input.java"),
                include_str!("../tests/fixtures/gjf/reject-catch-static-parameter/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-static-parameter-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-static-parameter-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-return-instanceof-final-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-return-instanceof-final-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-return-instanceof-final-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-return-instanceof-final-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-yield-parenthesized-pair/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-yield-parenthesized-pair/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-yield-without-value/input.java"),
                include_str!("../tests/fixtures/gjf/reject-yield-without-value/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-if/input.java"),
                include_str!("../tests/fixtures/gjf/reject-switch-rule-if/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-rule-if-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-switch-rule-if-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-label/input.java"),
                include_str!("../tests/fixtures/gjf/reject-switch-rule-label/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-empty/input.java"),
                include_str!("../tests/fixtures/gjf/reject-switch-rule-empty/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-return/input.java"),
                include_str!("../tests/fixtures/gjf/reject-switch-rule-return/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-switch-rule-yield/input.java"),
                include_str!("../tests/fixtures/gjf/reject-switch-rule-yield/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-unqualified-yield-call/input.java"),
                include_str!("../tests/fixtures/gjf/reject-unqualified-yield-call/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-statement-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-statement-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-statement-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-statement-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-expression-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-expression-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-expression-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-default-guard-expression-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-nested-record-annotated-type-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-nested-record-annotated-type-after-comment/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-case-nested-record-annotated-type-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-case-nested-record-annotated-type-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-interface-modifier/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-annotation-interface-modifier/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-annotation-interface-modifier/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-instanceof-final-annotation-interface-modifier/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-top-level-abstract-semicolon-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-module-without-name/input.java"),
                include_str!("../tests/fixtures/gjf/reject-module-without-name/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-without-name-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-module-without-name-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-module-without-name-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-module-without-name-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-module/input.java"),
                include_str!("../tests/fixtures/gjf/reject-public-module/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-module-after-newline/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-public-module-after-newline/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-module-after-comment/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-public-module-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-annotated-public-package/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package-after-comment/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-annotated-public-package-after-comment/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-open-class/input.java"),
                include_str!("../tests/fixtures/gjf/reject-open-class/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-module-after-class/input.java"),
                include_str!("../tests/fixtures/gjf/reject-module-after-class/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-semicolon-before-import/input.java"),
                include_str!("../tests/fixtures/gjf/reject-semicolon-before-import/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-semicolon-before-module/input.java"),
                include_str!("../tests/fixtures/gjf/reject-semicolon-before-module/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-public-package/input.java"),
                include_str!("../tests/fixtures/gjf/reject-public-package/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-type-argument-annotated-creator/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-type-argument-annotated-creator/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-type-argument-annotated-creator-then-argument/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-parameter-type-argument-annotated-creator-then-argument/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-varargs-receiver-parameter/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-varargs-receiver-parameter/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-unfinished-select-before-annotation/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-unfinished-select-before-annotation/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-annotated-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-annotated-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-array-class-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-field-type-array-class-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-local-type-class-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-local-type-class-select/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-local-type-typed-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-local-type-typed-select/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-array-this-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-array-this-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-primitive-select-without-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-primitive-select-without-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-extends-type-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-implements-type-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-bound-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-bound-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-throws-type-arguments/input.java"),
                include_str!("../tests/fixtures/gjf/reject-throws-type-arguments/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-throws-type-typed-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-throws-type-typed-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-type-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-catch-type-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-resource-type-class-select/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-type-class-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-each-type-class-select/input.java"),
                include_str!("../tests/fixtures/gjf/reject-each-type-class-select/expected.error"),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-annotations-before-dot-without-name/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-local-type-annotations-before-dot-without-name/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-call-annotations-before-dot/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-call-annotations-before-dot/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-void-unfinished-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-void-unfinished-select/expected.error"
                ),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-type-argument-void-brackets/input.java"),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-void-brackets/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-generic-array-class-select/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-type-argument-generic-array-class-select/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-annotated-reference-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-for-update-annotated-reference-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-access-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-array-access-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-inner-creation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-inner-creation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-missing-assignment-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-resource-missing-assignment-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-array-access-annotation-after-newline/expected.error"
                ),
            ),
            (
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-annotation-after-newline/input.java"
                ),
                include_str!(
                    "../tests/fixtures/gjf/reject-statement-field-annotation-after-newline/expected.error"
                ),
            ),
        ];
        for (source, error) in cases {
            let reported = parse(source).map_err(|e| {
                let located = pipeline::Located::at(source, pipeline::Rejection::from(e));
                (
                    located.line_column.map(|at| format!("L{}", at.line)),
                    located.message,
                )
            });

            let expected = error.split_once(' ').zip(error.split_once(" error: ")).map(
                |((line, _), (_, message))| (Some(line.to_owned()), message.trim_end().to_owned()),
            );
            assert_eq!(reported.err(), expected, "{source}");
        }
    }

    #[test]
    fn when_rejection_from_with_oracle_rejected_fixtures_then_returns_the_oracle_line() {
        let cases = [
            (
                include_str!("../tests/fixtures/gjf/reject-illegal-character-ascii/input.java"),
                include_str!("../tests/fixtures/gjf/reject-illegal-character-ascii/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-bad-annotation/input.java"),
                include_str!("../tests/fixtures/gjf/reject-bad-annotation/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-case-without-switch/input.java"),
                include_str!("../tests/fixtures/gjf/reject-case-without-switch/expected.error"),
            ),
            (
                include_str!("../tests/fixtures/gjf/reject-class-member-throws/input.java"),
                include_str!("../tests/fixtures/gjf/reject-class-member-throws/expected.error"),
            ),
        ];
        for (source, error) in cases {
            let rejection = parse(source).map(|_| ()).map_err(pipeline::Rejection::from);

            let located = rejection.map_err(|r| {
                let pipeline::Located {
                    line_column,
                    message,
                } = pipeline::Located::at(source, r);
                (line_column.map(|at| format!("L{}", at.line)), message)
            });
            let expected = error.split_once(' ').zip(error.split_once(" error: ")).map(
                |((line, _), (_, message))| (Some(line.to_owned()), message.trim_end().to_owned()),
            );
            assert_eq!(located.err(), expected, "{source}");
        }
    }

    #[test]
    fn when_parse_with_several_modifiers_on_a_pattern_then_returns_the_first_in_javac_flag_order() {
        let cases = [
            (
                "switch (o) { case private public String s -> {} }",
                "public",
            ),
            (
                "switch (o) { case protected private String s -> {} }",
                "private",
            ),
            (
                "switch (o) { case static protected String s -> {} }",
                "protected",
            ),
            (
                "switch (o) { case synchronized static String s -> {} }",
                "static",
            ),
            (
                "switch (o) { case volatile synchronized String s -> {} }",
                "synchronized",
            ),
            (
                "switch (o) { case transient volatile String s -> {} }",
                "volatile",
            ),
            (
                "switch (o) { case native transient String s -> {} }",
                "transient",
            ),
            (
                "switch (o) { case abstract native String s -> {} }",
                "native",
            ),
            (
                "switch (o) { case strictfp abstract String s -> {} }",
                "abstract",
            ),
            (
                "switch (o) { case sealed strictfp String s -> {} }",
                "strictfp",
            ),
            (
                "switch (o) { case sealed non-sealed String s -> {} }",
                "sealed",
            ),
            (
                "switch (o) { case non-sealed final String s -> {} }",
                "non-sealed",
            ),
            (
                "switch (o) { case final transient String s -> {} }",
                "transient",
            ),
            ("if (o instanceof default strictfp String s) {}", "strictfp"),
            (
                "if (o instanceof default sealed final String s) {}",
                "default",
            ),
        ];
        for (statement, reported) in cases {
            let source = format!("class A {{ void f(Object o) {{ {statement} }} }}");

            let message = parse(&source).map_err(|e| pipeline::Rejection::from(e).message);

            assert_eq!(
                message.err(),
                Some(format!("modifier {reported} not allowed here")),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_modifier_a_pattern_refuses_at_the_end_then_returns_it_at_the_token_behind()
    {
        let cases = [
            (
                "class A { void k(Object o) { switch (o) { case static",
                53,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case public static",
                60,
                "public",
            ),
            (
                "class A { void k(Object o) { switch (o) { case final static",
                59,
                "static",
            ),
            (
                "class A { void k(Object o) { if (o instanceof static",
                52,
                "static",
            ),
            (
                "class A { void k(Object o) { if (o instanceof abstract",
                54,
                "abstract",
            ),
            (
                "class A { void k(Object o) { if (o instanceof R(static",
                54,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case @A static",
                56,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static  ",
                55,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static\t",
                54,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static\n",
                54,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static\n\n\n",
                56,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static\r\n",
                55,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static // c",
                58,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static /* c */",
                61,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static /** c */\n",
                63,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static enum",
                54,
                "static",
            ),
            (
                "class A { void k(Object o) { switch (o) { case static @interface",
                55,
                "static",
            ),
        ];
        for (source, offset, modifier) in cases {
            let error = parse(source).map(|_| ());

            assert_eq!(
                error,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: format!("modifier {modifier} not allowed here")
                })),
                "{source}"
            );
        }
    }

    #[test]
    fn when_parse_with_a_parenthesis_then_returns_a_cast_where_javac_analyze_parens_finds_one() {
        let cases = [
            ("(int[]) y", "(Cast"),
            ("(@a.B(1) C) y", "(Cast"),
            ("(@A B) y", "(Cast"),
            ("(a[][]) y", "(Cast"),
            ("(a[0]) + b", "(Binary (Parenthesized"),
            ("(List<List<A>>) y", "(Cast"),
            ("(A<B<C<D>>>) y", "(Cast"),
            ("(A<B>.C) y", "(Cast"),
            ("(a > b) + c", "(Binary (Parenthesized"),
            ("(A<B<C>, D>) y", "(Cast"),
            ("(a(b)) + c", "(Binary (Parenthesized"),
            ("(Map<K, V>) y", "(Cast"),
            ("(List<? extends A>) y", "(Cast"),
            ("(List<?>) y", "(Cast"),
            ("(a.B & C) y", "(Cast"),
            ("(a + b) * c", "(Binary (Parenthesized"),
        ];
        for (expression, shape) in cases {
            let source = format!("class A {{ void f() {{ x = {expression}; }} }}");

            let tree = parse(&source).map(|unit| Node::from(&unit).to_string());

            assert!(
                tree.as_ref()
                    .is_ok_and(|t| t.contains(&format!("(Assignment (Name) {shape}"))),
                "{source}: {tree:?}"
            );
        }
    }

    #[test]
    fn when_parse_with_modifiers_of_a_local_declaration_then_returns_javac_s_error_or_reads_it() {
        let cases = [
            (
                "class A { Object o = (int b, static int a) -> 1; }",
                Err((36, "modifier static not allowed here")),
            ),
            (
                "class A { Object o = (int b, static @A int a) -> 1; }",
                Err((39, "modifier static not allowed here")),
            ),
            (
                "class A { Object o = (int b, default int a) -> 1; }",
                Err((37, "modifier default not allowed here")),
            ),
            (
                "class A { Object o = (final static int a) -> 1; }",
                Err((35, "modifier static not allowed here")),
            ),
            (
                "class A { Object o = (final @A abstract int a) -> 1; }",
                Err((40, "modifier abstract not allowed here")),
            ),
            (
                "class A { Object o = (int... b, static int a) -> 1; }",
                Err((29, "varargs parameter must be the last parameter")),
            ),
            (
                "class A { Object o = (enum a) -> 1; }",
                Err((22, "modifier enum not allowed here")),
            ),
            (
                "class A { Object o = (int b, @interface a) -> 1; }",
                Err((30, "modifier interface not allowed here")),
            ),
            (
                "class A { Object o = (final static",
                Err((34, "modifier static not allowed here")),
            ),
            (
                "class A { Object o = (int a, static",
                Err((35, "modifier static not allowed here")),
            ),
            (
                "class A { Object o = (static int a) -> 1; }",
                Err((22, "illegal start of expression")),
            ),
            ("class A { Object o = (final int a) -> 1; }", Ok(())),
            (
                "class A { void f() { for (final static int i = 0; ; ) {} } }",
                Err((39, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { for (@A static int i = 0; ; ) {} } }",
                Err((36, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { for (final static int i : x) {} } }",
                Err((39, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { for (@A interface i : x) {} } }",
                Err((29, "modifier interface not allowed here")),
            ),
            (
                "class A { void f() { for (final static",
                Err((38, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { for (static int i = 0; ; ) {} } }",
                Err((26, "illegal start of expression")),
            ),
            (
                "class A { void f() { for (enum i = 0; ; ) {} } }",
                Err((
                    26,
                    "as of release 5, 'enum' is a keyword, and may not be used as an identifier",
                )),
            ),
            (
                "class A { void f() { for (final @A int i = 0; ; ) {} } }",
                Ok(()),
            ),
            (
                "class A { void f() { try (final static R r = a) {} } }",
                Err((39, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { try (@A volatile R r = a) {} } }",
                Err((38, "modifier volatile not allowed here")),
            ),
            (
                "class A { void f() { try (final R a = b; @A static R r = a) {} } }",
                Err((51, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { try (final enum r = a) {} } }",
                Err((32, "modifier enum not allowed here")),
            ),
            (
                "class A { void f() { try (final static",
                Err((38, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { try (static R r = a) {} } }",
                Err((26, "illegal start of expression")),
            ),
            ("class A { void f() { try (final @A R r = a) {} } }", Ok(())),
            (
                "class A { void f() { try {} catch (final static E e) {} } }",
                Err((48, "modifier static not allowed here")),
            ),
            (
                "class A { void f() { try {} catch (@A enum e) {} } }",
                Err((38, "modifier enum not allowed here")),
            ),
            (
                "class A { void f(static int a) { } }",
                Err((24, "modifier static not allowed here")),
            ),
            (
                "class A { void f(int b, final native int a) { } }",
                Err((37, "modifier native not allowed here")),
            ),
            (
                "class A { void f(enum a) { } }",
                Err((17, "modifier enum not allowed here")),
            ),
            (
                "class A { void f(interface a) { } }",
                Err((17, "modifier interface not allowed here")),
            ),
            (
                "class A { void f(@interface a) { } }",
                Err((18, "modifier interface not allowed here")),
            ),
            (
                "class A { void f(enum",
                Err((17, "modifier enum not allowed here")),
            ),
            (
                "class A { A(@A enum a) { } }",
                Err((15, "modifier enum not allowed here")),
            ),
            (
                "class A { @B(f((int b, static int a) -> 1)) int x; }",
                Err((30, "modifier static not allowed here")),
            ),
            (
                "@B(f((final static int a) -> 1)) class A { }",
                Err((19, "modifier static not allowed here")),
            ),
        ];
        for (source, expected) in cases {
            let parsed = parse(source).map(|_| ());

            assert_eq!(
                parsed,
                expected.map_err(|(offset, message): (usize, &str)| {
                    ParseError::Diagnostic(Diagnostic {
                        offset,
                        message: message.to_owned(),
                    })
                }),
                "{source}"
            );
        }
    }
    #[test]
    fn when_parse_with_a_wrong_member_in_an_anonymous_class_or_enum_constant_then_returns_javac_s_error()
     {
        let cases = [
            (
                "class A { void outer() { new Object() { Object * q = 1; }; } }",
                46,
                "<identifier> expected",
            ),
            (
                "class A { Object o = new B() { int 1; }; }",
                34,
                "<identifier> expected",
            ),
            (
                "class A { Object o = new B() { 1 }; }",
                31,
                "illegal start of type",
            ),
            (
                "class A { Object o = new B() { int x } }",
                36,
                "';' expected",
            ),
            (
                "class A { Object o = new B() { record R { } }; }",
                39,
                "'(' expected",
            ),
            (
                "class A { Object o = new B() { void f() }; }",
                39,
                "'{' or ';' expected",
            ),
            (
                "class A { Object o = new B() { if (a) { } }; }",
                31,
                "statements not expected outside of methods and initializers",
            ),
            (
                "class A { Object o = new B() { private private int x; }; }",
                39,
                "repeated modifier",
            ),
            (
                "class A { Object o = new B() { void f() { g( } }; }",
                45,
                "illegal start of expression",
            ),
            (
                "class A { Object o = new B() { Object p = new C() { int 1; }; }; }",
                55,
                "<identifier> expected",
            ),
            (
                "class A { Object o = a.new B() { int 1; }; }",
                36,
                "<identifier> expected",
            ),
            (
                "class A { Object o = f(new B() { int 1; }); }",
                36,
                "<identifier> expected",
            ),
            (
                "class A { Object o = (new B() { int 1; }); }",
                35,
                "<identifier> expected",
            ),
            (
                "class A { Object o = (C) new B() { int 1; }; }",
                38,
                "<identifier> expected",
            ),
            (
                "class A { Object o = a ? new B() { int 1; } : b; }",
                38,
                "<identifier> expected",
            ),
            (
                "class A { Object o = new B[] { new B() { int 1; } }; }",
                44,
                "<identifier> expected",
            ),
            (
                "class A { Object o = () -> new B() { int 1; }; }",
                40,
                "<identifier> expected",
            ),
            (
                "class A { @X(new B() { int 1; }) int z; }",
                26,
                "<identifier> expected",
            ),
            (
                "class A { @X({new B() { int 1; }}) int z; }",
                27,
                "<identifier> expected",
            ),
            (
                "@X(new B() { int 1; }) class A { }",
                16,
                "<identifier> expected",
            ),
            (
                "class A { void f() { switch (a) { case new B() { int 1; } -> { } } } }",
                52,
                "<identifier> expected",
            ),
            (
                "class A { void f() { try (new B() { int 1; }) { } } }",
                39,
                "<identifier> expected",
            ),
            (
                "Object o = new B() { int 1; };",
                24,
                "<identifier> expected",
            ),
            (
                "class A { Object o = new B() { int 1; }; } #",
                34,
                "<identifier> expected",
            ),
            (
                "class A { void f() { x = new B() {",
                34,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = new B() { public void",
                42,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = new B() { void f() { }",
                43,
                "reached end of file while parsing",
            ),
            (
                "class A { Object o = f(new B() { public",
                39,
                "reached end of file while parsing",
            ),
            (
                "class A { @X(new B() { int",
                26,
                "reached end of file while parsing",
            ),
            ("enum E { X { int = 1; } }", 16, "<identifier> expected"),
            ("enum E { X { @A = 1; } }", 16, "illegal start of type"),
            ("enum E { X { import a; } }", 13, "illegal start of type"),
            ("enum E { X { void f() } }", 21, "'{' or ';' expected"),
            ("enum E { X { record R { } } }", 21, "'(' expected"),
            ("enum E { X { int x } }", 18, "';' expected"),
            (
                "enum E { X { if (a) { } } }",
                13,
                "statements not expected outside of methods and initializers",
            ),
            ("enum E { X(1) { int 1; } }", 19, "<identifier> expected"),
            (
                "enum E { X(new B() { int 1; }) }",
                24,
                "<identifier> expected",
            ),
            (
                "enum E { X { int a; }, Y { int; } }",
                30,
                "<identifier> expected",
            ),
            (
                "enum E { X { enum F { Y { int 1; } } } }",
                29,
                "<identifier> expected",
            ),
            (
                "class A { enum E { X { int 1; } } }",
                26,
                "<identifier> expected",
            ),
            ("enum E { X { int 1; } } #", 16, "<identifier> expected"),
            ("enum E { X {", 12, "reached end of file while parsing"),
            (
                "enum E { X { public void f() { }",
                32,
                "reached end of file while parsing",
            ),
            (
                "enum E { X { }, Y { int",
                23,
                "reached end of file while parsing",
            ),
            (
                "class A { void f() { if (new B()) { int 1; } } }",
                36,
                "not a statement",
            ),
            (
                "class A { Object o = new B() { } { int 1; } }",
                32,
                "';' expected",
            ),
            ("enum E { X { } int a; }", 14, "',', '}', or ';' expected"),
        ];
        for (source, offset, message) in cases {
            let parsed = parse(source).map(|_| ());

            assert_eq!(
                parsed,
                Err(ParseError::Diagnostic(Diagnostic {
                    offset,
                    message: message.to_owned(),
                })),
                "{source}"
            );
        }
    }
}
