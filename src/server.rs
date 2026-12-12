use super::*;

pub(crate) struct Server {
  port: u16,
  style: Style,
}

impl Server {
  pub(crate) fn new(port: u16) -> Self {
    Self {
      port,
      style: Style::stdout(),
    }
  }

  fn router(root: &Path) -> Router {
    Router::new()
      .fallback_service(
        ServeDir::new(root)
          .not_found_service((|| async { Html("not found") }).into_service()),
      )
      .layer(SetResponseHeaderLayer::overriding(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
      ))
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
        error.report();
        process::exit(1);
      }
    });

    Runtime::new()
      .context(error::ServerRuntime)?
      .block_on(self.serve_http(live_reload))
  }

  async fn serve_http(self, live_reload: LiveReloadLayer) -> Result {
    let app = Self::router(Path::new("docs")).layer(live_reload);

    let listener = TcpListener::bind(("127.0.0.1", self.port))
      .await
      .context(error::BindListener { port: self.port })?;

    println!(
      "{} http://127.0.0.1:{}",
      self.style.apply(CYAN, self.style.apply(BOLD, "[server]")),
      self.port
    );

    axum::serve(listener, app).await.context(error::Serve)?;

    Ok(())
  }
}

#[cfg(test)]
mod tests {
  use {
    super::*,
    axum::{
      body::Body,
      http::{Request, StatusCode},
    },
    tempfile::TempDir,
    tower::ServiceExt,
  };

  #[test]
  fn not_found() {
    let tempdir = TempDir::new().unwrap();

    let response = Runtime::new()
      .unwrap()
      .block_on(
        Server::router(tempdir.path())
          .oneshot(Request::get("/foo").body(Body::empty()).unwrap()),
      )
      .unwrap();

    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    assert_eq!(
      response.headers()[header::CONTENT_TYPE],
      "text/html; charset=utf-8"
    );

    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
  }
}
