//! Administration commands: `create-admin`, `set-password`.
//!
//! They replace Koken's web installer. The password is read from the `ADMIN_PASSWORD`
//! environment variable, otherwise from the first line of standard input
//! (`echo "…" | cargo run -- create-admin --email moi@exemple.fr`).

use std::io::{self, BufRead};

use anyhow::{Context, bail};
use sea_orm::DatabaseConnection;

use crate::auth::{password, service};

fn read_password(password: &Option<String>) -> anyhow::Result<String> {
  if let Some(p) = password {
    return Ok(p.to_string());
  }
  if let Ok(p) = std::env::var("ADMIN_PASSWORD") {
    return Ok(p);
  }
  eprintln!("Password (one line on standard input):");
  let mut line = String::new();
  io::stdin().lock().read_line(&mut line)?;
  let line = line.trim_end_matches(['\r', '\n']).to_owned();
  if line.is_empty() {
    bail!("no password provided (ADMIN_PASSWORD variable or standard input)");
  }
  Ok(line)
}

pub async fn create_admin(
  db: &DatabaseConnection,
  email: &str,
  password: &Option<String>,
) -> anyhow::Result<()> {
  let pw = read_password(password)?;
  let user = service::create_user(db, email, &pw)
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;
  println!("Account created: {} (id {})", user.email, user.id);
  Ok(())
}

pub async fn set_password(
  db: &DatabaseConnection,
  email: &str,
  password: &Option<String>,
) -> anyhow::Result<()> {
  let user = service::find_user_by_email(db, email)
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?
    .with_context(|| format!("no account for {email}"))?;

  let pw = read_password(password)?;
  service::validate_password(&pw).map_err(|e| anyhow::anyhow!("{e}"))?;
  let hash = password::hash_password_async(pw).await?;
  service::set_password_hash(db, user.id, hash)
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;
  println!("Password updated for {}", user.email);
  Ok(())
}
