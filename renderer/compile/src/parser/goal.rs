//! What is still to be read: the goals of the parser's stack.

use super::expression::{Arguments, Infix};
use renderer_content::code::Math;
use renderer_content::store::Name;
use renderer_content::tree::{Declared, Logical, PropertyKind, ScopeKind, Unary};

/// Where a statement stands, which decides whether it may be a declaration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    List,
    /// Behind a label in a list.
    Label,
    /// Of an `if`, which Annex B.3.3 lets be a function.
    If,
    Single,
}

/// What a function's or a class's text is a part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Expression,
    Declaration(Place),
    /// `export default`.
    Default,
}

/// What ends a list of statements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    Brace,
    Source,
    Case,
}

/// `at` is where the thing began in the source, `start` how many nodes were read before it.
#[derive(Clone, Copy, Debug)]
pub enum Goal {
    Directives {
        start: u32,
        ends: Ends,
    },
    AfterDirective {
        at: u32,
        strict: bool,
    },
    Statements {
        start: u32,
        ends: Ends,
    },
    Statement(Place),
    AfterLet {
        at: u32,
        place: Place,
    },
    /// Behind a `using` that began a statement or, without a place, the head of a `for`.
    AfterUsing {
        at: u32,
        place: Option<Place>,
    },
    AfterAwait {
        at: u32,
        place: Option<Place>,
    },
    /// Behind `await using`, whose second word stands at `using`.
    AfterAwaitUsing {
        at: u32,
        using: u32,
        place: Option<Place>,
    },
    /// Behind `for (using of`.
    ForAfterUsingOf {
        at: u32,
        of: u32,
    },
    /// A statement's first word that may be a label.
    AfterWord {
        name: Name,
        at: u32,
        place: Place,
    },
    ExpressionEnds,
    /// `{`, the statements up to `}`, and their `Block`.
    Block(ScopeKind),
    MakeBlock {
        scope: u32,
    },
    CloseScope,
    Semicolon,
    /// The one behind a `do`, which needs no line's end to be left out.
    SemicolonAfterDo,
    Expect(u32),
    Else,
    /// One declared function in an `if`, as a block of its own.
    FunctionBlock {
        scope: u32,
    },
    Declaration {
        start: u32,
        declared: Declared,
        no_in: bool,
    },
    Declarator {
        declared: Declared,
        no_in: bool,
    },
    DeclarationNext {
        start: u32,
        declared: Declared,
        no_in: bool,
    },
    ForOpen,
    ForHead,
    ForAfterLet {
        at: u32,
    },
    ForAfterAsync {
        at: u32,
    },
    ForAfterBinding,
    ForAfterInitializer,
    ForAfterExpression,
    ForObject,
    ForTest,
    ForUpdate,
    ForBody,
    ForEnd,
    DoTest {
        at: u32,
        jump: u32,
    },
    EndLoop,
    SwitchOpen {
        at: u32,
    },
    SwitchCase {
        start: u32,
        scope: u32,
        default: bool,
    },
    AfterReturn {
        at: u32,
    },
    AfterThrow {
        at: u32,
    },
    /// Behind `break` or, `again`, `continue`.
    AfterJump {
        at: u32,
        again: bool,
    },
    EndLabel,
    Handler {
        at: u32,
    },
    CatchOpen {
        at: u32,
    },
    CatchParameter {
        at: u32,
    },
    CatchEnd {
        scope: u32,
        at: u32,
    },
    Finalizer {
        at: u32,
    },
    WithOpen {
        at: u32,
    },
    WithEnd {
        scope: u32,
        at: u32,
    },

    Expression {
        no_in: bool,
    },
    CommaTail {
        start: u32,
        no_in: bool,
    },
    Assignment {
        no_in: bool,
    },
    AfterName {
        name: Name,
        at: u32,
        no_in: bool,
    },
    AfterAsync {
        at: u32,
        no_in: bool,
        place: Option<Place>,
    },
    AsyncArrow {
        name: Name,
        at: u32,
        no_in: bool,
    },
    AfterYield {
        at: u32,
        no_in: bool,
    },
    /// What may follow an operand, up to the end of the AssignmentExpression.
    Tail {
        no_in: bool,
    },
    AssignmentTail {
        no_in: bool,
    },
    AssignNow {
        no_in: bool,
    },
    /// A UnaryExpression, which operators binding tighter than `above` may follow.
    Unary {
        above: u8,
        no_in: bool,
    },
    /// The `in` that has to follow a private name.
    PrivateIn {
        no_in: bool,
    },
    /// A MemberExpression, or with `calls` a CallExpression.
    LeftHandSide {
        calls: bool,
    },
    Primary,
    AfterPrimaryAsync {
        at: u32,
    },
    AfterNew {
        at: u32,
    },
    AfterNewDot {
        at: u32,
    },
    NewArguments {
        at: u32,
    },
    AfterSuper {
        at: u32,
    },
    /// Behind an `import` that began a statement in `place`, or that stands in an expression.
    AfterImport {
        at: u32,
        place: Option<Place>,
    },
    ImportMeta {
        at: u32,
    },
    ImportSpecifierCall {
        at: u32,
    },
    ImportOptions {
        at: u32,
    },
    ImportOption {
        at: u32,
    },
    ImportEnds {
        at: u32,
    },
    /// The comma that may stand behind a list's last item.
    LastComma,
    Postfix {
        calls: bool,
        chain: bool,
    },
    AfterDot {
        calls: bool,
        chain: bool,
    },
    AfterOptional,
    PostfixUpdate,
    Infix {
        above: u8,
        no_in: bool,
    },
    Argument {
        start: u32,
        arguments: Arguments,
    },
    ArgumentNext,
    Element {
        start: u32,
        at: u32,
    },
    ElementNext,
    Paren,
    ParenNext,
    AfterParen,
    TemplateNext {
        start: u32,
        tagged: bool,
    },
    TemplatePiece {
        start: u32,
        tagged: bool,
    },
    RegexpLiteral,
    RegexpCheck,
    Make {
        make: Make,
        at: u32,
    },

    FunctionStar {
        from: u32,
        is_async: bool,
        part: Part,
    },
    FunctionName {
        from: u32,
        is_async: bool,
        generator: bool,
        part: Part,
    },
    Parameter {
        start: u32,
    },
    ParameterNext,
    ParametersEnd {
        start: u32,
    },
    BodyOpen,
    ArrowBody {
        no_in: bool,
    },
    ArrowBodyOpen {
        no_in: bool,
    },
    EndFunction,
    FunctionDeclared {
        part: Part,
    },

    BindingTarget(Declared),
    /// The initializer an element of a pattern or a parameter may have.
    BindingInitializer,
    BindingItem {
        start: u32,
        at: u32,
        declared: Declared,
    },
    BindingItemNext,
    BindingProperty {
        start: u32,
        at: u32,
        declared: Declared,
    },
    BindingPropertyNext,
    BindingAfterKey {
        name: Name,
        at: u32,
        declared: Declared,
    },
    BindingColon(Declared),
    BindingRestName(Declared),
    BindingRestEnds(u32),
    Convert,

    Property,
    PropertyNext,
    MemberModifier,
    MemberAfterModifier {
        name: Name,
        at: u32,
    },
    MemberKey,
    MemberTail,
    MemberValue,
    MemberShorthand,
    MethodDone,
    ClassName {
        from: u32,
        part: Part,
    },
    ClassHeritage,
    ClassBody,
    ClassElement,
    FieldDone {
        scope: u32,
    },
    StaticBlockDone {
        scope: u32,
    },
    ClassPrivates,
    ClassDone,

    ImportAfterDefault,
    ImportClause,
    ImportNamespace,
    ImportSpecifier,
    ImportAfterName {
        name: Name,
        at: u32,
        is_text: bool,
    },
    ImportBinding {
        name: Name,
    },
    ImportNamespaceName,
    ImportSpecifierNext,
    FromClause,
    ModuleText,
    Attributes,
    AttributesOpen,
    Attribute,
    AttributeColon {
        key: Name,
    },
    AttributeValue {
        key: Name,
    },
    AttributeNext,
    ClauseEnds,
    AfterExport,
    ExportStar,
    ExportStarName,
    ExportSpecifier,
    ExportAfterName {
        name: Name,
        at: u32,
    },
    ExportName {
        name: Name,
    },
    ExportSpecifierNext,
    ExportAfterSpecifiers,
    ExportDefault,
    ExportDefaultAsync {
        at: u32,
    },
    ExportValue {
        at: u32,
    },
    /// Exports the names the declaration read last has.
    ExportDeclared,

    CheckExports {
        next: u32,
    },
    Finish,
}

/// A node made of those read last.
#[derive(Clone, Copy, Debug)]
pub enum Make {
    Unary(Unary),
    Update { by: i8 },
    Infix(Infix),
    Assign,
    Compound(Math),
    LogicalAssign(Logical),
    Conditional,
    Index,
    Spread,
    Rest,
    Computed,
    Default,
    Property(PropertyKind),
    Declare,
    Using { is_await: bool },
    If,
    While { jump: u32 },
    DoWhile { jump: u32 },
    Switch { jump: u32 },
    Case,
    Return,
    Throw,
    Yield,
    YieldAll,
    Await,
    Try,
}
