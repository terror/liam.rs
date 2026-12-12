use super::*;

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub(crate) enum Error {
  #[snafu(display("failed to build HTTP client"))]
  ClientBuild {
    backtrace: Option<Backtrace>,
    source: reqwest::Error,
  },
  #[snafu(display("file not found: `{}`", path.display()))]
  FileNotFound {
    backtrace: Option<Backtrace>,
    path: PathBuf,
  },
  #[snafu(display("I/O error at `{}`", path.display()))]
  Io {
    backtrace: Option<Backtrace>,
    path: PathBuf,
    source: io::Error,
  },
  #[snafu(display("no markdown files provided"))]
  NoFilesProvided { backtrace: Option<Backtrace> },
  #[snafu(display("no markdown files to check"))]
  NoFilesToCheck { backtrace: Option<Backtrace> },
  #[snafu(display("root directory does not exist: `{}`", path.display()))]
  RootMissing {
    backtrace: Option<Backtrace>,
    path: PathBuf,
  },
}
