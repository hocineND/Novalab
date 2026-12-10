# 1.2 consolidated validation gate

Status: pending execution. Run Windows native build workflow on feature/1.2 with validation_only=true and trusted self-hosted runner where available. It generates lockfile, checks all targets and executes tests; no release. Alternatively locally: cargo generate-lockfile; cargo check --locked --all-targets; cargo test --locked.

Required: schema upgrade matrix through 52, schema-51 complete bundle extraction without changing source, digital folder roundtrip with empty directories, manifest/registry mismatch rejection, SQLite-only rollback rejection when assets exist, interrupted import recovery, duplicate and role scope checks. Manual Windows checks: touch and drag/drop, theme accents, narrow settings, authentication, inbox and association, export, backup/recovery. Test with fictitious cases only. Fix failures and repeat; merge only after passing, then validate main. No 1.3 implementation yet.
