use super::*;

macro_rules! is_token {
    ( $token:expr, $token_kind:ident ) => {
        match &$token.kind {
            TokenKind::$token_kind(_) => true,
            _ => false,
        }
    };

    ( $token:expr, $token_kind:ident, $which_kind:ident ) => {
        match $token.kind {
            TokenKind::$token_kind(ref value) => match value {
                $token_kind::$which_kind => true,
                _ => false,
            },
            _ => false,
        }
    };
}

/// Reports whether the first token in a vector of tokens matches a given
/// [`TokenKind`]. The vector is never mutated.
///
/// # Examples
///
/// ```rust
/// let tokens = vec![token1, token2];
/// is_token!(tokens, String); // Matches TokenKind::String
/// is_token!(tokens, Symbol); // Matches any TokenKind::Symbol
/// is_token!(tokens, Symbol, Equals); // Matches TokenKind::Symbol(Symbol::Equals)
/// ```
///
/// Empty vectors return `false`.
macro_rules! first_is_token {
    ( $tokens:expr, $token_kind:ident ) => {
        match $tokens.get(0) {
            None => false,
            Some(token) => is_token!(token, $token_kind),
        }
    };

    ( $tokens:expr, $token_kind:ident, $which_kind:ident ) => {
        match $tokens.get(0) {
            None => false,
            Some(token) => is_token!(token, $token_kind, $which_kind),
        }
    };
}

/// Extracts the inner value and position of the first token in a token
/// `VecDequeue` if it matches the given [`TokenKind`]. In such a case, the
/// first token of the vector is removed from the vector. If the first token
/// doesn't match the token kind, the vector isn't mutated.
///
/// # Examples
///
/// ```rust
/// let tokens = vec![token1, token2];
/// let extracted: Some((char, Position)) = from_first_token(tokens, Char);
/// // extracted is now either None (if the first token isn't a Char)
/// // or (inner_value, token_position).
/// ```
macro_rules! from_first_token {
    ( $tokens:expr, $token_kind:ident ) => {
        if first_is_token!($tokens, $token_kind) {
            let token = $tokens.pop_front().unwrap();
            if let TokenKind::$token_kind(value) = token.kind {
                Some((value, token.position))
            } else {
                unreachable!("This makes no sense. Sorry for the bug.");
            }
        } else {
            None
        }
    };
}

/// Like [`from_token`], but unwraps the result.
macro_rules! extract_first_token {
    ( $tokens:expr, $token_kind:ident ) => {
        from_first_token!($tokens, $token_kind).expect("Token of an unexpected kind")
    };
}

/// Extracts the inner value of the token.
///
/// # Examples
///
/// ```rust
/// let extracted: Some((char, Position)) = from_token(token, Char);
/// ```
macro_rules! from_token {
    ( $token:expr, $token_kind:ident) => {
        if is_token!($token, $token_kind) {
            if let TokenKind::$token_kind(value) = $token.kind {
                Some((value, $token.position))
            } else {
                unreachable!("This makes no sense. Sorry for the bug.")
            }
        } else {
            None
        }
    };
}

macro_rules! extract_token {
    ( $token:expr, $token_kind:ident) => {
        from_token!($token, $token_kind).expect("Token of an unexpected kind")
    };
}

pub(super) use extract_first_token;
pub(super) use extract_token;
pub(super) use first_is_token;
pub(super) use from_first_token;
pub(super) use from_token;
pub(super) use is_token;

/// Represents a line as read by [`read_til_semicolon`].
pub(super) enum Line {
    Empty,
    NoSemicolon {
        tokens: VecDeque<Token>,
        position: Position,
    },
    Semicolon {
        tokens: VecDeque<Token>,
        line_position: Position,
    },
}

/// Reads from `tokens` until either a semicolon is found of the tokens run
/// out. Returns the tokens as a [`Line`]. The semicolon is *not* a part of
/// the returned list of tokens.
///
/// If no tokens are given, [`Line::Empty`] is returned. If there is no
/// semicolon in the file, returns [`Line::NoSemicolon`]. Otherwise, returns
/// [`Line::Semicolon`] which contains the tokens of the line and their
/// overall position.
pub(super) fn read_til_semicolon(tokens: &mut VecDeque<Token>) -> Line {
    let mut ret_tokens = VecDeque::new();

    let first_token = match tokens.pop_front() {
        None => return Line::Empty,
        Some(token) => token,
    };

    let start_position = first_token.position.clone();

    if is_token!(first_token, Symbol, Semicolon) {
        return Line::Semicolon {
            tokens: ret_tokens,
            line_position: start_position,
        };
    }

    ret_tokens.push_back(first_token);
    let mut end_position = start_position.clone();

    loop {
        let token = match tokens.pop_front() {
            Some(token) => token,
            None => {
                return Line::NoSemicolon {
                    tokens: ret_tokens,
                    position: start_position.merge(end_position),
                };
            }
        };

        end_position = token.position.clone();

        if !is_token!(token, Symbol, Semicolon) {
            ret_tokens.push_back(token);
            continue;
        }

        return Line::Semicolon {
            tokens: ret_tokens,
            line_position: start_position.merge(end_position),
        };
    }
}
