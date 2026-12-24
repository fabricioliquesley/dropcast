//! Conversão pela linha de comando, com o mesmo pipeline do app.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use course_pdf::{
    convert, single_docx, CancelToken, Error, LopdfMerger, Overwrite, Report, Request,
    SearchFolders, Settings, Toolchain, Tools,
};

const USAGE: &str =
    "Uso: course-pdf-cli [--config config.toml] [--substituir] entrada.docx saida.pdf";

struct Arguments {
    config: Option<PathBuf>,
    overwrite: Overwrite,
    files: [PathBuf; 2],
}

fn parse(arguments: impl IntoIterator<Item = OsString>) -> Option<Arguments> {
    let mut arguments = arguments.into_iter();
    let (mut config, mut overwrite, mut files) = (None, Overwrite::Forbidden, Vec::new());
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--config") => config = Some(arguments.next()?.into()),
            Some("--substituir") => overwrite = Overwrite::Authorized,
            Some(option) if option.starts_with("--") => return None,
            _ => files.push(PathBuf::from(argument)),
        }
    }
    let files = files.try_into().ok()?;
    Some(Arguments {
        config,
        overwrite,
        files,
    })
}

fn run(arguments: Arguments) -> Result<Report, Error> {
    let cancel = CancelToken::default();
    let [source, destination] = arguments.files;
    let source = single_docx(vec![source])?;
    let settings = match arguments.config {
        Some(path) => Settings::load(&path)?,
        None => Settings::default(),
    };
    let toolchain = Toolchain::locate(&settings, &SearchFolders::from_environment(), &cancel)?;
    let tools = Tools {
        converter: &toolchain.pandoc,
        typesetter: &toolchain.typst,
        merger: &LopdfMerger,
    };
    // Os processos rodam em outra pasta, então caminhos relativos não serviriam.
    let request = Request {
        source: std::path::absolute(&source).unwrap_or(source),
        destination: std::path::absolute(&destination).unwrap_or(destination),
        overwrite: arguments.overwrite,
    };
    let show = |progress| eprintln!("{progress}");
    Ok(convert(&request, &settings, tools, &cancel, &show))
}

fn main() -> ExitCode {
    let Some(arguments) = parse(std::env::args_os().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let outcome = run(arguments).and_then(|report| {
        match report.retained {
            Some(Ok(folder)) => eprintln!("Intermediários: {}", folder.display()),
            Some(Err(error)) => eprintln!("Aviso: {}", error.details()),
            None => {}
        }
        report.outcome
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", error.details());
            ExitCode::FAILURE
        }
    }
}
