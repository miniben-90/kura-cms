//! Pagination and sorting shared by every list.

use sea_orm::{
  ColumnTrait, ConnectionTrait, EntityTrait, Iden, Order, PaginatorTrait, QueryOrder, Select,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::{AppError, AppResult};

pub const DEFAULT_PER_PAGE: u64 = 50;
pub const MAX_PER_PAGE: u64 = 200;
/// Highest page number accepted (beyond: this page, empty). Without a bound, `?page=18446744073709551615`
/// overflows the offset computation (`page_size * page` in SeaORM): panic in debug, wrapped offset in release.
pub const MAX_PAGE: u64 = 1_000_000;

/// Pagination parameters (`?page=2&per_page=20`).
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageParams {
  /// Page number, starting at 1 (default: 1).
  pub page: Option<u64>,
  /// Items per page, from 1 to 200 (default: 50).
  pub per_page: Option<u64>,
}

impl PageParams {
  pub fn resolve(&self) -> (u64, u64) {
    (
      self.page.unwrap_or(1).clamp(1, MAX_PAGE),
      self
        .per_page
        .unwrap_or(DEFAULT_PER_PAGE)
        .clamp(1, MAX_PER_PAGE),
    )
  }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PageMeta {
  pub page: u64,
  pub per_page: u64,
  pub total: u64,
  pub total_pages: u64,
}

/// Envelope of every list: `{ "data": [...], "meta": {...} }`.
#[derive(Debug, Serialize, ToSchema)]
pub struct Page<T> {
  pub data: Vec<T>,
  pub meta: PageMeta,
}

/// Runs a paginated query and converts each row.
pub async fn fetch_page<E, C, T>(
  select: Select<E>,
  db: &C,
  params: &PageParams,
  map: impl FnMut(E::Model) -> T,
) -> AppResult<Page<T>>
where
  E: EntityTrait,
  C: ConnectionTrait,
  E::Model: Send + Sync,
{
  let (page, per_page) = params.resolve();
  let paginator = select.paginate(db, per_page);
  let total = paginator.num_items().await?;
  let data = paginator
    .fetch_page(page - 1)
    .await?
    .into_iter()
    .map(map)
    .collect();
  Ok(Page {
    data,
    meta: PageMeta {
      page,
      per_page,
      total,
      total_pages: total.div_ceil(per_page),
    },
  })
}

/// Reads `?sort=field` or `?sort=-field` (descending) from an allow list.
pub fn parse_sort<C: Copy>(
  raw: Option<&str>,
  allowed: &[(&str, C)],
  default: (C, Order),
) -> AppResult<(C, Order)> {
  let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
    return Ok(default);
  };
  let (name, order) = match raw.strip_prefix('-') {
    Some(rest) => (rest, Order::Desc),
    None => (raw, Order::Asc),
  };
  allowed
    .iter()
    .find(|(n, _)| *n == name)
    .map(|(_, c)| (*c, order))
    .ok_or_else(|| {
      let names: Vec<_> = allowed.iter().map(|(n, _)| *n).collect();
      AppError::BadRequest(format!(
        "unknown sort \"{name}\" (values: {})",
        names.join(", ")
      ))
    })
}

/// Applies the sort, then the primary key (stable order across pages).
pub fn apply_sort<E: EntityTrait>(
  select: Select<E>,
  (col, order): (E::Column, Order),
  pk: E::Column,
) -> Select<E>
where
  E::Column: ColumnTrait + Iden,
{
  select.order_by(col, order).order_by_asc(pk)
}

/// `lower(col) LIKE %needle%`, case-insensitive, with `%` and `_` escaped.
pub fn contains_ci<C: ColumnTrait>(col: C, needle: &str) -> sea_orm::sea_query::SimpleExpr {
  use sea_orm::sea_query::{Expr, ExprTrait, Func, LikeExpr};
  let escaped = needle
    .to_lowercase()
    .replace('\\', "\\\\")
    .replace('%', "\\%")
    .replace('_', "\\_");
  Expr::expr(Func::lower(Expr::col(col))).like(LikeExpr::new(format!("%{escaped}%")).escape('\\'))
}

/// Rejects a text that is too long (400).
pub fn check_len(field: &str, value: Option<&str>, max: usize) -> AppResult<()> {
  if value.is_some_and(|v| v.chars().count() > max) {
    return Err(AppError::BadRequest(format!(
      "{field}: {max} characters maximum"
    )));
  }
  Ok(())
}
