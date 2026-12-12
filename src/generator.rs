use super::*;

pub(crate) struct Generator {
  loader: Loader,
}

impl Generator {
  pub(crate) fn new() -> Self {
    Self {
      loader: Loader::new(),
    }
  }

  pub(crate) fn run(&self) -> Result {
    let environment = Environment::new()?;

    let (posts, projects) = (self.loader.posts()?, self.loader.projects()?);

    let mut pages = vec![
      (
        PathBuf::from("docs/posts/index.html"),
        environment
          .render("posts.html", context! { posts => Serde(&posts) })?,
      ),
      (
        PathBuf::from("docs/index.html"),
        environment.render(
          "index.html",
          context! {
            posts => Serde(posts.iter().take(3).collect::<Vec<_>>()),
            projects => Serde(projects.iter().take(3).collect::<Vec<_>>()),
          },
        )?,
      ),
      (
        PathBuf::from("docs/projects/index.html"),
        environment
          .render("projects.html", context! { projects => Serde(&projects) })?,
      ),
      (
        PathBuf::from("docs/index.xml"),
        environment.render("rss.xml", context! { posts => Serde(&posts) })?,
      ),
    ];

    for post in &posts {
      pages.push((
        Path::new("docs/posts")
          .join(post.slug.to_string())
          .join("index.html"),
        environment.render("post.html", context! { post => Serde(post) })?,
      ));
    }

    fs::remove_dir_all("docs/posts")
      .or_else(|error| {
        if error.kind() == io::ErrorKind::NotFound {
          Ok(())
        } else {
          Err(error)
        }
      })
      .context(error::Io { path: "docs/posts" })?;

    for (path, content) in pages {
      if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context(error::Io { path: parent })?;
      }

      fs::write(&path, content).context(error::Io { path })?;
    }

    Ok(())
  }
}
