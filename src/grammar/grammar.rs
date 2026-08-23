use super::*;

// TODO Check that all things that need a position field have it.
// That's all the things that have keywords or symbols outside of that
// can be accounted for by the positions of their fields. This may
// include commas etc, but not semicolons because they're everywhere.

/// A list of 0 or more elements.
type Any<T> = Option<VecDeque<T>>;

/// A list of 1 or more elements.
type Some<T> = VecDeque<T>;

/// A user error wrapper.
pub(super) type ParsedWithError<T> = Result<T, CeaseError>;

/// Describes the set of tokens of a Cease file ordered and structured according
/// to the Cease grammar.
pub enum Cease {
    /// The content of any `.stop` file except `package.stop`.
    /// Contains the code.
    Program {
        documentation: Option<String>,
        program: Program,
    },

    /// The content of the `package.stop` file.
    ///
    /// ```
    /// === Package documentation ===
    /// package random/package/name;
    ///
    /// fn exportedFunction;
    /// pkg type packageLevelType;
    /// ```
    Package {
        declaration: PackageManifest,
        exports: Vec<ExportedSymbol>,
    },
}

/// Access to a package symbol: `core:>io:>File` or just `str`.
#[derive(Debug, PartialEq, Eq)]
pub enum PackageLiteral {
    SelfKeyword,
    Symbol {
        /// List of packages where the literal lives. `core:>io:>File`
        /// would have `core` and `io` here.
        packages: Any<Token>,
        /// The name of the literal. `core:>io:>File` would have name
        /// `File`.
        package_symbol: Token,
    },
}

/// Name of a package declared in `package.stop`. E.g. in `package
/// fancy/name;`, it is `[fancy, name]`.
struct PackageName {
    position: Position,
    names: Some<Token>,
}

/// Type annotations such as `mut` or `may`.
#[derive(Debug, PartialEq, Eq)]
pub enum TypeAnnotation {
    /// Indicates that the variable can be resolved into a value of
    /// the given type.
    Into, // into / =

    /// Indicates that the variable can be resolved into a value of
    /// the given repeatedly and without end. The resolution is done
    /// via the same syntax as a function call (though the variable
    /// may not be a function).
    Function, // fun / >

    /// Indicates that the variable is either of the given type, or
    /// has the `void` value, which is built in.
    Maybe, // may / ?

    /// Indicates the variable is an iterator whose elements are of
    /// the given type, or can be cleanly converted into an iterator.
    Iterated, // itr / >>

    /// Indicates the variable is either of the given type, or has the
    /// builtin `error` type.
    Error, // err / !

    /// Indicates the variable holds the given type under a mutex
    /// lock, which must be unlocked to access it.
    Ark, // ark / ^

    /// Indicates the variable is a pointer to a value on the heap of
    /// the given type.
    Pointer, // ptr / ~

    /// Indicates the variable is a pointer to a value of the given
    /// type and the value can be edited.
    Mutable, // mut / *

    /// Indicates the variable is a pointer to a value of the given
    /// type. The value is read-only.
    Reference, // ref / &

    /// Indicates the variable is a list of elements of the given
    /// type, be it array, linked list, or any other implementation.
    List, // ...
}

/// Type hints such as `_` or `#`.
#[derive(Debug, PartialEq, Eq)]
pub enum TypeHint {
    None,
    Interface, // _
    Generic,   // #
    Enum,      // @
    PureType,  // %
}

/// A type constraint: `<#A>` or `<B, may str>`. Represents one of the
/// constraints, e.g. `B` or `may str`.
pub type Constraint = AnnotatedType;

/// A generic declaration: `[A: _io:>IoReader]`
#[derive(Debug, PartialEq, Eq)]
pub struct Generic {
    name: Token,
    type_: PackageLiteral,
    constraints: Any<Constraint>,
}

/// A type name with annotations and constraints. E.g. `may
/// LinkedList<string>`.
#[derive(Debug, PartialEq, Eq)]
pub struct AnnotatedType {
    annotations: Any<TypeAnnotation>,
    type_kind: ConstrainedType,
}

/// A type name with constraints. E.g. `LinkedList<string>` or a
/// closure signature (`/x: string\\ ~> bool`).
#[derive(Debug, PartialEq, Eq)]
pub enum ConstrainedType {
    /// `LinkedList<string>`
    NormalType {
        hint: TypeHint,
        name: PackageLiteral,
        constraints: Any<Constraint>,
    },

    /// `/x: string\\ ~> bool`
    ClosureSignature {
        arguments: Any<ClosureSignatureArgument>,
        returns: Any<ClosureReturn>,
    },
}

/// Argument of [`ConstrainedType::ClosureSignature`].
#[derive(Debug, PartialEq, Eq)]
pub struct ClosureSignatureArgument {
    name: Token,
    type_: AnnotatedType,
}

/// Return value of [`ConstrainedType::ClosureSignature`].
#[derive(Debug, PartialEq, Eq)]
pub enum ClosureReturn {
    Single(AnnotatedType),
    Long {
        name: Option<Token>,
        type_: AnnotatedType,
    },
}

/// Any struct instantiation like `<< one: 1, two >>`. Represents one such field.
#[derive(Debug, PartialEq, Eq)]
pub struct StructLiteral {
    /// Name of the field.
    name: Token,
    /// Value of the field. If `None`, then `name` is both the name of
    /// the field and a variable in the current scope.
    value: Option<Expression>,
}

/// The base element of an expression.
#[derive(Debug, PartialEq, Eq)]
pub struct Base {
    position: Position,
    kind: BaseKind,
}

#[derive(Debug, PartialEq, Eq)]
enum BaseKind {
    /// Name of variable, constant, function, type, ...
    Literal(Token),

    /// Builtin types and keywords.
    Builtin(Builtin),

    /// E.g. `((..<10))`
    Range(Range),

    /// E.g. `[[1, 2, 3]]`
    Array(Array),

    /// Denotes a variable which holds some procedure which is
    /// executed by the caller.
    ///
    /// Either `return <value>;` or a scope like
    ///
    /// ```
    /// {
    ///     say "Cheese";
    ///     return <value>;
    /// }
    /// ```
    Embedded(Embedded),

    /// Denotes a scope block `{...}` passed around as a closure with
    /// no parameters and no arguments. `Program = /\\ = fun void`
    Program(Scope),

    /// E.g. `(function $ << num: 10 >>)`
    Grouping(Box<Expression>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Range {
    start: Option<RangeBoundary>,
    kind: RangeKind,
    end: RangeBoundary,
}

#[derive(Debug, PartialEq, Eq)]
enum RangeBoundary {
    Number((u64, Position)),
    Value(Box<Expression>),
}

#[derive(Debug, PartialEq, Eq)]
enum RangeKind {
    Inclusive,
    Exclusive,
}

pub type Array = Any<Expression>;

#[derive(Debug, PartialEq, Eq)]
pub enum Builtin {
    Number(u64),    // any manner of numbers TODO Floats?
    String(String), // Either "..." or `...` where `...` is a string with formatting
    Char(char),     // '...'
    Boolean(bool),  // Sort of obvious, don't you think?
    Embedded,       // The word Embedded, not the {...} block (that's a Builtin).
    Program,        // The word Program, not the {...} block (that's a Builtin).
    Void,           // `void` is both a value and the type of that value.
    Error,          // `error` is a builtin type that every `err A` can resolve into.
    SelfType,       // `Self` as a type of the current payload.
    SelfValue,      // `self` as a reference to the current pipe's payload.
}

/// An embedded expression, which is evaluated by the caller.
///
/// Either `return ...;` or `{{ operations...; return ...;}}`
#[derive(Debug, PartialEq, Eq)]
pub struct Embedded {
    position: Position,
    operations: Any<Operation>,
    terminator: Option<FunctionTerminator>,
}

/// A series of operations surrounded by `{...}`. Used as a closure
/// with no arguments and no returns.
#[derive(Debug, PartialEq, Eq)]
pub struct Scope {
    position: Position,
    operation: Any<Operation>,
}

/// The declaration of a package name:
///
/// ```
/// === Package docs ===
/// package some/name;
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct PackageManifest {
    position: Position,
    documentation: Option<String>,
    package_name: ParsedWithError<Some<String>>,
}

/// A single exported item in the `package.stop` file. E.g. `fn
/// exportedFunction;`
#[derive(Debug, PartialEq, Eq)]
pub struct ExportedSymbol {
    position: Position,
    documentation: Option<String>,
    package_local: bool,
    kind: ParsedWithError<ExportedSymbolKind>,
}

/// Describes the kind of symbol exported in the `package.stop` file.
#[derive(Debug, PartialEq, Eq)]
pub enum ExportedSymbolKind {
    Type(String),      // type
    Interface(String), // interface
    Function(String),  // fn
    Property(String),  // prop
}

/// Content of a non-`package.stop` file.
#[derive(Debug, Eq)]
pub struct Program {
    /// Documentation of the file.
    documentation: Option<String>,

    /// Imported packages and symbols.
    imports: Any<Use>,

    /// Constants, variables, types, and functions defined in this
    /// file.
    content: Any<Statement>,
}

/// A single import statement. E.g. `use that/package *;`
#[derive(Debug, PartialEq, Eq)]
pub struct Use {
    position: Position,
    kind: ParsedWithError<UseKind>,
}

/// Describes how symbols (functions, types, etc) are imported.
#[derive(Debug, PartialEq, Eq)]
enum UseKind {
    /// `use package/name function Type;`
    Direct(DirectUse),

    /// `use strUtils = strings/utils;`
    Package(UseNamedPackage),

    /// `use string/utils join = joinString, split = splitString;`. If
    /// importing all symbols, use `*`. In that case, there will be no
    /// [`UseNamedPackageSymbol`]s.
    Symbol(Any<UseNamedPackageSymbol>),
}

/// Describes importing symbols from a package. E.g. `use package/name
/// function Type;`
#[derive(Debug, PartialEq, Eq)]
struct DirectUse {
    package: Some<Token>,
    symbols: Option<SymbolKind>,
}

/// Describes what kind of symbol is being imported from a package in a `use` statement.
#[derive(Debug, PartialEq, Eq)]
enum SymbolKind {
    All,
    Literal(Token),
    NamedLiterals(Some<UseNamedPackageSymbol>),
}

/// Describes importing a package and giving it a file-local name.
/// E.g. `use strUtils = strings/utils;`
#[derive(Debug, PartialEq, Eq)]
struct UseNamedPackage {
    assigned_name: Token,
    package: Some<Token>,
}

/// Describes importing a symbol from a package and optionally giving
/// that symbol a file-local name.
///
/// E.g. `use string/utils *;` or
/// `use string/utils join = joinString, split = splitString;`.
///
/// In these, `join = joinString` would be a `UseNamedPackageSymbol`.
#[derive(Debug, PartialEq, Eq)]
struct UseNamedPackageSymbol {
    position: Position,
    assigned_name: Token,
    imported_symbol: Token,
}

/// A statement is the top-level element of a program: functions,
/// constant declarations, interfaces, etc.
#[derive(Debug, PartialEq, Eq)]
struct Statement {
    position: Position,
    documentation: Option<String>,
    generics: Any<Generic>,
    privacy: PrivacyScope, // ø / pub / pkg
    kind: StatementKind,
}

/// Describes whether the [`Statement`] is file-local, package-local,
/// or exported.
#[derive(Debug, PartialEq, Eq)]
enum PrivacyScope {
    File,
    Package,
    Public,
}

#[derive(Debug, PartialEq, Eq)]
enum StatementKind {
    /// `type Error io:>Error`
    Type(TypeDef),

    /// `struct X { ... }`
    Struct(Struct),

    /// `enum X {...}`
    Enum(Enum),

    /// `interface X<Y> {...}`
    Interface(Interface),

    /// `const X = Y;`
    Assignment(FileAssignment),

    /// ```
    /// impl InterfaceX
    /// StructY | pipe :: arg: bool -> bool ::
    ///     ...
    /// ```
    ///
    /// And all the subsets, so just a pipe, and just a function.
    Implementation(Implementation),
}

/// A definition of a simple type or a type alias.
#[derive(Debug, PartialEq, Eq)]
pub struct TypeDef {
    position: Position,
    kind: TypeDefKind,
    name: Token,
    new_constraints: Any<Constraint>,
    old_type: AnnotatedType,
}

#[derive(Debug, PartialEq, Eq)]
enum TypeDefKind {
    Property, // property
    Type,     // type
    Alias,    // alias
}

/// A definition of a structure.
#[derive(Debug, PartialEq, Eq)]
pub struct Struct {
    position: Position,
    name: Token,
    constraints: Any<Constraint>,
    fields: Some<StructField>,
}

/// A field of a struct definition.
#[derive(Debug, PartialEq, Eq)]
struct StructField {
    position: Position,
    documentation: Option<String>,
    privacy: PrivacyScope, // ø / pkg / sec
    name: Token,
    type_: AnnotatedType,
}

/// Enum definition. `enum {...}`
#[derive(Debug, PartialEq, Eq)]
pub struct Enum {
    position: Position,
    name: Token,
    constraints: Any<Constraint>,
    fields: Some<EnumField>,
}

/// A variant of an enum definition.
#[derive(Debug, PartialEq, Eq)]
struct EnumField {
    position: Position,
    documentation: Option<String>,
    name: Token,
    kind: EnumFieldKind,
}

/// Describes which type of en enum variant is being defined in an
/// enum definition.
#[derive(Debug, PartialEq, Eq)]
enum EnumFieldKind {
    /// `Red`
    Bare,

    /// `ByName { _: string }`
    Anonymous { type_: AnnotatedType },

    /// `Custom { red: int, green: int, blue: int }`
    Named { name: Token, type_: AnnotatedType },
}

/// An interface definition.
#[derive(Debug, PartialEq, Eq)]
pub struct Interface {
    position: Position,
    name: Token,
    constraints: Any<Constraint>,
    pipes: Some<InterfacePipe>,
}

/// The signature of a pipe written in an interface definition.
///
/// `ref Self<#A> | mapClone :: /A\\ ~> err #B -> Self<err B>;`
#[derive(Debug, PartialEq, Eq)]
struct InterfacePipe {
    position: Position,
    documentation: Option<String>,
    default: bool,
    privacy: PrivacyScope,
    payload: AnnotatedType,
    kind: PipeKind,
    name: Token,
    signature: FunctionSignature,
}

/// Describes the kind of pipe that is being defined.
#[derive(Debug, PartialEq, Eq)]
pub enum PipeKind {
    /// The pipe does not take ownership of the payload. `|`
    Chill,

    /// The pipe takes ownership of the payload, which goes out of
    /// scope in the caller. `|>`
    Grabby,
}

/// The arguments and return values of a function or a pipe.
#[derive(Debug, PartialEq, Eq)]
struct FunctionSignature {
    arguments: Any<FunctionArgument>,
    results: Any<FunctionReturn>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FunctionArgument {
    position: Position,
    name: Token,
    type_: AnnotatedType,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FunctionReturn {
    position: Position,
    name: Option<Token>,
    type_: AnnotatedType,
}

/// An assignment statement at the top level of a file.
#[derive(Debug, PartialEq, Eq)]
struct FileAssignment {
    position: Position,
    kind: FileAssignmentKind,
    name: Token,
    type_: Option<AnnotatedType>,
    value: Expression,
}

#[derive(Debug, PartialEq, Eq)]
enum FileAssignmentKind {
    Constant, // const
    NewStack, // new
    NewHeap,  // heap
}

/// Definition of an implementation pipe, or any of its subsets
/// (regular pipe or function).
///
/// ```
/// impl ToString
/// default Self | toString :: -> string ::
///     ...
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct Implementation {
    position: Position,
    /// What is being implemented, if anything.
    preamble: Option<ImplementationPreamble>,
    /// The implementation.
    pipe: PipeDefinition,
}

/// In an implementation statement, this is the bit that identifies
/// what interface is being implemented.
///
/// `impl Iterate<#A>`
#[derive(Debug, PartialEq, Eq)]
struct ImplementationPreamble {
    /// Is this the default implementation for this pipe?
    default: bool,
    /// Name of the interface.
    interface: PackageLiteral,
    /// Interface constraints.
    constraints: Any<Constraint>,
}

/// Definition of a pipe or a function and its body.
///
/// ```
/// itr may int |> toString :: -> itr may string ::
///     ....
/// ```
#[derive(Debug, PartialEq, Eq)]
struct PipeDefinition {
    privacy: PrivacyScope,
    /// If this definition is a proper pipe (and not just a function),
    /// the payload has the `int may int` and the pipe kind `|>`.
    payload: Option<Payload>,
    /// Everything starting from the name of the pipe or function to
    /// the return line.
    function: FunctionDefinition,
}

/// The payload of a pipe and its kind (i.e., `|` or `|>`).
#[derive(Debug, PartialEq, Eq)]
struct Payload {
    payload: AnnotatedType,
    pipe_kind: PipeKind,
}

/// Definition of a function and its body.
#[derive(Debug, PartialEq, Eq)]
pub struct FunctionDefinition {
    name: Token,
    signature: Option<FunctionSignature>,
    operations: Any<Operation>,
    terminator: FunctionTerminator,
}

/// An operation in a function.
#[derive(Debug, PartialEq, Eq)]
pub enum Operation {
    Expression(Expression),
    Assignment(Assignment),
}

/// The final statement of a function or a pipe. Usually starts with
/// `return` and contains all the values returned from the procedure.
#[derive(Debug, PartialEq, Eq)]
struct FunctionTerminator {
    position: Position,
    return_values: Any<Operation>,
}

/// Assigning values to variables.
#[derive(Debug, PartialEq, Eq)]
struct Assignment {
    position: Position,
    kind: AssignmentKind,
}

/// Denotes the type of assignment that is being done inside a
/// function. Encapsulates the whole line.
#[derive(Debug, PartialEq, Eq)]
enum AssignmentKind {
    /// Creating a new constant. `const pi = 3.14;`
    Constant {
        target: Token,
        type_: Option<AnnotatedType>,
        value: Expression,
    },

    /// Non-pointer variable assignment.
    ///
    /// `new newVar, old oldVar, point oldPointer = expression, expression, expression.`
    ValueAssign(Some<AssignmentPair>),
}

/// A variable assignment pair - name of variable and its value.
#[derive(Debug, PartialEq, Eq)]
struct AssignmentPair {
    kind: AssignmentPairKind,
    target: Access,
    type_: Option<AnnotatedType>,
    value: Expression,
}

#[derive(Debug, PartialEq, Eq)]
enum AssignmentPairKind {
    Point,
    New,
    Old,
    Heap,
}

/// An operation which evaluates to some value.
#[derive(Debug, PartialEq, Eq)]
pub struct Expression {
    position: Position,
    kind: ExpressionKind,
}

/// Denotes the kind of expression. The kind is specified by the first
/// word or symbol of the code snippet.
#[derive(Debug, PartialEq, Eq)]
enum ExpressionKind {
    /// Starts with `if`, `for`, `while`, `switch`, or `case`.
    Block(Block),

    /// Starts with `/` (the arguments of a closure are `/xxx\\`),
    /// continues to define the body of the closure.
    ClosureDef(Closure),

    /// Starts with `\\\\`, such as `\\\\string`.
    Reflect(PackageLiteral),

    /// Anything else from a procedure call to a literal.
    Call(Call),
}

/// Any of the block expressions: `if`, `for`, `while`, `switch`, or
/// `case`
#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    position: Position,
    kind: BlockKind,
}

#[derive(Debug, PartialEq, Eq)]
enum BlockKind {
    If(If),
    While(While),
    For(For),
    Switch(Switch),
    Case(Case),
}

/// Denotes the operation which terminates a [`Block`].
#[derive(Debug, PartialEq, Eq)]
pub struct BlockTerminator {
    position: Position,
    kind: BlockTerminatorKind,
    result_values: Any<Operation>,
}

/// Indicates which statement terminates a [`Block`].
#[derive(Debug, PartialEq, Eq)]
enum BlockTerminatorKind {
    Yield,
    Cascade,
    Loop,
    Break,
    Return,
}

/// ```
/// if a == 7:
///     new b = 'c';
///     yield true;
/// else if test:
///     yield false;
/// else:
///     return;
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct If {
    condition: Equality,                      // a == 7
    operations: Any<Operation>,               // new b = 'c';
    terminator: BlockTerminator,              // yield true;
    else_ifs: Any<ElseIf>,                    // else if test: yield false;
    else_: (Any<Operation>, BlockTerminator), // else: return;
}

/// The else-if section of an [`If`] block.
#[derive(Debug, PartialEq, Eq)]
struct ElseIf {
    condition: Equality,
    operations: Any<Operation>,
    terminator: BlockTerminator,
}

/// The else section of an [`If`] block.
#[derive(Debug, PartialEq, Eq)]
pub struct While {
    condition: Equality,
    operations: Any<Operation>,
    terminator: BlockTerminator,
}

/// ```
/// for element, index in (getElements $ list: stuff):
///     say "{element}";
///     loop 7;
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct For {
    range_values: Any<Token>,    // element, index
    range_over: Access,          // (getElements $ list: stuff)
    operations: Any<Operation>,  // say "{element}";
    terminator: BlockTerminator, // loop 7;
}

/// ```
/// switch variable.field <<
///     --(Colour)red:
///         yield "red";
///     --other << value >>:
///         yield value;
///     >>;
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct Switch {
    /// What we're switching over.
    root: Equality,
    /// Each case and the code block that gets executed.
    cases: Some<SwitchCase>,
}

/// Covers a case of a [`Switch`] statement.
#[derive(Debug, PartialEq, Eq)]
struct SwitchCase {
    /// The section of a [`Switch`] statement that identifies a
    /// variant. E.g. `--red` or `--(Protocol)custom << name:
    /// protocolName >>`
    variant: MatchVariant,
    operations: Any<Operation>,
    terminator: BlockTerminator,
}

/// Identifies the pattern of a value. To be used as a case of a
/// switch statement. E.g. `--red` or `--(Protocol)custom << name:
/// protocolName >>`
#[derive(Debug, PartialEq, Eq)]
enum MatchVariant {
    /// Match onto a literal or variable or a result of a procedure
    /// call.
    Access(Access),

    /// Match onto an enum variant.
    EnumLiteral(EnumLiteral),
}

/// Describes an existing enum variant, i.e., to be used when a
/// variable of the enum type already exists and we're matching on it
/// in either a [`Switch`] or a [`Case`] statement. Not to be used to
/// create new enum variants.
///
/// E.g. `--(net:>Protocol)custom << name: "my-protocol" >>`
#[derive(Debug, PartialEq, Eq)]
struct EnumLiteral {
    enum_name: Option<PackageLiteral>,                // net:>Protocol
    variant_name: Token,                              // custom
    variant_decomposition: Any<VariantDecomposition>, // << name: "my-protocol" >>
}

/// Describes a field in an enum variant's body in order to perform
/// pattern matching on it. Either `fieldName` or `fieldName:
/// newName`.
#[derive(Debug, PartialEq, Eq)]
enum VariantDecomposition {
    Name(Token),
    Assign {
        field_name: Token,
        assigned_name: Expression,
    },
}

/// Describes a case block, which is a single pattern-matching
/// comparison:
///
/// ```
/// case some:>variable is --red:
///     say "red";
///     yield false;
/// ```
#[derive(Debug, PartialEq, Eq)]
pub struct Case {
    case_of: Access,             // some:>variable
    decomposed: MatchVariant,    // --red
    operations: Any<Operation>,  // say "red";
    terminator: BlockTerminator, // yield false;
}

/// Describes the operation where an erronous operation (one returning
/// `err #A`) terminates the procedure, and returns an error wrapped
/// with a message.
///
/// `someFunc $ arg ? "Error message"` It's the `?` and everything
/// that follows.
#[derive(Debug, PartialEq, Eq)]
struct ErrorAbort {
    position: Position,
    error_message: String,
}

/// A procedure call expression.
#[derive(Debug, PartialEq, Eq)]
pub struct Call {
    position: Position,
    /// The base of a procedure call. If [`Self::kind`] is
    /// [`CallKind::None`], this is the whole call.
    value: Value,
    kind: CallKind,
}

/// Denotes the type of [`Call`] expression.
#[derive(Debug, PartialEq, Eq)]
enum CallKind {
    /// The expression is not a call.
    None,

    /// The expression is a pipe call with a payload and arguments.
    Pipe(PipeCall),

    /// The expression is a function call with arguments.
    Func(FunctionCall),

    /// The expression is a partial pipe call with payload but no
    /// arguments which produces a closure.
    PartialPipe(PartialPipeCall),
}

/// An invocation of a pipe. It's payload is already parsed.
#[derive(Debug, PartialEq, Eq)]
pub struct PipeCall {
    /// `|` or `|>`
    pipe_kind: PipeKind,
    pipe_name: Token,
    arguments: CallArguments,
    /// Is the pipe call followed by `___`. This denotees in debug
    /// execution the result of the call is printed.
    print_debug: bool,
    /// If the call produces an `err #A` which has the `error`
    /// variant, following the call by `? <message>` will abort the
    /// execution with an error and return said error wrapped in the
    /// message.
    abort_on_error: Option<ErrorAbort>,

    /// If the pipe is chained, here is the next pipe's invocation.
    /// This current pipe serves as a payload to the next one.
    next_pipe: Option<Box<PipeCall>>,
}

/// An invocation of a function or a closure. It's name is already parsed.
#[derive(Debug, PartialEq, Eq)]
pub struct FunctionCall {
    function_kind: FunctionKind,
    arguments: Option<CallArguments>,
    /// Is the pipe call followed by `___`. This denotees in debug
    /// execution the result of the call is printed.
    print_debug: bool,
    /// If the call produces an `err #A` which has the `error`
    /// variant, following the call by `? <message>` will abort the
    /// execution with an error and return said error wrapped in the
    /// message.
    abort_on_error: Option<ErrorAbort>,
}

/// Denotes which function invocation kind is being executed.
#[derive(Debug, PartialEq, Eq)]
enum FunctionKind {
    /// A standard function call. `funcName $ arguments`
    Normal,

    /// A call of a pipe where we supply the arguments but leave the
    /// payload out. This produced a closure which still expects a
    /// payload to be supplied as an argument.
    ///
    /// ```
    /// string | doStuff :: arg1 arg2: int -> bool = ...;
    ///
    /// new partial: /x: string\\ ~> bool = doStuff |: arg1, arg2;
    /// ```
    PartialPipe,
}

/// A partial invocation of a pipe where only the payload is supplied.
/// Evaluates to a closure which expects all the arguments of the
/// original pipe. The payload is already parsed.
///
/// ```
/// string | doStuff :: arg1 arg2: int -> bool = ...;
///
/// new partial: /arg1 arg2: int\\ ~> bool = "some string" :| doStuff;
/// ```
#[derive(Debug, PartialEq, Eq)]
struct PartialPipeCall {
    pipe_name: Token,
    /// Is the pipe call followed by `___`. This denotees in debug
    /// execution the result of the call is printed.
    print_debug: bool,
    /// If the call produces an `err #A` which has the `error`
    /// variant, following the call by `? <message>` will abort the
    /// execution with an error and return said error wrapped in the
    /// message.
    abort_on_error: Option<ErrorAbort>,
}

/// Represents the code snippet which passes all arguments of a
/// procedure.
///
/// - May be bare: `func $ arg1, arg2`, where `arg1` and `arg2` are
///   both argument names and variables in scope.
///
/// - May be named: `func $ arg1: someVar`, where `arg1` is the
///   argument name and `someVar` is a variable in scope.
///
/// - May be enclosed: `func $ << arg1, arg2: someVar >>`.
///
/// This structure doesn't need to differentiate between these.
#[derive(Debug, PartialEq, Eq)]
struct CallArguments {
    position: Position,
    arguments: Any<ArgumentPair>,
}

/// Represents a pair of arguments of [`CallArgument`] (a procedure
/// call).
#[derive(Debug, PartialEq, Eq)]
struct ArgumentPair {
    position: Position,
    name: Token,
    value: Call,
}

/// Any expression which may act as a payload to a pipe.
#[derive(Debug, PartialEq, Eq)]
enum Value {
    /// `--(Colour)red` or `--(Colour)custom << name: "red" >>`
    Enum(EnumVariant),

    /// `a + b == (package:>function $ argument: value)`
    Equality(Equality),
}

/// Instantiation of an enum variant.
///
/// `--red` or `--(Colour)custom << name: "red" >>`
#[derive(Debug, PartialEq, Eq)]
struct EnumVariant {
    position: Position,
    // `Colour` if given.
    type_name: Option<PackageLiteral>,
    // `<< name: "red" >>` or nothing
    fields: EnumVariantFields,
}

/// The internal fields of an enum variant. Used during the creation
/// of an enum variable. E.g. `<< name: "red" >>`.
#[derive(Debug, PartialEq, Eq)]
enum EnumVariantFields {
    /// Enum variant has no fields. Written as either `<< >>` or ø.
    None,

    /// Enum variant has a single, unnamed field. Written as `<< value
    /// >>`.
    Singleton(Box<Call>),

    /// Enum variant has at least one named field. Written as `<<
    /// name: "red" >>`.
    Named(Some<EnumVariantValue>),
}

/// The name-value pair of an [`EnumVariantField`].
#[derive(Debug, PartialEq, Eq)]
struct EnumVariantValue {
    name: Token,
    /// `None` if [`Self::name`] is the same for the name of the field
    /// and the name of the variable in scope. `Some` when these names
    /// don't match, so `name: some-expression`.
    set_to: Option<Call>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Equality {
    position: Position,
    base: Comparison,
    rest: Option<(EqualityKind, Comparison)>,
}

#[derive(Debug, PartialEq, Eq)]
enum EqualityKind {
    Equals,
    NotEquals,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    position: Position,
    base: Logic,
    rest: Option<(ComparisonKind, Logic)>,
}

#[derive(Debug, PartialEq, Eq)]
enum ComparisonKind {
    Lesser,
    Greater,
    LesserOrEqual,
    GreaterOrEqual,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Logic {
    position: Position,
    base: Sum,
    rest: Any<(LogicKind, Sum)>,
}

#[derive(Debug, PartialEq, Eq)]
enum LogicKind {
    And,
    Nand,
    Or,
    Xor,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sum {
    position: Position,
    base: Product,
    rest: Any<(SumKind, Product)>,
}

#[derive(Debug, PartialEq, Eq)]
enum SumKind {
    Plus,
    Minus,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Product {
    position: Position,
    base: Unary,
    rest: Any<(ProductKind, Unary)>,
}

#[derive(Debug, PartialEq, Eq)]
enum ProductKind {
    Multiply,
    Divide,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Unary {
    position: Position,
    kind: UnaryKind,
    base: Access,
}

#[derive(Debug, PartialEq, Eq)]
enum UnaryKind {
    None,
    Negative,
    Negate,
    Reference,
    Dereference,
}

// Because handling the proper access rules is quite hard (the grammar rule
// is surprisingly hard), it's simpler to treat all AccessKinds equally and
// cause a parser error if the user didn't type in something reasonable. At
// that point it'll be much easier to check that we aren't doing something
// dumbg like
//
//   Type=>field:>symbol
#[derive(Debug, PartialEq, Eq)]
pub struct Access {
    base: Base,
    rest: Any<(AccessKind, Base)>,
}

#[derive(Debug, PartialEq, Eq)]
enum AccessKind {
    Package,
    Data,
    Field,
}

/// A definition of a closure and its body.
#[derive(Debug, PartialEq, Eq)]
pub struct Closure {
    position: Position,
    arguments: Any<ClosureSignatureArgument>,
    /// The return types returned from the closure. When defining a
    /// closure, the return types are optional.
    results: Any<FunctionReturn>,
    operations: Embedded,
}

/// An argument of a closure definition. These needn't be typed as
/// their type will arrise from the context.
#[derive(Debug, PartialEq, Eq)]
struct ClosureDefinitionArgument {
    position: Position,
    name: Token,
    type_: Option<AnnotatedType>,
}

impl PackageManifest {
    pub fn new(documentation: Option<String>, position: Position, names: Some<String>) -> Self {
        Self {
            documentation,
            package_name: Ok(names),
            position,
        }
    }

    pub fn new_error(
        documentation: Option<String>,
        position: Position,
        error: SyntaxTreeError,
    ) -> Self {
        Self {
            documentation,
            package_name: Err(CeaseError::syntax_tree(
                error,
                ErrorLocation::Position(position.clone()),
            )),
            position,
        }
    }

    #[cfg(test)]
    pub fn name_error(self) -> CeaseError {
        match self.package_name {
            Ok(names) => panic!(
                "Unexpected package name: {}",
                Into::<Vec<_>>::into(names).join("/")
            ),
            Err(e) => e,
        }
    }

    #[cfg(test)]
    pub fn name_parts(&self) -> Vec<String> {
        match &self.package_name {
            Err(e) => panic!("Unexpected package name error: {e}"),
            Ok(names) => names
                .iter()
                .map(|name_part| format!("{name_part}"))
                .collect(),
        }
    }

    #[cfg(test)]
    pub fn documentation(&self) -> Option<String> {
        self.documentation.clone()
    }
}

impl ExportedSymbol {
    pub fn new(
        documentation: Option<String>,
        position: Position,
        package_local: bool,
        kind: ExportedSymbolKind,
    ) -> Self {
        Self {
            documentation,
            position,
            package_local,
            kind: Ok(kind),
        }
    }

    pub fn new_error(position: Position, error: SyntaxTreeError) -> Self {
        let error = Err(CeaseError::syntax_tree(
            error,
            ErrorLocation::Position(position.clone()),
        ));

        Self {
            documentation: None,
            position,
            package_local: false,
            kind: error,
        }
    }

    #[cfg(test)]
    pub fn documentation(&self) -> Option<String> {
        self.documentation.clone()
    }

    #[cfg(test)]
    pub fn kind(&self) -> &ParsedWithError<ExportedSymbolKind> {
        &self.kind
    }
}

impl ExportedSymbolKind {
    pub fn from_keyword(keyword: Keyword, symbol_name: String) -> Result<Self, ()> {
        Ok(match keyword {
            Keyword::Type => Self::Type(symbol_name),
            Keyword::Interface => Self::Interface(symbol_name),
            Keyword::Fn => Self::Function(symbol_name),
            Keyword::Property => Self::Property(symbol_name),
            _ => return Err(()),
        })
    }
}

impl PartialEq for Program {
    fn eq(&self, other: &Self) -> bool {
        if !self.imports.eq(&other.imports) {
            return false;
        }
        return self.content.eq(&other.content);
    }
}

impl Program {
    pub fn empty() -> Self {
        Self {
            content: None,
            imports: None,
            documentation: None,
        }
    }
}
