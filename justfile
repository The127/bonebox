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
