use super::*;

/// Turns a vector of [`Token`]s into a syntax tree. Pass only tokens of a
/// single file.
pub fn parse_tokens(mut tokens: VecDeque<Token>) -> Cease {
    println!("___ parsing tokens {:?}", tokens);
    let documentation = from_first_token!(tokens, Documentation).map(|doc| doc.0);

    if first_is_token!(tokens, Keyword, Package) {
        let (declaration, exports) = parse_package_file(tokens, documentation);
        return Cease::Package {
            exports,
            declaration,
        };
    }

    return Cease::Program {
        documentation: documentation,
        program: parse_code_file(tokens),
    };
}

#[cfg(test)]
mod test_utils {
    use std::io;
    use std::iter;

    /// Returns the file name (corresponding with [`file_path`]) used for
    /// testing.
    pub(super) const FILE_NAME: &'static str = "file.stop";

    /// Returns the file path used for testing. In tests we don't actually care
    /// much about the path.
    pub(super) fn file_path() -> &'static std::path::Path {
        std::path::Path::new(FILE_NAME)
    }

    /// Converts the string `input` into an iterator over the `input`'s lines.
    /// The output is fit to be passed to [`parse_input`].
    pub(super) fn input(input: &str) -> impl iter::Iterator<Item = Result<String, io::Error>> {
        input.split('\n').map(|line| Ok(line.to_string()))
    }

    /// Converts a string into a list of tokens which describe its syntax tree.
    macro_rules! to_tokens {
        ($content:expr) => {
            match crate::tokeniser::tokeniser::parse_input(
                test_utils::input($content),
                test_utils::FILE_NAME,
                test_utils::file_path(),
            ) {
                Err(e) => panic!("{e}"),
                Ok(tokens) => tokens,
            }
        };
    }

    pub(crate) use to_tokens;
}

#[cfg(test)]
mod package_tests {
    use super::{test_utils::to_tokens, *};
    use crate::grammar::grammar::*;
    use crate::tokeniser::token::*;
    use crate::util::error::*;
    use pretty_assertions::assert_eq;

    /// Extracts a [`package::Package`] from the syntax tree of the string
    /// argument.
    ///
    /// # Examples
    ///
    /// ```rust
    /// let program = assert_program!("package test/pk;");
    /// ```
    macro_rules! assert_package {
        ($content:expr) => {
            match parse_tokens(to_tokens!($content)) {
                Cease::Package {
                    declaration,
                    exports,
                } => (declaration, exports),
                Cease::Program(_) => panic!("Unexpected 'program' syntax tree"),
            }
        };
    }

    /// Confirms a package declaration in a package file has the expected name.
    ///
    /// # Example
    ///
    /// ```rust
    /// let (declaration, _) = assert_package!("package test/pk;");
    /// check_package_declaration!(declaration, "test", "pk");
    /// ```
    macro_rules! check_package_declaration {
        ($declaration:expr, $( $names:expr ),+ ) => {{
            assert_eq!(None, $declaration.documentation());
            let package_name = $declaration.name_parts();
            let expected_names = vec![ $( $names ),* ];
            assert_eq!(expected_names.len(), package_name.len());
            for (index, name) in expected_names.iter().enumerate() {
                assert_eq!(*name, package_name[index]);
            }
        }};
    }

    /// Confirms a package declaration in a package file has the expected name
    /// and documentation.
    ///
    /// # Example
    ///
    /// ```rust
    /// let (declaration, _) = assert_package!("=== docs === package test/pk;");
    /// check_package_declaration!(declaration, "docs", "test", "pk");
    /// ```
    macro_rules! check_package_with_docs {
        ($declaration:expr, $documentation:expr, $( $names:expr ),+ ) => {{
            assert_eq!(Some($documentation.to_string()), $declaration.documentation());
            let package_name = $declaration.name_parts();
            let expected_names = vec![ $( $names ),* ];
            assert_eq!(expected_names.len(), package_name.len());
            for (index, name) in expected_names.iter().enumerate() {
                assert_eq!(*name, package_name[index]);
            }
        }};
    }

    /// Confirms a package delcaration in a package file has failed with an
    /// expected error. The error matches [`SyntaxTreeError`].
    ///
    /// # Example
    /// ```rust
    /// let (declaration, _) = assert_package!("package 'a';");
    /// check_package_error!(declaration, WrongPackageName);
    /// ```
    ///
    /// You can also check the value of the error (works for single-valued
    /// errors only):
    ///
    /// ```rust
    /// let (declaration, _) = assert_package!("package a/b/c/d/e/f/g;");
    /// check_declaration_error!(declaration, PackageNameTooLong, 8);
    /// ```
    macro_rules! check_declaration_error {
        ( $declaration:expr, $error_kind:ident ) => {
            assert_eq!(None, $declaration.documentation());
            match $declaration.name_error().kind() {
                ErrorKind::SyntaxTree(e) => match e {
                    SyntaxTreeError::$error_kind => {}
                    e => panic!("Unexpected syntax tree error {:?}", e),
                },
                e => panic!("Unexpected error kind: {:?}", e),
            }
        };

        ( $declaration:expr, $error_kind:ident, $error_value:expr ) => {
            assert_eq!(None, $declaration.documentation());
            match $declaration.name_error().kind() {
                ErrorKind::SyntaxTree(e) => match e {
                    SyntaxTreeError::$error_kind(value) => assert_eq!($error_value, value),
                    e => panic!("Unexpected syntax tree error {:?}", e),
                },
                e => panic!("Unexpected error kind: {:?}", e),
            }
        };
    }

    /// Confirms the exported symbol in a package file has the expected format.
    /// You must supply the exported `symbol`, its kind's name from
    /// [`package::ExportedSymbolKind`], and the name of the symbol. You may
    /// also specify the symbol's documentation.
    ///
    /// # Examples
    ///
    /// ## No documentation of the exported symbol
    ///
    /// ```rust
    /// let (_, exports) = assert_package!("package test; fn Func;");
    /// check_export(exports[0], Function, "Func");
    /// // Matches ExportedSymbolKind::Function whose token is of TokenKind::Literal and contains "Func"
    /// ```
    ///
    /// ## With documentation
    ///
    /// ```rust
    /// let (_, exports) = assert_package!("package test; === doc === fn Func;");
    /// check_epxort(exports[0], "doc", Function, "Func");
    /// ```
    macro_rules! check_export {
        ($symbol:expr, $symbol_kind:ident, $symbol_name:expr) => {
            match $symbol.kind() {
                Err(e) => panic!("Unexpected user error: {e}"),
                Ok(kind) => match kind {
                    ExportedSymbolKind::$symbol_kind(content) => {
                        assert_eq!($symbol_name, content)
                    }
                    k => panic!("Unexpected symbol kind {:?}", k),
                },
            }
        };

        ($symbol:expr, $symbol_documentation:expr, $symbol_kind:ident, $symbol_name:expr) => {{
            assert_eq!(
                Some($symbol_documentation.to_string()),
                $symbol.documentation()
            );

            let kind = match $symbol.kind() {
                Err(e) => panic!("Unexpected user error: {e}"),
                Ok(kind) => kind,
            };

            match kind {
                ExportedSymbolKind::$symbol_kind(content) => {
                    assert_eq!($symbol_name, content);
                }
                k => panic!("Unexpected symbol kind {:?}", k),
            }
        }};
    }

    #[test]
    fn package_name_success() {
        let (declaration, exports) = assert_package!("package test/pk;");
        assert_eq!(0, exports.len());
        check_package_declaration!(declaration, "test", "pk");
    }

    #[test]
    fn export_type() {
        let content = r"package test;
        type Struct;
        ";
        let (declaration, exports) = assert_package!(content);
        check_package_declaration!(declaration, "test");
        assert_eq!(1, exports.len());
        check_export!(exports[0], Type, "Struct");
    }

    #[test]
    fn export_interface() {
        let content = r"package test;

        interface Inter;";
        let (declaration, exports) = assert_package!(content);
        check_package_declaration!(declaration, "test");
        assert_eq!(1, exports.len());
        check_export!(exports[0], Interface, "Inter");
    }

    #[test]
    fn export_function() {
        let (declaration, exports) = assert_package!("package test; fn Func;");
        check_package_declaration!(declaration, "test");
        assert_eq!(1, exports.len());
        check_export!(exports[0], Function, "Func");
    }

    #[test]
    fn export_property() {
        let (declaration, exports) = assert_package!("package test; prop Property;");
        check_package_declaration!(declaration, "test");
        assert_eq!(1, exports.len());
        check_export!(exports[0], Property, "Property");
    }

    #[test]
    fn export_with_docs() {
        let content = r"===
        This is package documentation.
        ===
        package test;

        === This is symbol documentation. ===
        interface Inter;";

        let (declaration, exports) = assert_package!(content);
        check_package_with_docs!(declaration, "This is package documentation.", "test");
        assert_eq!(1, exports.len());
        check_export!(
            exports[0],
            "This is symbol documentation.",
            Interface,
            "Inter"
        );
    }

    #[test]
    fn multiple_exports() {
        let content = r"=== Package docs. ===
        package test/pk;
        fn Func1;
        === Symbol docs. ===
        type Typ;
        ";

        let (declaration, exports) = assert_package!(content);
        check_package_with_docs!(declaration, "Package docs.", "test", "pk");
        assert_eq!(2, exports.len());
        check_export!(exports[0], Function, "Func1");
        check_export!(exports[1], "Symbol docs.", Type, "Typ");
    }

    #[test]
    fn no_name_at_all() {
        let (declaration, exports) = assert_package!("package;");
        assert_eq!(0, exports.len());
        check_declaration_error!(declaration, PackageNameMissing);

        let (declaration, exports) = assert_package!("package");
        assert_eq!(0, exports.len());
        check_declaration_error!(declaration, MissingSemicolon);
    }

    #[test]
    fn no_slash_after_name() {
        let (declaration, exports) = assert_package!("package best?package;");
        assert_eq!(0, exports.len());
        check_declaration_error!(
            declaration,
            PackageNameLiteralFollowup,
            format!("{}", TokenKind::Symbol(Symbol::Questionmark))
        );
    }

    #[test]
    fn no_name_after_slash() {
        let (declaration, exports) = assert_package!(r#"package best/"module";"#);
        assert_eq!(0, exports.len());
        check_declaration_error!(
            declaration,
            PackageNameSlashFollowup,
            format!("{}", TokenKind::String("module".to_string()))
        );

        let (declaration, exports) = assert_package!(r#"package best/'c';"#);
        assert_eq!(0, exports.len());
        check_declaration_error!(
            declaration,
            PackageNameSlashFollowup,
            format!("{}", TokenKind::Char('c'))
        );

        let (declaration, exports) = assert_package!(r#"package best/8/module;"#);
        assert_eq!(0, exports.len());
        check_declaration_error!(
            declaration,
            PackageNameSlashFollowup,
            format!("{}", TokenKind::Int(8))
        );
    }

    #[test]
    fn wrong_package_name() {
        let (declaration, exports) = assert_package!(r#"package "best/package";"#);
        assert_eq!(0, exports.len());
        check_declaration_error!(
            declaration,
            WrongPackageName,
            format!("{}", TokenKind::String("best/package".to_string()))
        );
    }

    #[test]
    fn package_name_too_long() {
        let (declaration, exports) = assert_package!(r#"package a/b/c/d/e/f/g/h;"#);
        assert_eq!(0, exports.len());
        check_declaration_error!(declaration, PackageNameTooLong, 8);
    }

    #[test]
    fn no_semicolon() {
        let (declaration, exports) = assert_package!("package best/module");
        assert_eq!(0, exports.len());
        check_declaration_error!(declaration, MissingSemicolon);
    }

    #[test]
    fn package_name_bad_token() {
        let (declaration, exports) = assert_package!(r#"package __;"#);
        assert_eq!(0, exports.len());
        assert_eq!(None, declaration.documentation());
        let error = match declaration.name_error().kind() {
            ErrorKind::SyntaxTree(e) => e,
            other => panic!("Unexpected error type (wanted SyntaxTree): {other}"),
        };
        let SyntaxTreeError::PackageNameBadToken(errors) = error else {
            panic!("Unexpected syntax tree error (wanted BadToken): {error}");
        };
        assert_eq!(1, errors.len());
        let (ref snippet, ref error) = errors[0];
        assert_eq!(r#"__"#, snippet);
        let error = match error.clone().kind() {
            ErrorKind::Syntax(e) => e,
            other => panic!("Unexpected error type (wanted Syntax): {other}"),
        };
        assert_eq!(SyntaxError::InvalidSymbol, error);
    }
}

#[cfg(test)]
mod program_test {
    use super::{test_utils::to_tokens, *};
    use crate::grammar::grammar::*;

    /// Extracts an [`expression::Program`] from the syntax tree of the string
    /// argument.
    ///
    /// # Examples
    ///
    /// ```rust
    /// let program = assert_program!("type Line string;");
    /// ```
    macro_rules! assert_program {
        ($content:expr) => {
            match parse_tokens(to_tokens!($content)) {
                Cease::Package {
                    declaration: _,
                    exports: _,
                } => panic!("Unexpected 'package' syntax tree"),
                Cease::Program(program) => program,
            }
        };
    }

    #[test]
    fn empty() {
        let program = assert_program!("");
        assert_eq!(Program::empty(), program);
    }
}
