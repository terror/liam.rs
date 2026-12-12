use super::*;

#[derive(Debug, Deserialize, PartialEq)]
pub(crate) struct ProjectFrontmatter {
  pub(crate) date: Date,
  pub(crate) image: String,
  pub(crate) lead: String,
  pub(crate) title: String,
  pub(crate) topics: Vec<String>,
}

#[derive(Clone, Serialize, TypedBuilder)]
pub(crate) struct Project {
  pub(crate) date: Date,
  pub(crate) html: String,
  pub(crate) image: String,
  pub(crate) lead: String,
  pub(crate) month: String,
  pub(crate) slug: Slug,
  pub(crate) title: String,
  pub(crate) topics: Vec<String>,
}

impl Project {
  pub(crate) fn load(converter: &Converter, path: &Path) -> Result<Self> {
    let input = fs::read_to_string(path).context(error::Io { path })?;

    let frontmatter = Frontmatter::<ProjectFrontmatter>::parse(&input)?;

    let date = frontmatter.metadata.date;

    Ok(
      Self::builder()
        .date(date)
        .html(converter.run(
          [
            "--math-method=mathjax",
            "--syntax-highlighting",
            "monochrome",
          ],
          frontmatter.content,
        )?)
        .image(frontmatter.metadata.image)
        .lead(frontmatter.metadata.lead)
        .month(format!("{} {}", date.month(), date.year()))
        .slug(Slug(frontmatter.metadata.title.clone()))
        .title(frontmatter.metadata.title)
        .topics(frontmatter.metadata.topics)
        .build(),
    )
  }
}

#[cfg(test)]
mod tests {
  use {super::*, indoc::indoc, time::macros::date};

  #[test]
  fn parse_frontmatter() {
    assert_eq!(
      Frontmatter::<ProjectFrontmatter>::parse(indoc! {
        "
        ---
        title: foo
        date: 2025-03-17
        repo: foo/bar
        topics: ['foo', 'bar']
        lead: foo
        image: foo.png
        ---
        bar
        "
      })
      .unwrap(),
      Frontmatter {
        content: "bar\n",
        metadata: ProjectFrontmatter {
          date: date!(2025 - 03 - 17),
          image: "foo.png".to_string(),
          lead: "foo".to_string(),
          title: "foo".to_string(),
          topics: vec!["foo".to_string(), "bar".to_string()],
        },
      }
    );
  }
}
