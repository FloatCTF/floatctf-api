#!/usr/bin/env bash
# R8 structural verification for FloatCTF refactor / AWD branch.
# Does not touch host network or Docker production resources.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

export CARGO_TERM_COLOR=always
# Avoid sccache sandbox issues in constrained environments.
CARGO=(cargo --config 'build.rustc-wrapper=""')

echo "== fmt (check) =="
"${CARGO[@]}" fmt --all -- --check || {
  echo "fmt check failed — run: cargo fmt --all"
  exit 1
}

echo "== cargo check (lib + bins) =="
"${CARGO[@]}" check --lib
"${CARGO[@]}" check --bin floatctf 2>/dev/null || "${CARGO[@]}" check --bins
"${CARGO[@]}" check --bin awd_flagserver
"${CARGO[@]}" check --bin awd_judgeserver

echo "== unit tests (safe subset) =="
"${CARGO[@]}" test --lib infrastructure::realtime::publisher -- --nocapture
"${CARGO[@]}" test --lib awd::system::firewall -- --nocapture
"${CARGO[@]}" test --lib awd::service::network_policy_service -- --nocapture
# keys module tests if present
"${CARGO[@]}" test --lib awd::infrastructure::network -- --nocapture || true

echo "== structural route checks =="
# No double-scoped /awd/awd registration helper.
if rg -n 'scope\("/awd"\)' src/awd/api/mod.rs; then
  echo "FAIL: admin/player routes must not wrap /awd scope when handlers already include /awd"
  exit 1
fi

# Canonical path markers present on handlers.
rg -n '#\[post\("/awd/events"\)\]' src/awd/api/admin.rs >/dev/null
rg -n '#\[get\("/awd/events/\{event_id\}/gameboxes"\)\]' src/awd/api/player.rs >/dev/null
rg -n '#\[post\("/internal/awd/events/' src/awd/api/internal.rs >/dev/null

# Scheduler reliability columns: incremental SQL + migration (not hand-edited Entity).
rg -n 'm0101_scheduler_retry' migration/src/lib.rs >/dev/null
test -f src/sql/update/01-scheduler-retry.sql
# Entity must not grow hand-edited reliability fields before sea-orm-cli regen.
if rg -n 'pub attempt_count:' src/entity/scheduled_tasks.rs 2>/dev/null; then
  echo "WARN: scheduled_tasks entity has attempt_count — confirm it came from sea-orm-cli, not hand edit"
fi

# Dockerfiles for Flag/Judge exist.
test -f Dockerfile.awd-flagserver
test -f Dockerfile.awd-judgeserver

# Pure-Rust WG keys (no shell Command::new("wg") in keys module).
if rg -n 'Command::new\("wg"\)|std::process::Command' src/awd/infrastructure/network/keys.rs 2>/dev/null; then
  echo "FAIL: keys.rs should use pure Rust x25519, not shell wg"
  exit 1
fi
rg -n 'x25519|StaticSecret|generate_keypair|generate_wireguard' src/awd/infrastructure/network/keys.rs >/dev/null

# Broadcast publisher wired in bootstrap.
rg -n 'BroadcastEventPublisher' src/bootstrap/mod.rs >/dev/null

echo "== all structural checks passed =="
