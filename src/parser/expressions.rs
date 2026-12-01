use super::declarations::{Arity, Finality, Modified, PatternModifiers, VARARGS_NOT_LAST};
use super::projection::{Construct, project};
use super::statements::PatternPosition;
use super::types::{
    Arrayed, CREATED_TYPE, DIMENSIONS, Dimensions, Restriction, TYPE_ARGUMENTS, TYPE_OR_VOID, Type,
    TypeOrVoid, UNCHECKED_TYPE, UNCHECKED_TYPE_OR_VOID, UNRESTRICTED_TYPE_OR_VOID,
};
use super::{Expected, ParseError, Parsed, Parser, TypeContext};
use crate::lexer::token::{Keyword, Punct, TokenKind};
use crate::parser::syntax::{Element, Node, NodeKind};

const CLASS_LITERAL_ANNOTATED: &str = "no annotations are allowed in the type of a class literal";

const BINARY: [(Punct, u8); 19] = [
    (Punct::PipePipe, 1),
    (Punct::AmpAmp, 2),
    (Punct::Pipe, 3),
    (Punct::Caret, 4),
    (Punct::Amp, 5),
    (Punct::EqEq, 6),
    (Punct::BangEq, 6),
    (Punct::Lt, 7),
    (Punct::Gt, 7),
    (Punct::LtEq, 7),
    (Punct::GtEq, 7),
    (Punct::LtLt, 8),
    (Punct::GtGt, 8),
    (Punct::GtGtGt, 8),
    (Punct::Plus, 9),
    (Punct::Minus, 9),
    (Punct::Star, 10),
    (Punct::Slash, 10),
    (Punct::Percent, 10),
];

const INSTANCEOF_PRECEDENCE: u8 = 7;

impl Parser<'_> {
    fn lambda_start(&self) -> LambdaStart {
        match (self.kind(0), self.kind(1), self.split) {
            (
                TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore),
                TokenKind::Punct(Punct::Arrow),
                _,
            ) => LambdaStart::Lambda(Lambda::Single),
            (TokenKind::Punct(Punct::LParen), _, None) => {
                match self.analyze_parens(0, 0, false, Parens::Other) {
                    Parens::ExplicitLambda => LambdaStart::Lambda(Lambda::Explicit),
                    Parens::ImplicitLambda => LambdaStart::Lambda(Lambda::Implicit),
                    Parens::Cast | Parens::Other => LambdaStart::Other,
                }
            }
            _ => LambdaStart::Other,
        }
    }

    pub(super) fn expression(&mut self) -> Parsed {
        match self.lambda_start() {
            LambdaStart::Lambda(lambda) => self.lambda(lambda),
            LambdaStart::Other => {
                let target = self.conditional_expression()?;
                self.assignment_rest(target)
            }
        }
    }

    fn assignment_rest(&mut self, target: Element) -> Parsed {
        match self.kind(0) {
            TokenKind::Punct(
                Punct::Assign
                | Punct::PlusEq
                | Punct::MinusEq
                | Punct::StarEq
                | Punct::SlashEq
                | Punct::PercentEq
                | Punct::AmpEq
                | Punct::PipeEq
                | Punct::CaretEq
                | Punct::LtLtEq
                | Punct::GtGtEq
                | Punct::GtGtGtEq,
            ) => {
                let mut children = vec![target];
                self.bump(&mut children);
                children.push(self.expression()?);
                Ok(Element::Node(Node {
                    kind: NodeKind::Assignment,
                    children,
                }))
            }
            _ => Ok(target),
        }
    }

    fn lambda(&mut self, lambda: Lambda) -> Parsed {
        let mut children = Vec::new();
        let parameters = match lambda {
            Lambda::Explicit => self.explicit_parameters()?,
            Lambda::Implicit => self.implicit_parameters()?,
            Lambda::Single => {
                let mut parameter = Vec::new();
                self.bump(&mut parameter);
                parameter
            }
        };
        children.push(Element::Node(Node {
            kind: NodeKind::LambdaParameters,
            children: parameters,
        }));
        self.expect(Expected::Arrow, &mut children)?;
        match self.kind(0) {
            TokenKind::Punct(Punct::LBrace) => children.push(self.block()?),
            _ => children.push(self.expression()?),
        }
        Ok(Element::Node(Node {
            kind: NodeKind::Lambda,
            children,
        }))
    }

    fn explicit_parameters(&mut self) -> Result<Vec<Element>, ParseError> {
        let open = self.token(0).map_or(self.scan.source.len(), |t| t.start);
        let mut parameters = Vec::new();
        self.bump(&mut parameters);
        let classified = match self.kind(0) == TokenKind::Punct(Punct::RParen) {
            true => Parameters::Empty,
            false => {
                let (first, arity) = self.explicit_parameter(&mut parameters)?;
                self.explicit_rest(
                    &mut parameters,
                    Self::classify(Parameters::Empty, first),
                    arity,
                )?
            }
        };
        match self.kind(0) == TokenKind::Punct(Punct::RParen) {
            true => self.bump(&mut parameters),
            false => self.missing("',', ')', or '[' expected")?,
        }
        match classified {
            Parameters::Empty | Parameters::Uniform(_) => Ok(parameters),
            Parameters::Mixed => Err(ParseError {
                offset: open,
                message: "invalid lambda parameter declaration (...)".to_owned(),
            }),
            Parameters::VarArray(offset) => Err(ParseError {
                offset,
                message: "'var' is not allowed as an element type of an array".to_owned(),
            }),
        }
    }

    fn explicit_rest(
        &mut self,
        parameters: &mut Vec<Element>,
        classified: Parameters,
        arity: Arity,
    ) -> Result<Parameters, ParseError> {
        match (self.kind(0), arity) {
            (TokenKind::Punct(Punct::Comma), Arity::Variable(name)) => Err(ParseError {
                offset: name,
                message: VARARGS_NOT_LAST.to_owned(),
            }),
            (TokenKind::Punct(Punct::Comma), Arity::Fixed) => {
                self.bump(parameters);
                let (next, arity) = self.explicit_parameter(parameters)?;
                self.explicit_rest(parameters, Self::classify(classified, next), arity)
            }
            (_, Arity::Fixed | Arity::Variable(_)) => Ok(classified),
        }
    }

    fn classify(classified: Parameters, next: Parameter) -> Parameters {
        match (classified, next) {
            (Parameters::Empty | Parameters::Uniform(_), Parameter::VarArray(offset)) => {
                Parameters::VarArray(offset)
            }
            (Parameters::Empty, Parameter::Kind(kind)) => Parameters::Uniform(kind),
            (Parameters::Uniform(kind), Parameter::Kind(next)) if kind == next => {
                Parameters::Uniform(kind)
            }
            (Parameters::Uniform(_), Parameter::Kind(_)) => Parameters::Mixed,
            (settled @ (Parameters::Mixed | Parameters::VarArray(_)), _) => settled,
        }
    }

    fn explicit_parameter(
        &mut self,
        parameters: &mut Vec<Element>,
    ) -> Result<(Parameter, Arity), ParseError> {
        let mut parameter = Vec::new();
        let modified = self.modifiers(&mut parameter)?;
        let (declared, varargs) = match self.read(UNCHECKED_TYPE_OR_VOID)? {
            void @ TypeOrVoid::Void { .. } => {
                parameter.push(self.weave(project(Construct::TypeOrVoid(void))));
                let varargs = match self.kind(0) {
                    TokenKind::Punct(Punct::Ellipsis) => {
                        self.bump(&mut parameter);
                        Arity::Variable(self.token(0).map_or(self.scan.source.len(), |t| t.start))
                    }
                    _ => Arity::Fixed,
                };
                (Declared::Explicit, varargs)
            }
            TypeOrVoid::Type(ty) => {
                let declared = self.declared_kind(&ty)?;
                parameter.push(self.weave(project(Construct::Type(ty))));
                (declared, self.variable_arity(&mut parameter)?)
            }
        };
        let at = self.token(0).map_or(self.scan.source.len(), |t| t.start);
        let named = match (self.kind(0), modified) {
            (TokenKind::Keyword(Keyword::Underscore), _) => {
                self.bump(&mut parameter);
                Named::Yes
            }
            (TokenKind::Identifier | TokenKind::Keyword(Keyword::Assert | Keyword::Enum), _)
            | (_, Modified::Yes(_)) => {
                self.name(&mut parameter)?;
                Named::Yes
            }
            (_, Modified::No) => Named::No,
        };
        let trailing = self.dimensions(&mut parameter)?;
        if self.kind(0) == TokenKind::Punct(Punct::At) {
            self.probe(Self::annotations)?;
            return self.fail("illegal start of expression");
        }
        let kind = match (declared, varargs, trailing, named) {
            (Declared::Var(_), _, Dimensions::Annotated, Named::Yes) => {
                Parameter::Kind(LambdaParameter::Explicit)
            }
            (Declared::Var(Arrayed::Yes), _, Dimensions::Absent | Dimensions::Plain, _)
            | (
                Declared::Var(Arrayed::No),
                Arity::Variable(_),
                Dimensions::Absent | Dimensions::Plain,
                _,
            )
            | (Declared::Var(Arrayed::No), Arity::Fixed, Dimensions::Plain, _) => {
                Parameter::VarArray(at)
            }
            (_, _, _, Named::No) => Parameter::Kind(LambdaParameter::Implicit),
            (Declared::Var(Arrayed::No), Arity::Fixed, Dimensions::Absent, Named::Yes) => {
                Parameter::Kind(LambdaParameter::Var)
            }
            (Declared::Explicit, _, _, Named::Yes) => Parameter::Kind(LambdaParameter::Explicit),
        };
        parameters.push(Element::Node(Node {
            kind: NodeKind::FormalParameter,
            children: parameter,
        }));
        Ok((kind, varargs))
    }

    fn declared_kind(&self, ty: &Type) -> Result<Declared, ParseError> {
        match ty.restriction() {
            Restriction::Unrestricted => Ok(Declared::Explicit),
            Restriction::Var(arrayed, _) => Ok(Declared::Var(arrayed)),
            Restriction::Restricted(failure) => Err(self.scan.error(failure)),
        }
    }

    fn implicit_parameters(&mut self) -> Result<Vec<Element>, ParseError> {
        let mut parameters = Vec::new();
        self.bump(&mut parameters);
        self.implicit_parameter(&mut parameters)?;
        while self.kind(0) == TokenKind::Punct(Punct::Comma) {
            self.bump(&mut parameters);
            self.implicit_parameter(&mut parameters)?;
        }
        match self.kind(0) == TokenKind::Punct(Punct::RParen) {
            true => self.bump(&mut parameters),
            false => self.missing("')' expected")?,
        }
        Ok(parameters)
    }

    fn implicit_parameter(&mut self, out: &mut Vec<Element>) -> Result<(), ParseError> {
        let start = self.token(0).map_or(self.scan.source.len(), |t| t.start);
        match self.kind(0) {
            TokenKind::Keyword(Keyword::Underscore) => self.bump(out),
            TokenKind::Identifier | TokenKind::Keyword(Keyword::Assert | Keyword::Enum) => {
                self.name(out)?;
                if self.kind(0) == TokenKind::Punct(Punct::Dot) {
                    let mut ignored = Vec::new();
                    while self.kind(0) == TokenKind::Punct(Punct::Dot) {
                        self.bump(&mut ignored);
                        self.name(&mut ignored)?;
                    }
                    return Err(ParseError {
                        offset: start,
                        message: "<identifier> expected".to_owned(),
                    });
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn conditional_expression(&mut self) -> Parsed {
        let operand = self.unary()?;
        let condition = self.binary(1, operand)?;
        self.conditional_rest(condition)
    }

    fn conditional_rest(&mut self, condition: Element) -> Parsed {
        match self.kind(0) {
            TokenKind::Punct(Punct::Question) => {
                let mut children = vec![condition];
                self.bump(&mut children);
                children.push(self.expression()?);
                self.expect(Expected::Colon, &mut children)?;
                match self.lambda_start() {
                    LambdaStart::Lambda(lambda) => children.push(self.lambda(lambda)?),
                    LambdaStart::Other => children.push(self.conditional_expression()?),
                }
                Ok(Element::Node(Node {
                    kind: NodeKind::Conditional,
                    children,
                }))
            }
            _ => Ok(condition),
        }
    }

    fn binary(&mut self, minimum: u8, mut left: Element) -> Parsed {
        loop {
            let operator = match self.kind(0) {
                TokenKind::Keyword(Keyword::Instanceof) => Some(INSTANCEOF_PRECEDENCE),
                TokenKind::Punct(punct) => BINARY
                    .iter()
                    .find(|(p, _)| *p == punct)
                    .map(|(_, precedence)| *precedence),
                _ => None,
            };
            match (operator, self.kind(0)) {
                (Some(precedence), TokenKind::Keyword(Keyword::Instanceof))
                    if precedence >= minimum =>
                {
                    let mut children = vec![left];
                    self.bump(&mut children);
                    let pattern = self.probe(|p| {
                        let mut ignored = Vec::new();
                        p.modifiers(&mut ignored)?;
                        p.read(TYPE_OR_VOID)?;
                        Ok(p.kind(0))
                    });
                    match pattern {
                        Ok(
                            TokenKind::Identifier
                            | TokenKind::Keyword(Keyword::Underscore)
                            | TokenKind::Punct(Punct::LParen),
                        ) => {
                            children.push(self.pattern(PatternPosition::Top)?);
                        }
                        _ => {
                            match self.pattern_modifiers(&mut children)? {
                                PatternModifiers::Final
                                | PatternModifiers::Annotated(_, Finality::Final) => {
                                    return self.fail("modifier final not allowed here");
                                }
                                PatternModifiers::None
                                | PatternModifiers::Annotated(_, Finality::NotFinal) => {}
                            }
                            children.push(self.take(UNRESTRICTED_TYPE_OR_VOID, Construct::from)?);
                        }
                    }
                    left = Element::Node(Node {
                        kind: NodeKind::InstanceOf,
                        children,
                    });
                }
                (Some(precedence), _) if precedence >= minimum => {
                    let mut children = vec![left];
                    self.bump(&mut children);
                    let operand = self.unary()?;
                    children.push(self.binary(precedence + 1, operand)?);
                    left = Element::Node(Node {
                        kind: NodeKind::Binary,
                        children,
                    });
                }
                _ => return Ok(left),
            }
        }
    }

    fn unary(&mut self) -> Parsed {
        match self.kind(0) {
            TokenKind::Punct(
                Punct::Plus
                | Punct::Minus
                | Punct::PlusPlus
                | Punct::MinusMinus
                | Punct::Bang
                | Punct::Tilde,
            ) => {
                let mut children = Vec::new();
                self.bump(&mut children);
                children.push(self.unary()?);
                Ok(Element::Node(Node {
                    kind: NodeKind::Unary,
                    children,
                }))
            }
            TokenKind::Punct(Punct::LParen) => {
                match self.analyze_parens(0, 0, false, Parens::Other) {
                    Parens::Cast => self.cast(),
                    Parens::ExplicitLambda | Parens::ImplicitLambda | Parens::Other => {
                        self.postfix()
                    }
                }
            }
            _ => self.postfix(),
        }
    }

    fn analyze_parens(&self, at: usize, depth: isize, typed: bool, default: Parens) -> Parens {
        match self.kind(at) {
            TokenKind::Punct(Punct::Comma) => self.analyze_parens(at + 1, depth, true, default),
            TokenKind::Keyword(Keyword::Extends | Keyword::Super)
            | TokenKind::Punct(Punct::Dot | Punct::Amp) => {
                self.analyze_parens(at + 1, depth, typed, default)
            }
            TokenKind::Punct(Punct::Question) => match self.kind(at + 1) {
                TokenKind::Keyword(Keyword::Extends | Keyword::Super) => {
                    self.analyze_parens(at + 1, depth, true, default)
                }
                _ => self.analyze_parens(at + 1, depth, typed, default),
            },
            TokenKind::Keyword(
                Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Float
                | Keyword::Double
                | Keyword::Boolean
                | Keyword::Char
                | Keyword::Void,
            ) => match self.kind(at + 1) {
                TokenKind::Punct(Punct::RParen) => Parens::Cast,
                TokenKind::Identifier
                | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum) => {
                    Parens::ExplicitLambda
                }
                _ => self.analyze_parens(at + 1, depth, typed, default),
            },
            TokenKind::Punct(Punct::LParen) => match (at, self.kind(at + 1)) {
                (0, TokenKind::Punct(Punct::RParen)) => Parens::ExplicitLambda,
                (0, _) => self.analyze_parens(at + 1, depth, typed, default),
                _ => Parens::Other,
            },
            TokenKind::Punct(Punct::RParen) => match (typed, self.kind(at + 1)) {
                (true, _)
                | (
                    false,
                    TokenKind::Punct(Punct::Bang | Punct::Tilde | Punct::LParen)
                    | TokenKind::IntegerLiteral
                    | TokenKind::FloatingLiteral
                    | TokenKind::CharLiteral
                    | TokenKind::StringLiteral
                    | TokenKind::TextBlock
                    | TokenKind::True
                    | TokenKind::False
                    | TokenKind::Null
                    | TokenKind::Identifier
                    | TokenKind::Keyword(
                        Keyword::This
                        | Keyword::Super
                        | Keyword::New
                        | Keyword::Assert
                        | Keyword::Enum
                        | Keyword::Underscore
                        | Keyword::Switch
                        | Keyword::Byte
                        | Keyword::Short
                        | Keyword::Char
                        | Keyword::Int
                        | Keyword::Long
                        | Keyword::Float
                        | Keyword::Double
                        | Keyword::Boolean
                        | Keyword::Void,
                    ),
                ) => Parens::Cast,
                _ => default,
            },
            TokenKind::Identifier
            | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum) => {
                match (self.kind(at + 1), self.kind(at + 2), depth) {
                    (
                        TokenKind::Identifier
                        | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                        _,
                        _,
                    ) => Parens::ExplicitLambda,
                    (TokenKind::Punct(Punct::RParen), TokenKind::Punct(Punct::Arrow), _) => {
                        Parens::ImplicitLambda
                    }
                    (TokenKind::Punct(Punct::Comma), _, 0) => {
                        self.analyze_parens(at + 1, depth, false, Parens::ImplicitLambda)
                    }
                    _ => self.analyze_parens(at + 1, depth, false, default),
                }
            }
            TokenKind::Keyword(Keyword::Final) | TokenKind::Punct(Punct::Ellipsis) => {
                Parens::ExplicitLambda
            }
            TokenKind::Punct(Punct::At) => {
                self.analyze_parens(self.annotation_end(at + 1) + 1, depth, true, default)
            }
            TokenKind::Punct(Punct::LBracket) => match (self.kind(at + 1), self.kind(at + 2)) {
                (
                    TokenKind::Punct(Punct::RBracket),
                    TokenKind::Identifier
                    | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                ) => Parens::ExplicitLambda,
                (
                    TokenKind::Punct(Punct::RBracket),
                    TokenKind::Punct(Punct::RParen | Punct::Amp),
                ) => Parens::Cast,
                (TokenKind::Punct(Punct::RBracket), _) => {
                    self.analyze_parens(at + 2, depth, true, default)
                }
                _ => Parens::Other,
            },
            TokenKind::Punct(Punct::Lt) => self.analyze_parens(at + 1, depth + 1, typed, default),
            TokenKind::Punct(closer @ (Punct::Gt | Punct::GtGt | Punct::GtGtGt)) => {
                let closed = depth
                    - match closer {
                        Punct::GtGtGt => 3,
                        Punct::GtGt => 2,
                        _ => 1,
                    };
                match (
                    closed,
                    self.kind(at + 1),
                    self.kind(at + 2),
                    self.kind(at + 3),
                ) {
                    (0, TokenKind::Punct(Punct::RParen | Punct::Amp), _, _) => Parens::Cast,
                    (
                        0,
                        TokenKind::Identifier
                        | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                        TokenKind::Punct(Punct::Comma),
                        _,
                    )
                    | (
                        0,
                        TokenKind::Identifier
                        | TokenKind::Keyword(Keyword::Underscore | Keyword::Assert | Keyword::Enum),
                        TokenKind::Punct(Punct::RParen),
                        TokenKind::Punct(Punct::Arrow),
                    )
                    | (0, TokenKind::Punct(Punct::Ellipsis), _, _) => Parens::ExplicitLambda,
                    (0, _, _, _) => self.analyze_parens(at + 1, closed, true, default),
                    (..0, _, _, _) => Parens::Other,
                    _ => self.analyze_parens(at + 1, closed, typed, default),
                }
            }
            _ => default,
        }
    }

    pub(super) fn annotation_end(&self, at: usize) -> usize {
        match self.kind(at + 1) {
            TokenKind::Punct(Punct::Dot) => self.annotation_end(at + 2),
            TokenKind::Punct(Punct::LParen) => self
                .scan
                .closing
                .get(self.pos + at + 1)
                .copied()
                .flatten()
                .map_or(self.scan.significant.len() - self.pos, |close| {
                    close - self.pos
                }),
            _ => at,
        }
    }

    fn cast(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.bump(&mut children);
        children.push(self.take(TYPE_OR_VOID, Construct::TypeOrVoid)?);
        while self.kind(0) == TokenKind::Punct(Punct::Amp) {
            self.bump(&mut children);
            children.push(self.take(TYPE_OR_VOID, Construct::TypeOrVoid)?);
        }
        self.expect(Expected::RParen, &mut children)?;
        let operand = match self.lambda_start() {
            LambdaStart::Lambda(lambda) => self.lambda(lambda)?,
            LambdaStart::Other => self.unary()?,
        };
        children.push(operand);
        Ok(Element::Node(Node {
            kind: NodeKind::Cast,
            children,
        }))
    }

    pub(super) fn expression_in_statement(&mut self) -> Parsed {
        match self.kind(0) == TokenKind::Identifier {
            true => match self.head_select(1) {
                HeadSelect::Annotated => {
                    let mut children = Vec::new();
                    self.name(&mut children)?;
                    let head = self.annotated_head(children)?;
                    let operand = self.selectors(head, Chain::Qualident)?;
                    let operand = self.increments(operand)?;
                    let left = self.binary(1, operand)?;
                    let condition = self.conditional_rest(left)?;
                    self.assignment_rest(condition)
                }
                HeadSelect::Plain => self.expression(),
            },
            false => self.expression(),
        }
    }

    fn head_select(&self, at: usize) -> HeadSelect {
        match (
            self.kind(at) == TokenKind::Punct(Punct::Dot),
            self.kind(at + 1) == TokenKind::Punct(Punct::At),
            self.kind(at + 1) == TokenKind::Identifier,
        ) {
            (true, true, _) => HeadSelect::Annotated,
            (true, false, true) => self.head_select(at + 2),
            (true, false, false) | (false, _, _) => HeadSelect::Plain,
        }
    }

    fn annotated_head(&mut self, mut children: Vec<Element>) -> Parsed {
        match self.head_select(0) {
            HeadSelect::Annotated => {
                self.bump(&mut children);
                children.extend(self.annotations()?);
                self.name(&mut children)?;
                self.annotated_head(children)
            }
            HeadSelect::Plain => Ok(Element::Node(Node {
                kind: NodeKind::ClassType,
                children,
            })),
        }
    }

    fn postfix(&mut self) -> Parsed {
        let operand = self.primary()?;
        self.increments(operand)
    }

    fn increments(&mut self, mut operand: Element) -> Parsed {
        while let TokenKind::Punct(Punct::PlusPlus | Punct::MinusMinus) = self.kind(0) {
            let mut children = vec![operand];
            self.bump(&mut children);
            operand = Element::Node(Node {
                kind: NodeKind::Postfix,
                children,
            });
        }
        Ok(operand)
    }

    pub(super) fn arguments(&mut self) -> Parsed {
        let mut children = Vec::new();
        self.expect(Expected::LParen, &mut children)?;
        match self.kind(0) {
            TokenKind::Punct(Punct::RParen) => {}
            _ => loop {
                children.push(self.expression()?);
                match self.kind(0) {
                    TokenKind::Punct(Punct::Comma) => self.bump(&mut children),
                    _ => break,
                }
            },
        }
        self.expect(Expected::RParen, &mut children)?;
        Ok(Element::Node(Node {
            kind: NodeKind::Arguments,
            children,
        }))
    }

    fn primary(&mut self) -> Parsed {
        let mut children = Vec::new();
        let base = match self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)? {
            Some(arguments) => {
                children.push(arguments);
                match self.kind(0) {
                    TokenKind::Keyword(Keyword::This | Keyword::Super) => self.bump(&mut children),
                    _ => return self.fail("illegal start of expression"),
                }
                children.push(self.arguments()?);
                Element::Node(Node {
                    kind: NodeKind::MethodCall,
                    children,
                })
            }
            None => match self.kind(0) {
                TokenKind::IntegerLiteral
                | TokenKind::FloatingLiteral
                | TokenKind::CharLiteral
                | TokenKind::StringLiteral
                | TokenKind::TextBlock
                | TokenKind::True
                | TokenKind::False
                | TokenKind::Null => {
                    self.bump(&mut children);
                    Element::Node(Node {
                        kind: NodeKind::Literal,
                        children,
                    })
                }
                TokenKind::Punct(Punct::LParen) => {
                    self.bump(&mut children);
                    children.push(self.expression()?);
                    self.expect(Expected::RParen, &mut children)?;
                    Element::Node(Node {
                        kind: NodeKind::Parenthesized,
                        children,
                    })
                }
                TokenKind::Keyword(Keyword::This) => {
                    self.bump(&mut children);
                    Element::Node(Node {
                        kind: NodeKind::This,
                        children,
                    })
                }
                TokenKind::Keyword(Keyword::Super) => {
                    self.bump(&mut children);
                    Element::Node(Node {
                        kind: NodeKind::Super,
                        children,
                    })
                }
                TokenKind::Keyword(Keyword::New) => self.creator(Vec::new())?,
                TokenKind::Punct(Punct::At) => {
                    let first = self.fail("illegal start of expression");
                    let annotations = std::iter::from_fn(|| {
                        (self.kind(0) == TokenKind::Punct(Punct::At)).then(|| self.annotation())
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                    match self.unary()? {
                        Element::Node(Node {
                            kind: NodeKind::MethodReference,
                            children,
                        }) => Element::Node(Node {
                            kind: NodeKind::MethodReference,
                            children: Self::annotated_reference(&children, &annotations),
                        }),
                        Element::Node(Node {
                            kind: NodeKind::ClassLiteral,
                            ..
                        }) => {
                            return self.fail(CLASS_LITERAL_ANNOTATED);
                        }
                        Element::Node(Node {
                            kind: NodeKind::FieldAccess,
                            ..
                        }) => return self.fail("illegal start of expression"),
                        Element::Token(_)
                        | Element::Node(Node {
                            kind:
                                NodeKind::CompilationUnit
                                | NodeKind::PackageDecl
                                | NodeKind::ImportDecl
                                | NodeKind::ModuleDecl
                                | NodeKind::ModuleDirective
                                | NodeKind::QualifiedName
                                | NodeKind::Modifiers
                                | NodeKind::Annotation
                                | NodeKind::AnnotationArguments
                                | NodeKind::ElementValuePair
                                | NodeKind::ElementValueArray
                                | NodeKind::ClassDecl
                                | NodeKind::InterfaceDecl
                                | NodeKind::EnumDecl
                                | NodeKind::RecordDecl
                                | NodeKind::AnnotationTypeDecl
                                | NodeKind::TypeParameters
                                | NodeKind::TypeParameter
                                | NodeKind::TypeBound
                                | NodeKind::ExtendsClause
                                | NodeKind::ImplementsClause
                                | NodeKind::PermitsClause
                                | NodeKind::ClassBody
                                | NodeKind::EnumBody
                                | NodeKind::EnumConstant
                                | NodeKind::RecordHeader
                                | NodeKind::RecordComponent
                                | NodeKind::FieldDecl
                                | NodeKind::VariableDeclarator
                                | NodeKind::MethodDecl
                                | NodeKind::ConstructorDecl
                                | NodeKind::CompactConstructorDecl
                                | NodeKind::FormalParameters
                                | NodeKind::FormalParameter
                                | NodeKind::ReceiverParameter
                                | NodeKind::ThrowsClause
                                | NodeKind::DefaultValue
                                | NodeKind::Initializer
                                | NodeKind::EmptyDecl
                                | NodeKind::PrimitiveType
                                | NodeKind::ClassType
                                | NodeKind::ArrayType
                                | NodeKind::Dimension
                                | NodeKind::TypeArguments
                                | NodeKind::Wildcard
                                | NodeKind::VoidType
                                | NodeKind::Block
                                | NodeKind::LocalVariableDecl
                                | NodeKind::LocalClassDecl
                                | NodeKind::ExpressionStmt
                                | NodeKind::IfStmt
                                | NodeKind::WhileStmt
                                | NodeKind::DoStmt
                                | NodeKind::ForStmt
                                | NodeKind::ForInit
                                | NodeKind::ForUpdate
                                | NodeKind::ForEachStmt
                                | NodeKind::TryStmt
                                | NodeKind::ResourceSpecification
                                | NodeKind::Resource
                                | NodeKind::CatchClause
                                | NodeKind::CatchType
                                | NodeKind::FinallyClause
                                | NodeKind::SwitchStmt
                                | NodeKind::SwitchBlock
                                | NodeKind::SwitchRule
                                | NodeKind::SwitchGroup
                                | NodeKind::SwitchLabel
                                | NodeKind::Guard
                                | NodeKind::ReturnStmt
                                | NodeKind::BreakStmt
                                | NodeKind::ContinueStmt
                                | NodeKind::ThrowStmt
                                | NodeKind::YieldStmt
                                | NodeKind::SynchronizedStmt
                                | NodeKind::LabeledStmt
                                | NodeKind::AssertStmt
                                | NodeKind::EmptyStmt
                                | NodeKind::Literal
                                | NodeKind::Name
                                | NodeKind::MethodCall
                                | NodeKind::Arguments
                                | NodeKind::NewClass
                                | NodeKind::NewArray
                                | NodeKind::ArrayInitializer
                                | NodeKind::ArrayAccess
                                | NodeKind::Unary
                                | NodeKind::Postfix
                                | NodeKind::Binary
                                | NodeKind::InstanceOf
                                | NodeKind::Conditional
                                | NodeKind::Assignment
                                | NodeKind::Lambda
                                | NodeKind::LambdaParameters
                                | NodeKind::Cast
                                | NodeKind::Parenthesized
                                | NodeKind::This
                                | NodeKind::Super
                                | NodeKind::SwitchExpr
                                | NodeKind::TypePattern
                                | NodeKind::RecordPattern
                                | NodeKind::MatchAllPattern,
                            ..
                        }) => return first,
                    }
                }
                TokenKind::Keyword(Keyword::Switch) => {
                    self.bump(&mut children);
                    self.expect(Expected::LParen, &mut children)?;
                    children.push(self.expression()?);
                    self.expect(Expected::RParen, &mut children)?;
                    children.push(self.switch_block(Self::expression_rule)?);
                    Element::Node(Node {
                        kind: NodeKind::SwitchExpr,
                        children,
                    })
                }
                TokenKind::Keyword(Keyword::Void) => match (self.kind(1), self.kind(2)) {
                    (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::Class)) => {
                        self.bump(&mut children);
                        Element::Node(Node {
                            kind: NodeKind::VoidType,
                            children,
                        })
                    }
                    (TokenKind::Punct(Punct::Dot), _) => {
                        self.bump(&mut children);
                        self.bump(&mut children);
                        return self.missing("class expected");
                    }
                    _ => return self.fail("illegal start of expression"),
                },
                TokenKind::Keyword(
                    Keyword::Boolean
                    | Keyword::Byte
                    | Keyword::Short
                    | Keyword::Int
                    | Keyword::Long
                    | Keyword::Char
                    | Keyword::Float
                    | Keyword::Double,
                ) => {
                    let ty = self.expression_type()?;
                    match (self.kind(0), self.kind(1)) {
                        (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::Class))
                        | (TokenKind::Punct(Punct::ColonColon), _) => ty,
                        (TokenKind::Punct(Punct::Dot), _) => {
                            self.bump(&mut children);
                            return self.missing("class expected");
                        }
                        _ => return self.fail("'.class' expected"),
                    }
                }
                TokenKind::Keyword(Keyword::Underscore) => {
                    return self.fail("underscore not allowed here");
                }
                TokenKind::Keyword(Keyword::Assert) => return self.fail(super::ASSERT_KEYWORD),
                TokenKind::Keyword(Keyword::Enum) => return self.fail(super::ENUM_KEYWORD),
                TokenKind::Identifier => {
                    let end = self.name_end(0);
                    let read = match (self.kind(end), self.kind(end + 1)) {
                        (TokenKind::Punct(Punct::Lt), _) => match self.member_ref(end, 0) {
                            MemberRef::Type(illegal) => NameRead::MemberRef(illegal),
                            MemberRef::Expression => NameRead::Name,
                        },
                        (TokenKind::Punct(Punct::Dot), TokenKind::Punct(Punct::At)) => {
                            NameRead::Name
                        }
                        (bracket, closing) => match self.probe(|p| {
                            p.read(UNCHECKED_TYPE)?;
                            Ok((p.kind(0), p.kind(1)))
                        }) {
                            Ok((TokenKind::Punct(Punct::ColonColon | Punct::At), _))
                            | Ok((
                                TokenKind::Punct(Punct::Dot),
                                TokenKind::Keyword(Keyword::Class),
                            )) => NameRead::ExpressionType,
                            _ => match (bracket, closing) {
                                (
                                    TokenKind::Punct(Punct::LBracket),
                                    TokenKind::Punct(Punct::RBracket),
                                ) => NameRead::ArrayType,
                                _ => NameRead::Name,
                            },
                        },
                    };
                    match read {
                        NameRead::MemberRef(illegal) => self.member_ref_type(illegal)?,
                        NameRead::ExpressionType => self.expression_type()?,
                        NameRead::ArrayType => {
                            self.read(UNCHECKED_TYPE)?;
                            return match self.kind(0) {
                                TokenKind::Punct(Punct::Dot) => {
                                    self.bump(&mut children);
                                    self.missing("class expected")
                                }
                                _ => self.fail("'.class' expected"),
                            };
                        }
                        NameRead::Name => {
                            self.bump(&mut children);
                            return self.selectors(
                                Element::Node(Node {
                                    kind: NodeKind::Name,
                                    children,
                                }),
                                Chain::Qualident,
                            );
                        }
                    }
                }
                _ => return self.fail("illegal start of expression"),
            },
        };
        self.selectors(base, Chain::Rest)
    }

    fn annotated_reference(reference: &[Element], annotations: &[Element]) -> Vec<Element> {
        match reference {
            [
                Element::Node(
                    ty @ Node {
                        kind: NodeKind::ClassType | NodeKind::PrimitiveType,
                        ..
                    },
                ),
                rest @ ..,
            ] => std::iter::once(Element::Node(Node {
                kind: ty.kind,
                children: annotations
                    .iter()
                    .chain(ty.children.iter())
                    .cloned()
                    .collect(),
            }))
            .chain(rest.iter().cloned())
            .collect(),
            [
                Element::Node(Node {
                    kind: NodeKind::ArrayType,
                    children,
                }),
                rest @ ..,
            ] => std::iter::once(Element::Node(Node {
                kind: NodeKind::ArrayType,
                children: Self::annotated_reference(children, annotations),
            }))
            .chain(rest.iter().cloned())
            .collect(),
            []
            | [Element::Token(_), ..]
            | [
                Element::Node(Node {
                    kind:
                        NodeKind::CompilationUnit
                        | NodeKind::PackageDecl
                        | NodeKind::ImportDecl
                        | NodeKind::ModuleDecl
                        | NodeKind::ModuleDirective
                        | NodeKind::QualifiedName
                        | NodeKind::Modifiers
                        | NodeKind::Annotation
                        | NodeKind::AnnotationArguments
                        | NodeKind::ElementValuePair
                        | NodeKind::ElementValueArray
                        | NodeKind::ClassDecl
                        | NodeKind::InterfaceDecl
                        | NodeKind::EnumDecl
                        | NodeKind::RecordDecl
                        | NodeKind::AnnotationTypeDecl
                        | NodeKind::TypeParameters
                        | NodeKind::TypeParameter
                        | NodeKind::TypeBound
                        | NodeKind::ExtendsClause
                        | NodeKind::ImplementsClause
                        | NodeKind::PermitsClause
                        | NodeKind::ClassBody
                        | NodeKind::EnumBody
                        | NodeKind::EnumConstant
                        | NodeKind::RecordHeader
                        | NodeKind::RecordComponent
                        | NodeKind::FieldDecl
                        | NodeKind::VariableDeclarator
                        | NodeKind::MethodDecl
                        | NodeKind::ConstructorDecl
                        | NodeKind::CompactConstructorDecl
                        | NodeKind::FormalParameters
                        | NodeKind::FormalParameter
                        | NodeKind::ReceiverParameter
                        | NodeKind::ThrowsClause
                        | NodeKind::DefaultValue
                        | NodeKind::Initializer
                        | NodeKind::EmptyDecl
                        | NodeKind::Dimension
                        | NodeKind::TypeArguments
                        | NodeKind::Wildcard
                        | NodeKind::VoidType
                        | NodeKind::Block
                        | NodeKind::LocalVariableDecl
                        | NodeKind::LocalClassDecl
                        | NodeKind::ExpressionStmt
                        | NodeKind::IfStmt
                        | NodeKind::WhileStmt
                        | NodeKind::DoStmt
                        | NodeKind::ForStmt
                        | NodeKind::ForInit
                        | NodeKind::ForUpdate
                        | NodeKind::ForEachStmt
                        | NodeKind::TryStmt
                        | NodeKind::ResourceSpecification
                        | NodeKind::Resource
                        | NodeKind::CatchClause
                        | NodeKind::CatchType
                        | NodeKind::FinallyClause
                        | NodeKind::SwitchStmt
                        | NodeKind::SwitchBlock
                        | NodeKind::SwitchRule
                        | NodeKind::SwitchGroup
                        | NodeKind::SwitchLabel
                        | NodeKind::Guard
                        | NodeKind::ReturnStmt
                        | NodeKind::BreakStmt
                        | NodeKind::ContinueStmt
                        | NodeKind::ThrowStmt
                        | NodeKind::YieldStmt
                        | NodeKind::SynchronizedStmt
                        | NodeKind::LabeledStmt
                        | NodeKind::AssertStmt
                        | NodeKind::EmptyStmt
                        | NodeKind::Literal
                        | NodeKind::Name
                        | NodeKind::FieldAccess
                        | NodeKind::MethodCall
                        | NodeKind::Arguments
                        | NodeKind::NewClass
                        | NodeKind::NewArray
                        | NodeKind::ArrayInitializer
                        | NodeKind::ArrayAccess
                        | NodeKind::Unary
                        | NodeKind::Postfix
                        | NodeKind::Binary
                        | NodeKind::InstanceOf
                        | NodeKind::Conditional
                        | NodeKind::Assignment
                        | NodeKind::Lambda
                        | NodeKind::LambdaParameters
                        | NodeKind::MethodReference
                        | NodeKind::Cast
                        | NodeKind::Parenthesized
                        | NodeKind::ClassLiteral
                        | NodeKind::This
                        | NodeKind::Super
                        | NodeKind::SwitchExpr
                        | NodeKind::TypePattern
                        | NodeKind::RecordPattern
                        | NodeKind::MatchAllPattern,
                    ..
                }),
                ..,
            ] => annotations
                .iter()
                .chain(reference.iter())
                .cloned()
                .collect(),
        }
    }

    fn name_end(&self, at: usize) -> usize {
        match (self.kind(at + 1), self.kind(at + 2)) {
            (
                TokenKind::Punct(Punct::Dot),
                TokenKind::Identifier | TokenKind::Keyword(Keyword::Underscore),
            ) => self.name_end(at + 2),
            _ => at + 1,
        }
    }

    fn member_ref(&self, at: usize, depth: isize) -> MemberRef {
        match self.kind(at) {
            TokenKind::Identifier
            | TokenKind::Keyword(
                Keyword::Underscore
                | Keyword::Extends
                | Keyword::Super
                | Keyword::Byte
                | Keyword::Short
                | Keyword::Int
                | Keyword::Long
                | Keyword::Float
                | Keyword::Double
                | Keyword::Boolean
                | Keyword::Char,
            )
            | TokenKind::Punct(
                Punct::Question
                | Punct::Dot
                | Punct::RBracket
                | Punct::LBracket
                | Punct::Comma
                | Punct::At,
            ) => self.member_ref(at + 1, depth),
            TokenKind::Punct(Punct::LParen) => match self.annotation_values_end(at, 0) {
                Some(close) => self.member_ref(close + 1, depth),
                None => MemberRef::Expression,
            },
            TokenKind::Punct(Punct::Lt) => self.member_ref(at + 1, depth + 1),
            TokenKind::Punct(Punct::Gt) => self.member_ref_close(at, depth - 1),
            TokenKind::Punct(Punct::GtGt) => self.member_ref_close(at, depth - 2),
            TokenKind::Punct(Punct::GtGtGt) => self.member_ref_close(at, depth - 3),
            _ => MemberRef::Expression,
        }
    }

    fn member_ref_close(&self, at: usize, depth: isize) -> MemberRef {
        match (depth, self.kind(at + 1)) {
            (0, TokenKind::Punct(Punct::Dot)) => MemberRef::Type("illegal start of type"),
            (0, TokenKind::Punct(Punct::LBracket | Punct::ColonColon)) => {
                MemberRef::Type("illegal start of expression")
            }
            (0, _) => MemberRef::Expression,
            _ => self.member_ref(at + 1, depth),
        }
    }

    fn annotation_values_end(&self, at: usize, nesting: usize) -> Option<usize> {
        match (self.kind(at), nesting) {
            (TokenKind::Eof, _) => None,
            (TokenKind::Punct(Punct::LParen), _) => self.annotation_values_end(at + 1, nesting + 1),
            (TokenKind::Punct(Punct::RParen), 1) => Some(at),
            (TokenKind::Punct(Punct::RParen), _) => {
                self.annotation_values_end(at + 1, nesting.saturating_sub(1))
            }
            _ => self.annotation_values_end(at + 1, nesting),
        }
    }

    fn member_ref_type(&mut self, illegal: &str) -> Parsed {
        let mut children = Vec::new();
        self.name(&mut children)?;
        while self.kind(0) == TokenKind::Punct(Punct::Dot) {
            self.bump(&mut children);
            self.name(&mut children)?;
        }
        children.extend(self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?);
        while self.kind(0) == TokenKind::Punct(Punct::Dot) {
            self.bump(&mut children);
            self.name(&mut children)?;
            children.extend(self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?);
        }
        let class = Element::Node(Node {
            kind: NodeKind::ClassType,
            children,
        });
        let ty = match self.read(DIMENSIONS)? {
            dimensions if dimensions.is_empty() => class,
            dimensions => Element::Node(Node {
                kind: NodeKind::ArrayType,
                children: std::iter::once(class)
                    .chain(
                        dimensions
                            .into_iter()
                            .map(|dimension| self.weave(project(Construct::Dimension(dimension)))),
                    )
                    .collect(),
            }),
        };
        let bracket = self.probe(|p| {
            p.annotations()?;
            Ok(p.kind(0))
        })?;
        match (self.kind(0), bracket) {
            (TokenKind::Punct(Punct::ColonColon), _) => Ok(ty),
            (_, TokenKind::Punct(Punct::LBracket)) => {
                let mut ignored = self.annotations()?;
                self.bump(&mut ignored);
                self.missing("']' expected")
            }
            _ => self.fail(illegal),
        }
    }

    fn expression_type(&mut self) -> Parsed {
        let typed = self.read(UNCHECKED_TYPE)?;
        let annotation = typed
            .dimensions
            .iter()
            .find_map(|dimension| dimension.annotations.first())
            .map(|annotation| self.scan.tokens[annotation.start]);
        let ty = self.weave(project(Construct::Type(typed)));
        self.probe(|p| {
            while p.kind(0) == TokenKind::Punct(Punct::At) {
                p.annotation()?;
            }
            Ok(())
        })?;
        match (self.kind(0), self.kind(1), annotation) {
            (TokenKind::Punct(Punct::At), _, _) => self.fail("illegal start of expression"),
            (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::Class), Some(at)) => {
                Err(ParseError {
                    offset: at.start,
                    message: CLASS_LITERAL_ANNOTATED.to_owned(),
                })
            }
            _ => Ok(ty),
        }
    }

    fn creator(&mut self, mut children: Vec<Element>) -> Parsed {
        self.bump(&mut children);
        let arguments = self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?;
        let start = self.probe(|p| {
            p.annotations()?;
            Ok(p.kind(0))
        })?;
        let created = match (start, &arguments) {
            (
                TokenKind::Keyword(
                    Keyword::Boolean
                    | Keyword::Byte
                    | Keyword::Short
                    | Keyword::Int
                    | Keyword::Long
                    | Keyword::Char
                    | Keyword::Float
                    | Keyword::Double,
                ),
                Some(_),
            ) => {
                self.annotations()?;
                return self.missing("<identifier> expected");
            }
            _ => self.take(CREATED_TYPE, Construct::CreatedType)?,
        };
        let array = matches!(&created, Element::Node(node) if node.kind == NodeKind::ArrayType);
        children.extend(arguments);
        children.push(created);
        match (self.kind(0), array) {
            (TokenKind::Punct(Punct::LBracket | Punct::At), _) => {
                loop {
                    let sized = self.probe(|p| {
                        while p.kind(0) == TokenKind::Punct(Punct::At) {
                            p.annotation()?;
                        }
                        Ok((p.kind(0), p.kind(1)))
                    });
                    match sized {
                        Ok((TokenKind::Punct(Punct::LBracket), next))
                            if next != TokenKind::Punct(Punct::RBracket) => {}
                        _ => break,
                    }
                    let mut dimension = Vec::new();
                    while self.kind(0) == TokenKind::Punct(Punct::At) {
                        dimension.push(self.annotation()?);
                    }
                    self.bump(&mut dimension);
                    dimension.push(self.expression()?);
                    self.expect(Expected::RBracket, &mut dimension)?;
                    children.push(Element::Node(Node {
                        kind: NodeKind::Dimension,
                        children: dimension,
                    }));
                }
                self.dimensions(&mut children)?;
                Ok(Element::Node(Node {
                    kind: NodeKind::NewArray,
                    children,
                }))
            }
            (TokenKind::Punct(Punct::LBrace), true) => {
                children.push(self.array_initializer()?);
                Ok(Element::Node(Node {
                    kind: NodeKind::NewArray,
                    children,
                }))
            }
            _ => {
                children.push(self.arguments()?);
                if self.kind(0) == TokenKind::Punct(Punct::LBrace) {
                    children.push(self.class_body(TypeContext::Other)?);
                }
                Ok(Element::Node(Node {
                    kind: NodeKind::NewClass,
                    children,
                }))
            }
        }
    }

    fn selectors(&mut self, base: Element, chain: Chain) -> Parsed {
        let callable = matches!(&base, Element::Node(node) if matches!(node.kind, NodeKind::Name | NodeKind::This | NodeKind::Super));
        let next = match (self.kind(0), self.kind(1), callable) {
            (TokenKind::Punct(Punct::LParen), _, true) => {
                let mut children = vec![base];
                children.push(self.arguments()?);
                Element::Node(Node {
                    kind: NodeKind::MethodCall,
                    children,
                })
            }
            (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::New), _) => {
                let mut children = vec![base];
                self.bump(&mut children);
                self.creator(children)?
            }
            (TokenKind::Punct(Punct::Dot), TokenKind::Keyword(Keyword::Class), _) => {
                let mut children = vec![base];
                self.bump(&mut children);
                self.bump(&mut children);
                Element::Node(Node {
                    kind: NodeKind::ClassLiteral,
                    children,
                })
            }
            (
                TokenKind::Punct(Punct::Dot),
                TokenKind::Keyword(Keyword::This | Keyword::Super),
                _,
            ) => {
                let mut children = vec![base];
                self.bump(&mut children);
                let kind = match self.kind(0) {
                    TokenKind::Keyword(Keyword::This) => NodeKind::This,
                    _ => NodeKind::Super,
                };
                self.bump(&mut children);
                Element::Node(Node { kind, children })
            }
            (TokenKind::Punct(Punct::Dot), _, _) => {
                let mut children = vec![base];
                self.bump(&mut children);
                let arguments = self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?;
                let saved = arguments.as_ref().map(|_| chain);
                match (saved, self.kind(0), self.kind(1)) {
                    (
                        Some(Chain::Qualident),
                        TokenKind::Keyword(Keyword::This | Keyword::New | Keyword::Class),
                        _,
                    )
                    | (Some(Chain::Rest), TokenKind::Keyword(Keyword::New), _) => {
                        return self.fail("illegal start of expression");
                    }
                    (Some(Chain::Qualident), TokenKind::Keyword(Keyword::Super), next)
                        if next != TokenKind::Punct(Punct::LParen) =>
                    {
                        self.bump(&mut children);
                        return self.fail("'(' expected");
                    }
                    _ => {}
                }
                children.extend(arguments);
                match (saved, self.kind(0)) {
                    (Some(_), TokenKind::Keyword(Keyword::Super)) => self.bump(&mut children),
                    _ => self.name(&mut children)?,
                }
                match (self.kind(0), self.kind(1), saved) {
                    (TokenKind::Punct(Punct::LParen), _, _) => {
                        children.push(self.arguments()?);
                        Element::Node(Node {
                            kind: NodeKind::MethodCall,
                            children,
                        })
                    }
                    (_, _, Some(Chain::Rest)) => return self.fail("'(' expected"),
                    (
                        TokenKind::Punct(Punct::Dot),
                        TokenKind::Identifier,
                        Some(Chain::Qualident),
                    ) => {
                        self.bump(&mut children);
                        return self.fail("illegal start of expression");
                    }
                    (TokenKind::Punct(Punct::Dot), _, _) | (_, _, None) => {
                        return self.selectors(
                            Element::Node(Node {
                                kind: NodeKind::FieldAccess,
                                children,
                            }),
                            chain,
                        );
                    }
                    (TokenKind::Punct(Punct::LBracket), _, Some(Chain::Qualident)) => {
                        self.bump(&mut children);
                        children.push(self.expression()?);
                        self.expect(Expected::RBracket, &mut children)?;
                        return self.fail("illegal start of expression");
                    }
                    (_, _, Some(Chain::Qualident)) => {
                        return self.fail("illegal start of expression");
                    }
                }
            }
            (TokenKind::Punct(Punct::LBracket), _, _) => {
                let mut children = vec![base];
                self.bump(&mut children);
                children.push(self.expression()?);
                self.expect(Expected::RBracket, &mut children)?;
                Element::Node(Node {
                    kind: NodeKind::ArrayAccess,
                    children,
                })
            }
            (TokenKind::Punct(Punct::ColonColon), _, _) => {
                let mut children = vec![base];
                self.bump(&mut children);
                children.extend(self.take_if(TYPE_ARGUMENTS, Construct::TypeArguments)?);
                match self.kind(0) {
                    TokenKind::Keyword(Keyword::New) => self.bump(&mut children),
                    _ => self.name(&mut children)?,
                }
                Element::Node(Node {
                    kind: NodeKind::MethodReference,
                    children,
                })
            }
            _ => return Ok(base),
        };
        self.selectors(next, Chain::Rest)
    }
}

#[derive(Clone, Copy)]
enum Chain {
    Qualident,
    Rest,
}

enum NameRead {
    MemberRef(&'static str),
    ExpressionType,
    ArrayType,
    Name,
}

enum HeadSelect {
    Annotated,
    Plain,
}

enum MemberRef {
    Type(&'static str),
    Expression,
}

enum LambdaStart {
    Lambda(Lambda),
    Other,
}

enum Lambda {
    Explicit,
    Implicit,
    Single,
}

#[derive(PartialEq)]
enum LambdaParameter {
    Var,
    Explicit,
    Implicit,
}

enum Parameter {
    Kind(LambdaParameter),
    VarArray(usize),
}

enum Parameters {
    Empty,
    Uniform(LambdaParameter),
    Mixed,
    VarArray(usize),
}

enum Declared {
    Var(Arrayed),
    Explicit,
}

enum Named {
    Yes,
    No,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Parens {
    Cast,
    ExplicitLambda,
    ImplicitLambda,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Scanned;

    #[test]
    fn when_analyze_parens_with_each_token_it_decides_on_then_returns_javac_s_result() {
        let cases = [
            ("(a,) - 1", Parens::Cast),
            ("(a.B) c", Parens::Cast),
            ("(a & b) c", Parens::Cast),
            ("(A<? extends B>) - 1", Parens::Cast),
            ("(A<? super B>) - 1", Parens::Cast),
            ("(? extends) + 1", Parens::Cast),
            ("(? super) - 1", Parens::Cast),
            ("(a ? extends) + 1", Parens::Cast),
            ("(?) + 1", Parens::Other),
            ("(A<?>) - 1", Parens::Cast),
            ("(byte) - 1", Parens::Cast),
            ("(short) - 1", Parens::Cast),
            ("(int) - 1", Parens::Cast),
            ("(long) - 1", Parens::Cast),
            ("(float) - 1", Parens::Cast),
            ("(double) - 1", Parens::Cast),
            ("(boolean) - 1", Parens::Cast),
            ("(char) - 1", Parens::Cast),
            ("(void) - 1", Parens::Cast),
            ("(int[]) - 1", Parens::Cast),
            ("(f(a) b) c", Parens::Other),
            ("(@A) - 1", Parens::Cast),
            ("(a) !b", Parens::Cast),
            ("(a) ~b", Parens::Cast),
            ("(a) (b)", Parens::Cast),
            ("(a) 1", Parens::Cast),
            ("(a) 1.0", Parens::Cast),
            ("(a) 'b'", Parens::Cast),
            ("(a) \"b\"", Parens::Cast),
            ("(a) \"\"\"\nb\"\"\"", Parens::Cast),
            ("(a) true", Parens::Cast),
            ("(a) false", Parens::Cast),
            ("(a) null", Parens::Cast),
            ("(a) b", Parens::Cast),
            ("(a) this", Parens::Cast),
            ("(a) super", Parens::Cast),
            ("(a) new B()", Parens::Cast),
            ("(a) assert", Parens::Cast),
            ("(a) enum", Parens::Cast),
            ("(a) _", Parens::Cast),
            ("(a) switch", Parens::Cast),
            ("(a) byte", Parens::Cast),
            ("(a) short", Parens::Cast),
            ("(a) char", Parens::Cast),
            ("(a) int", Parens::Cast),
            ("(a) long", Parens::Cast),
            ("(a) float", Parens::Cast),
            ("(a) double", Parens::Cast),
            ("(a) boolean", Parens::Cast),
            ("(a) void", Parens::Cast),
            ("(a) + b", Parens::Other),
            ("(a) - b", Parens::Other),
            ("(a<b> c) - 1", Parens::Other),
            ("(@A B) - y", Parens::Other),
            ("(@a.B(1)) - 1", Parens::Cast),
            ("(@A(", Parens::Other),
            ("(a[]) - 1", Parens::Cast),
            ("(a[] & B) - 1", Parens::Cast),
            ("(a[]?) - 1", Parens::Cast),
            ("(a[) c", Parens::Other),
            ("(A<B>) - 1", Parens::Cast),
            ("(A<B> & C) - 1", Parens::Cast),
            ("(A<B>?) - 1", Parens::Cast),
            ("(A<B<C>>) - 1", Parens::Cast),
            ("(A<B<C<D>>>) - 1", Parens::Cast),
            ("(a > b) c", Parens::Other),
            ("(A<B<C>, D>) - 1", Parens::Cast),
            ("(a + b) c", Parens::Other),
            ("(int a) -> b", Parens::ExplicitLambda),
            ("() -> b", Parens::ExplicitLambda),
            ("(a b) -> c", Parens::ExplicitLambda),
            ("(a) -> b", Parens::ImplicitLambda),
            ("(a, 1) -> b", Parens::ImplicitLambda),
            ("(a, b) -> c", Parens::ImplicitLambda),
            ("(final a) -> b", Parens::ExplicitLambda),
            ("(a... b) -> c", Parens::ExplicitLambda),
            ("(a[] b) -> c", Parens::ExplicitLambda),
            ("(A<B> c, d) -> e", Parens::ExplicitLambda),
            ("(A<B> c) -> d", Parens::ExplicitLambda),
            ("(A<B>... c) -> d", Parens::ExplicitLambda),
            ("(a, 1", Parens::ImplicitLambda),
        ];
        for (source, expected) in cases {
            let (scanned, _) = Scanned::new(source).expect(source);
            let parser = Parser::from(&scanned);

            let result = parser.analyze_parens(0, 0, false, Parens::Other);

            assert_eq!(result, expected, "{source}");
        }
    }
}
