app := "target/Bonebox.app"

# List the recipes.
default:
    @{{just_executable()}} --list

# Set up a fresh clone.
setup:
    mise install
    lefthook install

# Build the app into target/Bonebox.app.
build:
    cargo build --release -p bonebox-ffi
    swift build --package-path app -c release -Xlinker -L{{justfile_directory()}}/target/release
    rm -rf {{app}}
    mkdir -p {{app}}/Contents/MacOS
    cp app/bundle/Info.plist {{app}}/Contents/
    cp app/.build/release/Bonebox {{app}}/Contents/MacOS/
    codesign --force --sign - {{app}}

# Build the app and open it.
run: build
    open {{app}}

# Print the delay and the input levels for two seconds, without a sound.
delay:
    cargo run --release -p bonebox-engine --example delay

# Run the tests.
test:
    cargo test --workspace

# Lint the Rust code, the Swift code and the file formatting.
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    swift format lint --strict --recursive app/Package.swift app/Sources
    editorconfig-checker

# Format the code in place.
fmt:
    cargo fmt --all
    swift format --in-place --recursive app/Package.swift app/Sources

# Check the dependencies for known vulnerabilities and licenses.
deny:
    cargo deny check

# Check every commit for secrets, like private keys.
secrets:
    gitleaks git --redact --no-banner --log-opts=HEAD

# Run every check CI runs.
ci: lint test deny secrets build

# Build the app and pack it for a release.
package: build licenses
    mkdir -p {{app}}/Contents/Resources
    cp COPYING COPYING.LESSER target/THIRD-PARTY.txt {{app}}/Contents/Resources/
    codesign --force --sign - {{app}}
    codesign --verify --strict {{app}}
    rm -f target/Bonebox.zip
    ditto -c -k --keepParent {{app}} target/Bonebox.zip

# Collect the licenses of everything that is built into the app.
licenses:
    cargo about generate --fail --manifest-path crates/ffi/Cargo.toml -o target/THIRD-PARTY.txt about.hbs

# Fail if the version of the app isn't the one of the tag.
check-version tag:
    test "{{tag}}" = "v$(plutil -extract CFBundleShortVersionString raw app/bundle/Info.plist)"

# Print what is new since the last release.
release-notes tag:
    #!/usr/bin/env bash
    set -euo pipefail
    last=$(git describe --tags --abbrev=0 --match 'v*' "{{tag}}^" 2>/dev/null || true)
    commits=$(git log --reverse --format=%s "${last:+$last..}{{tag}}")
    section() {
        local lines
        lines=$(grep -E "^$1(\([^)]*\))?!?: " <<<"$commits" | sed -E 's/^[^:]*: /- /') || return 0
        printf '## %s\n\n%s\n\n' "$2" "$lines"
    }
    section feat "New"
    section fix "Fixed"
    cat <<'NOTES'
    ## Install

    You need a Mac with an M series chip and macOS 26 or later. Unpack `Bonebox.zip` and
    move the app to your Applications folder. macOS blocks it the first time, because it
    isn't signed with a paid developer account. Open System Settings, go to Privacy &
    Security and click "Open Anyway".
    NOTES
