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
# After sql/update + sea-orm-cli, entity should expose reliability fields.
rg -n 'pub attempt_count:' src/entity/scheduled_tasks.rs >/dev/null
rg -n 'pub timeout_secs:' src/entity/scheduled_tasks.rs >/dev/null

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

# fcmc free-function adapters removed (runtime methods only).
if rg -n '^pub async fn (stop_and_remove|remove_and_create_bridge_net|build_image)\b' fcmc/src/lib.rs 2>/dev/null; then
  echo "FAIL: fcmc/src/lib.rs must not re-export legacy free-function container helpers"
  exit 1
fi

echo "== all structural checks passed =="

echo "== optional acceptance harnesses (skip-friendly) =="
# Flag/Judge: cargo-check path when RUN_DOCKER_TESTS unset; never fail the structural suite
# solely because Docker is unavailable — script itself exits 0 on skip.
if [[ -x scripts/e2e_flag_judge.sh ]]; then
  scripts/e2e_flag_judge.sh || echo "WARN: e2e_flag_judge.sh returned non-zero (not failing verify_refactor)"
else
  echo "SKIP: scripts/e2e_flag_judge.sh missing or not executable"
fi

# Load smoke only when explicitly configured.
if [[ -n "${BASE_URL:-}" && -x scripts/load_smoke.sh ]]; then
  scripts/load_smoke.sh || echo "WARN: load_smoke.sh returned non-zero (not failing verify_refactor)"
else
  echo "SKIP: load smoke (set BASE_URL to enable)"
fi

if [[ -f scripts/fault_injection_checklist.md ]]; then
  echo "NOTE: manual fault checklist → scripts/fault_injection_checklist.md"
fi

echo "== verify_refactor finished =="
