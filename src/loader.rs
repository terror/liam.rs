use super::*;

pub(crate) struct Loader {
  converter: Converter,
  posts: PathBuf,
  projects: PathBuf,
}

impl Loader {
  fn markdown_files(directory: &Path) -> Result<Vec<PathBuf>> {
    Ok(
      fs::read_dir(directory)
        .context(error::Io { path: directory })?
        .map(|entry| Ok(entry.context(error::Io { path: directory })?.path()))
        .collect::<Result<Vec<PathBuf>>>()?
        .into_iter()
        .filter(|path| path.extension() == Some(OsStr::new("md")))
        .collect(),
    )
  }

  pub(crate) fn new() -> Self {
    Self {
      converter: Converter::new(),
      posts: PathBuf::from("posts"),
      projects: PathBuf::from("projects"),
    }
  }

  pub(crate) fn posts(&self) -> Result<Vec<Post>> {
    let mut posts = Self::markdown_files(&self.posts)?
      .into_par_iter()
      .map(|path| {
        Post::load(&self.converter, &path).context(error::LoadPost { path })
      })
      .collect::<Result<Vec<Post>>>()?;

    posts.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.path.cmp(&b.path)));

    Ok(posts)
  }

  pub(crate) fn projects(&self) -> Result<Vec<Project>> {
    let mut projects = Self::markdown_files(&self.projects)?
      .into_par_iter()
      .map(|path| {
        Project::load(&self.converter, &path)
          .context(error::LoadProject { path })
      })
      .collect::<Result<Vec<Project>>>()?;

    projects
      .sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.title.cmp(&b.title)));

    Ok(projects)
  }
}

#[cfg(test)]
mod tests {
  use {super::*, tempfile::TempDir};

  #[test]
  fn load_errors_include_path() {
    let tempdir = TempDir::new().unwrap();

    fs::write(tempdir.path().join("foo.md"), "bar").unwrap();

    let loader = Loader {
      converter: Converter::new(),
      posts: tempdir.path().into(),
      projects: tempdir.path().into(),
    };

    let path = tempdir.path().join("foo.md");

    assert_eq!(
      loader
        .posts()
        .err()
        .unwrap()
        .iter_chain()
        .map(ToString::to_string)
        .collect::<Vec<String>>(),
      [
        format!("failed to load post `{}`", path.display()),
        "missing front matter".into(),
      ],
    );

    assert_eq!(
      loader
        .projects()
        .err()
        .unwrap()
        .iter_chain()
        .map(ToString::to_string)
        .collect::<Vec<String>>(),
      [
        format!("failed to load project `{}`", path.display()),
        "missing front matter".into(),
      ],
    );
  }

  #[test]
  fn markdown_files() {
    let tempdir = TempDir::new().unwrap();

    fs::write(tempdir.path().join("foo.md"), "").unwrap();
    fs::write(tempdir.path().join(".foo.md.swp"), "").unwrap();
    fs::write(tempdir.path().join(".DS_Store"), "").unwrap();

    assert_eq!(
      Loader::markdown_files(tempdir.path()).unwrap(),
      [tempdir.path().join("foo.md")],
    );
  }
}
