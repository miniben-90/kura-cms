//! Functions shared by the migrations.

use sea_orm_migration::{prelude::*, schema::*};

/// Join description: (table, (left column, left table), (right column, right table)).
pub type JoinSpec = (
  &'static str,
  (&'static str, &'static str),
  (&'static str, &'static str),
);

/// Join table `table(left_col, right_col)` with a composite primary key,
/// cascading foreign keys and an index on the second column.
pub fn join_table(
  table: &'static str,
  left: (&'static str, &'static str), // (column, referenced table)
  right: (&'static str, &'static str), // (column, referenced table)
) -> TableCreateStatement {
  Table::create()
    .table(table)
    .if_not_exists()
    .col(integer(left.0))
    .col(integer(right.0))
    .primary_key(Index::create().col(left.0).col(right.0))
    .foreign_key(
      ForeignKey::create()
        .name(format!("fk_{table}_{}", left.0))
        .from(table, left.0)
        .to(left.1, "id")
        .on_delete(ForeignKeyAction::Cascade),
    )
    .foreign_key(
      ForeignKey::create()
        .name(format!("fk_{table}_{}", right.0))
        .from(table, right.0)
        .to(right.1, "id")
        .on_delete(ForeignKeyAction::Cascade),
    )
    .to_owned()
}

/// Index on the second column of a join table (the first one is covered by the primary key).
pub fn join_reverse_index(table: &'static str, right_col: &'static str) -> IndexCreateStatement {
  Index::create()
    .name(format!("idx_{table}_{right_col}"))
    .table(table)
    .col(right_col)
    .to_owned()
}
