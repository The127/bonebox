# Install it

You need:

- a Mac with an M series chip and macOS 26 or later
- an audio interface with USB, the box that you plug your guitar or microphone into

Install bonebox with [Homebrew](https://brew.sh):

```sh
brew install --cask the127/tap/bonebox
```

First, plug in the audio interface. Then turn the Mac's volume down and open bonebox.
Finally, allow the microphone when macOS asks for it. macOS counts the audio interface as
a microphone.

You hear your guitar as soon as the app is open. If you don't, see
[When something is wrong](troubleshooting.md).

## Without Homebrew

Download `Bonebox.zip` from the
[latest release](https://github.com/The127/bonebox/releases/latest), unpack it and move
the app to your Applications folder.

macOS blocks the app the first time, because it isn't signed with a paid developer
account. Open System Settings, go to Privacy & Security and click "Open Anyway".

## Check a download

The workflow that builds a release signs its checksum. To check that your download is the
one it built, get `SHA256SUMS` and `SHA256SUMS.sigstore.json` from the release too. Then
run this with [cosign](https://docs.sigstore.dev/cosign/system_config/installation/):

```sh
cosign verify-blob SHA256SUMS --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/The127/bonebox/.github/workflows/release.yaml@refs/heads/main \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
shasum -a 256 -c --ignore-missing SHA256SUMS
```

The first command says `Verified OK`, and the second one `Bonebox.zip: OK`.
