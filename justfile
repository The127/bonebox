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
    cargo build --release -p bonebox-ffi -p bonebox-mcp
    swift build --package-path app -c release --product Bonebox -Xlinker -L{{justfile_directory()}}/target/release
    rm -rf {{app}}
    mkdir -p {{app}}/Contents/MacOS {{app}}/Contents/Resources
    cp app/bundle/Bonebox.icns {{app}}/Contents/Resources/
    cp app/bundle/Info.plist {{app}}/Contents/
    python3 app/licenses/make-licenses.py {{app}}/Contents/Resources/Licenses.json
    cp app/.build/release/Bonebox target/release/bonebox-mcp {{app}}/Contents/MacOS/
    codesign --force --sign - {{app}}/Contents/MacOS/bonebox-mcp
    codesign --force --sign - {{app}}

# Write the colours and sizes again after you changed `app/look/tokens.json`.
look:
    python3 app/look/make-look.py
    swift format --in-place app/Sources/BoneboxLook/Tokens.swift

# Write the notes of the demo song again after you changed `make-demo.py`.
demo-song:
    python3 crates/studio/demo/make-demo.py crates/studio/demo/skeleton-crew.mid

# Take a picture of every important view of the app.
pictures folder="target/pictures" theme="dark":
    cargo build --release -p bonebox-ffi
    swift build --package-path app --product Pictures -Xlinker -L{{justfile_directory()}}/target/release
    app/.build/debug/Pictures {{folder}} app/demo/demo.mid {{theme}}

# Take the pictures of the documentation again.
docs-pictures: (pictures "target/docs-pictures") (pictures "target/docs-pictures/light" "light")
    mkdir -p docs/content/images/light
    for name in song effects takes play lyrics lyrics-edit lyrics-large record piano piano-roll drums tuner export snapshots look light/song light/effects light/takes light/play light/lyrics light/lyrics-edit light/lyrics-large light/record light/piano light/piano-roll light/drums light/tuner light/export light/snapshots light/look; do sips -Z 2000 target/docs-pictures/$name.png --out docs/content/images/$name.png >/dev/null; done

# Draw the icon again after you changed `app/icon/make-icon.swift`.
icon:
    swift app/icon/make-icon.swift target/Bonebox.iconset
    iconutil -c icns target/Bonebox.iconset -o app/bundle/Bonebox.icns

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
    swift format lint --strict --recursive app/Package.swift app/Sources app/icon
    python3 app/look/make-look.py --check
    app/look/check-look.sh
    editorconfig-checker

# Format the code in place.
fmt:
    cargo fmt --all
    swift format --in-place --recursive app/Package.swift app/Sources app/icon

# Check the dependencies for known vulnerabilities and licenses.
deny:
    cargo deny check

# Check every commit for secrets, like private keys.
secrets:
    gitleaks git --redact --no-banner --log-opts=HEAD

# Run every check CI runs.
ci: lint test deny secrets docs-build build

# Build the app and pack it for a release.
package: build
    codesign --verify --strict {{app}}
    rm -f target/Bonebox.zip
    ditto -c -k --keepParent {{app}} target/Bonebox.zip

# Pack the source code of LAME, which its license wants next to the app.
lame-source:
    #!/usr/bin/env bash
    set -euo pipefail
    folder=$(cargo metadata --locked --format-version 1 | python3 -c 'import json, sys, pathlib; print(next(pathlib.Path(p["manifest_path"]).parent for p in json.load(sys.stdin)["packages"] if p["name"] == "mp3lame-sys"))')
    encoder=$(cd "$folder/.." && ls -d mp3lame-encoder-*)
    tar -czf target/lame-source.tar.gz -C "$folder/.." "$(basename "$folder")" "$encoder"

# Print the Homebrew cask for a packed release.
cask version sha256:
    #!/usr/bin/env bash
    cat <<'CASK' | sed 's/VERSION/{{version}}/; s/SHA256/{{sha256}}/'
    # The release workflow of The127/bonebox writes this file. Don't edit it here.
    cask "bonebox" do
      version "VERSION"
      sha256 "SHA256"

      url "https://github.com/The127/bonebox/releases/download/v#{version}/Bonebox.zip"
      name "Bonebox"
      desc "Play and record your own songs"
      homepage "https://github.com/The127/bonebox"

      livecheck do
        skip "Written on every release"
      end

      depends_on arch: :arm64
      depends_on macos: :tahoe

      app "Bonebox.app"

      # macOS blocks a downloaded app that isn't signed with a paid developer account.
      postflight_steps do
        run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{{{appdir}}/Bonebox.app"]
      end

      # The songs in ~/Music/Bonebox always stay.
      zap trash: "~/Library/Preferences/dev.bonebox.app.plist"
    end
    CASK

# Show the documentation and build it again on every change.
docs:
    zensical serve --open

# Build the documentation into site/.
docs-build:
    zensical build --strict --clean
