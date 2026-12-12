use super::*;

#[derive(Debug, Snafu)]
#[snafu(context(suffix(false)), visibility(pub(crate)))]
pub(crate) enum Error {
  #[snafu(display("failed to bind listener to port {port}"))]
  BindListener {
    backtrace: Option<Backtrace>,
    port: u16,
    source: io::Error,
  },
  #[snafu(display("invalid front matter"))]
  FrontmatterInvalid {
    backtrace: Option<Backtrace>,
    source: serde_yaml::Error,
  },
  #[snafu(display("missing front matter"))]
  FrontmatterMissing { backtrace: Option<Backtrace> },
  #[snafu(display("unclosed front matter"))]
  FrontmatterUnclosed { backtrace: Option<Backtrace> },
  #[snafu(display("I/O error at `{}`", path.display()))]
  Io {
    backtrace: Option<Backtrace>,
    path: PathBuf,
    source: io::Error,
  },
  #[snafu(display("failed to load post `{}`", path.display()))]
  LoadPost {
    backtrace: Option<Backtrace>,
    path: PathBuf,
    #[snafu(source(from(Error, Box::new)))]
    source: Box<Error>,
  },
  #[snafu(display("failed to load project `{}`", path.display()))]
  LoadProject {
    backtrace: Option<Backtrace>,
    path: PathBuf,
    #[snafu(source(from(Error, Box::new)))]
    source: Box<Error>,
  },
  #[snafu(display("pandoc failed: {stderr}"))]
  PandocFailed {
    backtrace: Option<Backtrace>,
    stderr: String,
  },
  #[snafu(display("failed to spawn pandoc"))]
  PandocSpawn {
    backtrace: Option<Backtrace>,
    source: io::Error,
  },
  #[snafu(display("failed to open pandoc stdin"))]
  PandocStdin { backtrace: Option<Backtrace> },
  #[snafu(display("pandoc output is not valid UTF-8"))]
  PandocUtf8 {
    backtrace: Option<Backtrace>,
    source: FromUtf8Error,
  },
  #[snafu(display("failed to wait for pandoc"))]
  PandocWait {
    backtrace: Option<Backtrace>,
    source: io::Error,
  },
  #[snafu(display("failed to write to pandoc stdin"))]
  PandocWrite {
    backtrace: Option<Backtrace>,
    source: io::Error,
  },
  #[snafu(display("post path has no filename"))]
  PostFilenameMissing { backtrace: Option<Backtrace> },
  #[snafu(display("post filename is not valid UTF-8"))]
  PostFilenameUnicode { backtrace: Option<Backtrace> },
  #[snafu(display("failed to format RSS date"))]
  RssDate {
    backtrace: Option<Backtrace>,
    source: time::error::Format,
  },
  #[snafu(display("server failed"))]
  Serve {
    backtrace: Option<Backtrace>,
    source: io::Error,
  },
  #[snafu(display("failed to build server runtime"))]
  ServerRuntime {
    backtrace: Option<Backtrace>,
    source: io::Error,
  },
  #[snafu(display("failed to add template `{name}`"))]
  TemplateAdd {
    backtrace: Option<Backtrace>,
    name: String,
    source: minijinja::Error,
  },
  #[snafu(display("failed to render template `{name}`"))]
  TemplateRender {
    backtrace: Option<Backtrace>,
    name: String,
    source: minijinja::Error,
  },
  #[snafu(display("invalid template syntax"))]
  TemplateSyntax {
    backtrace: Option<Backtrace>,
    source: minijinja::Error,
  },
  #[snafu(display("failed to watch `{}`", path.display()))]
  Watch {
    backtrace: Option<Backtrace>,
    path: PathBuf,
    source: notify::Error,
  },
  #[snafu(display("watcher channel disconnected"))]
  WatchDisconnected { backtrace: Option<Backtrace> },
  #[snafu(display("watch error"))]
  WatchEvent {
    backtrace: Option<Backtrace>,
    source: notify::Error,
  },
  #[snafu(display("failed to create watcher"))]
  WatcherCreate {
    backtrace: Option<Backtrace>,
    source: notify::Error,
  },
}

impl Error {
  pub(crate) fn report(&self) {
    eprintln!("{} {self}", Style::stdout().apply(RED, "error:"));

    let causes = self
      .iter_chain()
      .skip(1)
      .collect::<Vec<&dyn std::error::Error>>();

    for (i, cause) in causes.iter().enumerate() {
      eprintln!(
        "       {}─ {cause}",
        if i == causes.len() - 1 { '└' } else { '├' }
      );
    }

    if let Some(backtrace) = ErrorCompat::backtrace(self)
      && backtrace.status() == BacktraceStatus::Captured
    {
      eprintln!();
      eprintln!("backtrace:");
      eprintln!("{backtrace}");
    }
  }
}
