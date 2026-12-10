use super::*;

pub(crate) struct Server {
  port: u16,
  style: Style,
}

impl Server {
  fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
      Some("css") => "text/css; charset=utf-8",
      Some("html") => "text/html; charset=utf-8",
      Some("ico") => "image/x-icon",
      Some("js") => "application/javascript; charset=utf-8",
      Some("png") => "image/png",
      Some("svg") => "image/svg+xml",
      Some("webmanifest") => "application/manifest+json",
      Some("xml") => "application/rss+xml; charset=utf-8",
      _ => "application/octet-stream",
    }
  }

  pub(crate) fn new(port: u16) -> Self {
    Self {
      port,
      style: Style::stdout(),
    }
  }

  pub(crate) fn serve(self) -> Result {
    let start = Instant::now();

    Generator::new().run()?;

    println!(
      "{} generated site in {}ms",
      self
        .style
        .apply(GREEN, self.style.apply(BOLD, "[generate]")),
      start.elapsed().as_millis()
    );

    let live_reload = LiveReloadLayer::new();

    let reloader = live_reload.reloader();

    thread::spawn(move || {
      if let Err(error) = Watcher::new(reloader).watch() {
        eprintln!("{} {error}", Style::stdout().apply(RED, "error:"));
        process::exit(1);
      }
    });

    Runtime::new()?.block_on(self.serve_http(live_reload))
  }

  async fn serve_http(self, live_reload: LiveReloadLayer) -> Result {
    let app = Router::new()
      .fallback(get(Self::static_file))
      .layer(live_reload);

    let listener = TcpListener::bind(("127.0.0.1", self.port)).await?;

    println!(
      "{} http://127.0.0.1:{}",
      self.style.apply(CYAN, self.style.apply(BOLD, "[server]")),
      self.port
    );

    axum::serve(listener, app).await?;

    Ok(())
  }

  async fn static_file(OriginalUri(uri): OriginalUri) -> Response {
    let file = match Self::static_path(uri.path()) {
      Ok(file) => file,
      Err(error) => {
        return (StatusCode::BAD_REQUEST, error.to_string()).into_response();
      }
    };

    let body = match tokio::fs::read(&file).await {
      Ok(body) => body,
      Err(error) if error.kind() == io::ErrorKind::NotFound => {
        return (StatusCode::NOT_FOUND, "not found").into_response();
      }
      Err(error) => {
        return (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
          .into_response();
      }
    };

    ([(header::CONTENT_TYPE, Self::content_type(&file))], body).into_response()
  }

  fn static_path(path: &str) -> Result<PathBuf> {
    let path = path
      .split_once('?')
      .map_or(path, |(path, _query)| path)
      .trim_start_matches('/');

    let path = percent_decode_str(path).decode_utf8()?;

    ensure!(
      !path.split('/').any(|component| component == ".."),
      "invalid path"
    );

    let path = if path.is_empty() {
      PathBuf::from("docs/index.html")
    } else {
      Path::new("docs").join(&*path)
    };

    if path.is_dir() {
      Ok(path.join("index.html"))
    } else {
      Ok(path)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn static_path() {
    assert_eq!(
      Server::static_path("/foo%20bar").unwrap(),
      Path::new("docs/foo bar"),
    );

    assert_eq!(
      Server::static_path("/%2e%2e/foo").unwrap_err().to_string(),
      "invalid path",
    );

    assert_eq!(
      Server::static_path("/%ff").unwrap_err().to_string(),
      "invalid utf-8 sequence of 1 bytes from index 0"
    );
  }
}
