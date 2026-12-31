#!/bin/sh

set -eu

if [ -d /usr/lib/sdk/rust-stable/bin ]; then
  export PATH="/usr/lib/sdk/rust-stable/bin:$PATH"
fi
# The SDK already sandboxes the tests; avoid a nested image-loader sandbox.
export GLYCIN_DISABLE_SANDBOX=i-know-the-risks
cd "${GITHUB_WORKSPACE:-.}"

dbus-run-session -- sh -ec '
  cargo test --locked -- --test-threads=1

  # GTK tests are ignored by default and each needs its own process.
  listing=$(cargo test --locked -- --ignored --list)
  tests=$(printf "%s\n" "$listing" | sed -n "s/: test$//p")
  if [ -z "$tests" ]; then
    echo "No ignored GTK tests found" >&2
    exit 1
  fi
  count=0
  for gtk_test in $tests; do
    result=$(cargo test --locked "$gtk_test" -- --include-ignored --exact --test-threads=1)
    printf "%s\n" "$result"
    if ! printf "%s\n" "$result" | grep -Eq "^test result: ok\. 1 passed; 0 failed;"; then
      echo "Expected exactly one passing test: $gtk_test" >&2
      exit 1
    fi
    count=$((count + 1))
  done
  echo "Executed $count isolated GTK tests"
'
