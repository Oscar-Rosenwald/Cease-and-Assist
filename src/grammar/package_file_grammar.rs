use super::*;

const MAX_PACKAGE_NAME_SEGMENTS: usize = 7;

/// Parses tokens of a `package.stop` file into a syntax tree.
pub(super) fn parse_package_file(
    mut tokens: VecDeque<Token>,
    documentation: Option<String>,
) -> (PackageManifest, Vec<ExportedSymbol>) {
    let (_, package_position) = extract_first_token!(tokens, Keyword);
    let package = parse_package_declaration(&mut tokens, package_position, documentation);
    let exported_symbols = parse_exported_symbols(&mut tokens);
    return (package, exported_symbols);
}

/// Parses `tokens` as if they are a package declaration. The `package` keyword
/// has already been parsed, and starts at `start_position`. `documentation` of
/// the package is also provided.
fn parse_package_declaration(
    tokens: &mut VecDeque<Token>,
    start_position: Position,
    documentation: Option<String>,
) -> PackageManifest {
    match read_til_semicolon(tokens) {
        Line::Empty => {
            return PackageManifest::new_error(
                documentation,
                start_position,
                SyntaxTreeError::MissingSemicolon,
            );
        }
        Line::NoSemicolon { tokens, position } => match Token::extract_errors(&tokens) {
            Some(errors) => {
                return PackageManifest::new_error(
                    documentation,
                    position,
                    SyntaxTreeError::PackageNameBadToken(errors),
                );
            }
            None => {
                return PackageManifest::new_error(
                    documentation,
                    start_position.merge(position),
                    SyntaxTreeError::MissingSemicolon,
                );
            }
        },
        Line::Semicolon {
            mut tokens,
            line_position: position,
        } => {
            let Some((literal, _)) = from_first_token!(tokens, Literal) else {
                return terminate_wrong_package_name(tokens, documentation, position);
            };

            if let Some(errors) = Token::extract_errors(&tokens) {
                return PackageManifest::new_error(
                    documentation,
                    position,
                    SyntaxTreeError::PackageNameBadToken(errors),
                );
            }

            return parse_package_name(
                literal,
                tokens,
                documentation,
                position.merge(start_position),
            );
        }
    };
}

/// Treats `remaining_tokens` as a list of Tokens following `first_name` in the
/// package name declaration. The remaining tokens are none
/// [`TokenKind::Error`]. They should take the form `/literal` zero or more
/// times.
///
/// This function should be called to finalise the package declaration parsing.
fn parse_package_name(
    first_name: String,
    mut remaining_tokens: VecDeque<Token>,
    documentation: Option<String>,
    position: Position,
) -> PackageManifest {
    let mut package_names = VecDeque::from([first_name]);

    while !remaining_tokens.is_empty() {
        let token = remaining_tokens.pop_front().unwrap();

        if !is_token!(token, Symbol, Slash) {
            let token_str = token.to_string();
            return PackageManifest::new_error(
                documentation,
                token.position,
                SyntaxTreeError::PackageNameLiteralFollowup(token_str),
            );
        }

        match from_first_token!(remaining_tokens, Literal) {
            Some((literal, _)) => package_names.push_back(literal),
            None => match remaining_tokens.pop_front() {
                None => {
                    return PackageManifest::new_error(
                        documentation,
                        position,
                        SyntaxTreeError::MissingSemicolon,
                    );
                }
                Some(token) => {
                    let token_str = token.to_string();
                    return PackageManifest::new_error(
                        documentation,
                        token.position,
                        SyntaxTreeError::PackageNameSlashFollowup(token_str),
                    );
                }
            },
        }
    }

    if package_names.len() <= MAX_PACKAGE_NAME_SEGMENTS {
        return PackageManifest::new(documentation, position, package_names);
    }

    return PackageManifest::new_error(
        documentation,
        position,
        SyntaxTreeError::PackageNameTooLong(package_names.len()),
    );
}

/// Returns an erronous [`package::Package`] according to `tokens` which
/// encapsulate the whole `package` line (except the `package` keyword` and the
/// terminating semicolon).
///
/// The error is either
///
/// - [`SyntaxTreeError::PackageNameBadToken`] if `tokens` contain an error token;
///
/// - [`SyntaxTreeError::WrongPackageName`] if `tokens` isn't empty (containing
///   etc. a Keyword instead of literals and slashes).
///
/// - [`SyntaxTreeError::PackageNameMissing`] if `tokens` is empty.
///
/// This function should be called **before** we attempt to parse the package
/// names.
fn terminate_wrong_package_name(
    tokens: VecDeque<Token>,
    documentation: Option<String>,
    position: Position,
) -> PackageManifest {
    if let Some(errors) = Token::extract_errors(&tokens) {
        return PackageManifest::new_error(
            documentation,
            position,
            SyntaxTreeError::PackageNameBadToken(errors),
        );
    } else if tokens.len() > 0 {
        let token_strs = tokens
            .into_iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(" ");

        return PackageManifest::new_error(
            documentation,
            position,
            SyntaxTreeError::WrongPackageName(token_strs),
        );
    }

    return PackageManifest::new_error(
        documentation,
        position,
        SyntaxTreeError::PackageNameMissing,
    );
}

fn parse_exported_symbols(tokens: &mut VecDeque<Token>) -> Vec<ExportedSymbol> {
    let mut ret_exports = Vec::new();

    loop {
        match read_til_semicolon(tokens) {
            Line::Empty => return ret_exports,
            Line::NoSemicolon {
                tokens: _,
                position,
            } => {
                let error_export =
                    ExportedSymbol::new_error(position, SyntaxTreeError::MissingSemicolon);
                ret_exports.push(error_export);
            }
            Line::Semicolon {
                tokens,
                line_position,
            } => {
                let mut exported_symbols = parse_one_exported_symbol(tokens, line_position);
                ret_exports.append(&mut exported_symbols);
            }
        }
    }
}

/// Parses all elements of `line_tokens` into a single exported symbol
/// + its documentation + any errors.
fn parse_one_exported_symbol(
    mut line_tokens: VecDeque<Token>,
    line_position: Position,
) -> Vec<ExportedSymbol> {
    let documentation = from_first_token!(line_tokens, Documentation).map(|d| d.0);

    let package_local = first_is_token!(line_tokens, Keyword, Pkg);
    if package_local {
        line_tokens.pop_front();
    }

    let Some(keyword) = from_first_token!(line_tokens, Keyword) else {
        let error_export =
            no_exported_keywrod(line_tokens, line_position, documentation, package_local);
        return vec![error_export];
    };

    let Some(symbol_name) = from_first_token!(line_tokens, Literal) else {
        let error_export = no_exported_name(
            line_tokens,
            line_position,
            documentation,
            package_local,
            keyword.0,
        );
        return vec![error_export];
    };

    let (keyword, keyword_position) = (keyword.0, keyword.1);

    let Ok(export_kind) = ExportedSymbolKind::from_keyword(keyword.clone(), symbol_name.0) else {
        let error_export = ExportedSymbol::new_error(
            keyword_position,
            SyntaxTreeError::ExportExpectedDifferentKeyword(keyword.to_string()),
        );
        return vec![error_export];
    };

    let export = ExportedSymbol::new(documentation, line_position, package_local, export_kind);

    if line_tokens.is_empty() {
        return vec![export];
    }

    return vec![export, package_trailing_error(line_tokens)];
}

/// Returns the appropriate syntax error. Call when `line_tokens`
/// doesn't contain the keyword it should contain when parsing an
/// export line like `fn fnName;`. Here `fn` would be the keyword
/// that's missing.
///
/// Consumes the rest of `line_tokens`. `line_position` is the overall
/// position of the export line. `documentation` is the line's docs.
/// `package_local == true` means the line is actually `pkg fn
/// fnName;`.
fn no_exported_keywrod(
    mut line_tokens: VecDeque<Token>,
    line_position: Position,
    documentation: Option<String>,
    package_local: bool,
) -> ExportedSymbol {
    match line_tokens.pop_front() {
        Some(token) => ExportedSymbol::new_error(
            token.position.clone(),
            SyntaxTreeError::ExportExpectedKeyword(token.to_string()),
        ),

        None => ExportedSymbol::new_error(
            line_position,
            SyntaxTreeError::ExportIncompleteStatement(export_statement_to_string(
                documentation,
                package_local,
                None,
            )),
        ),
    }
}

/// Returns the appropriate syntax error. Call when `line_tokens`
/// doesn't contain a symbol name when parsing an export line like `fn
/// fnName;`. Here `fnName` would be the symbol name that's missing.
///
/// Consumes the rest of `line_tokens`. `line_position` is the overall
/// position of the export line. `documentation` is the line's docs.
/// `package_local == true` means the line is actually `pkg fn
/// fnName;`. `keyword` denotes the type of symbol, in the above
/// example it's `fn`.
fn no_exported_name(
    mut line_tokens: VecDeque<Token>,
    line_position: Position,
    documentation: Option<String>,
    package_local: bool,
    keyword: Keyword,
) -> ExportedSymbol {
    match line_tokens.pop_front() {
        Some(token) => ExportedSymbol::new_error(
            token.position.clone(),
            SyntaxTreeError::ExportExpectedLiteral(token.to_string()),
        ),

        None => ExportedSymbol::new_error(
            line_position,
            SyntaxTreeError::ExportIncompleteStatement(export_statement_to_string(
                documentation,
                package_local,
                Some(keyword),
            )),
        ),
    }
}

/// Converts the arguments into a single (unfinished) export statement
/// as a string. E.g. `<documentation> pkg fn ...;`.
///
/// The statement is unfinished because this is used to construct
/// errors when the line isn't finished. Duh.
///
/// `documentation` contains the optional documentation of the
/// exported symbol.
///
/// `package_local == true` means `pkg` is a part of the line.
///
/// `keyword` is the type of symbol that's being exported. In the
/// example above it is `fn`.
fn export_statement_to_string(
    documentation: Option<String>,
    package_local: bool,
    keyword: Option<Keyword>,
) -> String {
    match (documentation, package_local, keyword) {
        (None, false, None) => String::new(),
        (None, true, None) => Keyword::Pkg.to_string(),
        (None, false, Some(keyword)) => keyword.to_string(),
        (None, true, Some(keyword)) => format!("{} {}", Keyword::Pkg, keyword),
        (Some(doc), false, None) => doc,
        (Some(doc), true, None) => format!("{doc}\n{}", Keyword::Pkg),
        (Some(doc), false, Some(keyword)) => format!("{doc}\n{keyword}"),
        (Some(doc), true, Some(keyword)) => format!("{doc}\n{} {keyword}", Keyword::Pkg),
    }
}

/// Returns a syntax error describing the fact that there are
/// unexpected tokens after an export line. E.g. `pkg fn fnName
/// unexpected;`.
///
/// `unexpected_tokens` contain all the unexpected tokens.
fn package_trailing_error(unexpected_tokens: VecDeque<Token>) -> ExportedSymbol {
    let first_position = unexpected_tokens.front().unwrap().position.clone();
    let last_position = unexpected_tokens.back().unwrap().position.clone();
    let trailing_position = first_position.merge(last_position);

    let trailing_tokens: Vec<String> = unexpected_tokens
        .into_iter()
        .map(|x| x.to_string())
        .collect();
    let trailing_error = ExportedSymbol::new_error(
        trailing_position,
        SyntaxTreeError::ExportTrailingTokens(trailing_tokens),
    );

    return trailing_error;
}
