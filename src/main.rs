use {
  arguments::Arguments,
  axum::{
    Router,
    handler::HandlerWithoutStateExt,
    http::{HeaderValue, header},
    response::Html,
  },
  clap::Parser,
  converter::Converter,
  environment::Environment,
  error::Error,
  frontmatter::Frontmatter,
  generator::Generator,
  loader::Loader,
  minijinja::{context, syntax::SyntaxConfig, value::Serde},
  notify::{EventKind, RecursiveMode},
  post::Post,
  project::Project,
  rayon::prelude::*,
  serde::{Deserialize, Serialize, Serializer},
  server::Server,
  slug::Slug,
  snafu::{ErrorCompat, OptionExt, ResultExt, Snafu, ensure},
  std::{
    backtrace::{Backtrace, BacktraceStatus},
    collections::BTreeSet,
    env,
    ffi::OsStr,
    fmt::{self, Display, Formatter},
    fs,
    io::{self, IsTerminal, Write},
    iter,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    string::{FromUtf8Error, String},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
  },
  style::{BOLD, CYAN, DIM, GREEN, RED, Style, YELLOW},
  subcommand::Subcommand,
  time::{Date, format_description::FormatItem, macros::format_description},
  tokio::{net::TcpListener, runtime::Runtime},
  tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer},
  tower_livereload::{LiveReloadLayer, Reloader},
  typed_builder::TypedBuilder,
  watcher::Watcher,
};

mod arguments;
mod converter;
mod environment;
mod error;
mod frontmatter;
mod generator;
mod loader;
mod post;
mod project;
mod server;
mod slug;
mod style;
mod subcommand;
mod watcher;

type Result<T = (), E = Error> = std::result::Result<T, E>;

fn main() {
  if let Err(error) = Arguments::parse().run() {
    error.report();
    process::exit(1);
  }
}
