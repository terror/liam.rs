use super::*;

pub(crate) struct Environment {
  environment: minijinja::Environment<'static>,
}

impl Environment {
  pub(crate) fn new() -> Result<Self> {
    let mut environment = minijinja::Environment::new();

    environment.set_syntax(
      SyntaxConfig::builder()
        .keep_trailing_newline(true)
        .build()
        .context(error::TemplateSyntax)?,
    );

    for (name, path) in [
      ("base.html", "templates/base.html.j2"),
      ("footer.html", "templates/footer.html.j2"),
      ("index.html", "templates/index.html.j2"),
      ("intro.html", "templates/intro.html.j2"),
      ("post.html", "templates/post.html.j2"),
      ("posts.html", "templates/posts.html.j2"),
      ("projects.html", "templates/projects.html.j2"),
      ("rss.xml", "templates/rss.xml.j2"),
    ] {
      environment
        .add_template_owned(
          name,
          fs::read_to_string(path).context(error::Io { path })?,
        )
        .context(error::TemplateAdd { name })?;
    }

    Ok(Self { environment })
  }

  pub(crate) fn render<T: Serialize>(
    &self,
    name: &str,
    context: T,
  ) -> Result<String> {
    self
      .environment
      .get_template(name)
      .and_then(|template| template.render(Serde(context)))
      .context(error::TemplateRender { name })
  }
}
