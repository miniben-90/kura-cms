use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct Cli {
  #[command(subcommand)]
  pub(crate) command: Option<Commands>,
}

#[derive(Subcommand, Debug, Clone, Default)]
pub enum Commands {
  /// Start the application server
  #[default]
  Serve,
  /// Seed an empty database with example data and the development account (admin@example.com / dev-password-123)
  Seed {
    #[arg(
      long,
      help = "Allow seed in a release build (Docker image): only for a throwaway instance, the account password is public"
    )]
    dev_account: bool,
    #[arg(
      long,
      default_value_t = 0,
      value_parser = clap::value_parser!(u32).range(0..=10_000),
      help = "Also add this many public photos in an album of their own (paging, E2E); rows only, without image files"
    )]
    photos: u32,
  },
  /// Generate a new admin account
  CreateAdmin {
    #[arg(
      long,
      short,
      value_enum,
      value_name = "contact@example",
      help = "email account to connect to the backoffice"
    )]
    email: String,
    #[arg(
      long,
      short,
      value_enum,
      value_name = "Strong Password!",
      help = "Set the password to the account if not defined will use ADMIN_PASSWORD"
    )]
    password: Option<String>,
  },
  /// Change password for a specific account
  SetPassword {
    #[arg(
      long,
      short,
      value_name = "contact@example",
      help = "email account to connect to the backoffice"
    )]
    email: String,
    #[arg(
      long,
      short,
      value_name = "Strong Password!",
      help = "Set the password to the account if not defined will use ADMIN_PASSWORD"
    )]
    password: Option<String>,
  },
}
