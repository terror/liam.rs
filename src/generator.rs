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
        environment.render("posts.html", context! { posts => posts })?,
      ),
      (
        PathBuf::from("docs/index.html"),
        environment.render(
          "index.html",
          context! {
            posts => posts.iter().take(3).cloned().collect::<Vec<Post>>(),
            projects => projects.iter().take(3).cloned().collect::<Vec<_>>(),
          },
        )?,
      ),
      (
        PathBuf::from("docs/projects/index.html"),
        environment
          .render("projects.html", context! { projects => projects })?,
      ),
      (
        PathBuf::from("docs/index.xml"),
        environment.render("rss.xml", context! { posts => posts })?,
      ),
    ];

    for post in &posts {
      pages.push((
        Path::new("docs/posts")
          .join(post.slug.to_string())
          .join("index.html"),
        environment.render("post.html", context! { post => post })?,
      ));
    }

    fs::remove_dir_all("docs/posts").or_else(|error| {
      if error.kind() == io::ErrorKind::NotFound {
        Ok(())
      } else {
        Err(error)
      }
    })?;

    for (path, content) in pages {
      if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
      }

      fs::write(path, content)?;
    }

    Ok(())
  }
}
