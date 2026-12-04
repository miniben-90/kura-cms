use api::routes;
use clap::{Parser, ValueEnum};
use std::io::Write;
use std::path::PathBuf;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct OpenApiCli {
  #[arg(long, short, value_enum, value_name = "json|yaml", default_value_t = OpenApiFormat::Json)]
  format: OpenApiFormat,
  #[arg(
    long,
    short,
    value_name = "PATH",
    help = "Path where the generated openapi documentation will be saved"
  )]
  output: Option<PathBuf>,
}

#[derive(ValueEnum, Debug, Clone, Default)]
pub enum OpenApiFormat {
  /// Generate openapi documentation into json format
  #[default]
  Json,
  /// Generate openapi documentation into yaml format
  Yaml,
}

fn main() -> anyhow::Result<()> {
  let cli = OpenApiCli::parse();

  let openapi = routes::openapi();
  let result = match cli.format {
    OpenApiFormat::Json => openapi.to_pretty_json()?,
    OpenApiFormat::Yaml => openapi.to_yaml()?,
  };
  if let Some(file_path) = cli.output {
    let mut file = std::fs::OpenOptions::new()
      .write(true)
      .truncate(true)
      .create(true)
      .open(&file_path)?;
    file.write_all(result.as_bytes())?;
    println!("Openapi updated to {:#?}", file_path.display());
  } else {
    println!("{}", result);
  }
  Ok(())
}
