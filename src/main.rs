use clap::Parser;

mod command_line;
mod grammar;
mod tokeniser;
mod util;

fn main() -> Result<(), util::CeaseError> {
    let args = command_line::CommandLineArgs::try_parse().map_err(command_line_parse_error)?;

    let tokens = tokeniser::tokeniser::parse_file(&args.file)?;
    let _syntax_tree = grammar::parse_tokens(tokens);

    Ok(())
}

fn command_line_parse_error(error: clap::Error) -> util::CeaseError {
    util::CeaseError::author(
        format!("Cannot parse command line arguments: {error}"),
        util::ErrorLocation::Generic,
    )
}
