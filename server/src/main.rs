//! Binary entry point. All the logic lives in the `api` crate.

fn main() -> anyhow::Result<()> {
  api::start()
}
