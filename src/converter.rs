use super::*;

pub(crate) struct Converter {
  command: &'static str,
}

impl Converter {
  pub(crate) fn new() -> Self {
    Self { command: "pandoc" }
  }

  pub(crate) fn run<I, S>(&self, arguments: I, input: &str) -> Result<String>
  where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
  {
    let mut child = Command::new(self.command)
      .args(["--quiet", "-t", "html"])
      .args(arguments)
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped())
      .spawn()
      .context(error::PandocSpawn)?;

    child
      .stdin
      .take()
      .context(error::PandocStdin)?
      .write_all(input.as_bytes())
      .context(error::PandocWrite)?;

    let output = child.wait_with_output().context(error::PandocWait)?;

    ensure!(
      output.status.success(),
      error::PandocFailed {
        stderr: String::from_utf8(output.stderr)
          .context(error::PandocUtf8)?
          .trim_end(),
      }
    );

    String::from_utf8(output.stdout).context(error::PandocUtf8)
  }
}
