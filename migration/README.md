# FloatCTF migrations

Applies **base** (`src/sql/init/`) and **AWD** (`src/sql/awd/`) schema SQL through
SeaORM migration history. SQL files remain the source of truth — this crate only
orchestrates them.

## Commands

```bash
export DATABASE_URL=postgres://user:pass@localhost:5432/floatctf

# from src/floatctf-api/migration
cargo run -- up       # apply pending migrations
cargo run -- status   # list applied / pending
cargo run -- check    # verify expected tables exist
```

Or from the API crate root if using a workspace member:

```bash
cargo run -p floatctf-migration -- up
```

## Migration set

| Version | Source |
|---------|--------|
| `m0001_base_schema` | `src/sql/init/01-up.sql` |
| `m0002_base_extensions` | `02-index.sql`, `03-triggers.sql`, `04-init.sql` |
| `m0100_awd_schema` | `src/sql/awd/01` … `06` |

## Notes

- **Stage 1**: Docker `initdb` mounts may still apply base SQL; AWD was manual.
  Prefer running this migrator on new environments so AWD is never skipped.
- **Existing databases**: if tables already exist but `seaql_migrations` is empty,
  either baseline migration rows after `check`, or use a fresh DB for migration E2E.
- **Entity regen** (after schema changes):

  ```bash
  sea-orm-cli generate entity -o src/entity --with-serde both \
    --enum-extra-attributes 'serde(rename_all = "snake_case")'
  ```
