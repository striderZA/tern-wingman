#!/bin/sh
# Install Tern Wingman on Linux from a published release.
#
# Downloads the release tarball and SHA256SUMS, verifies the checksum, unpacks
# the archive, and runs its `tern-wingman install`: that keeps the program and
# plugin in ~/.tern-wingman, links the plugin in Tern, and writes the how-to
# skill for omp.
#
# Needs curl or wget, tar, and sha256sum or shasum, plus Tern 1.0.1+, omp and git.
set -eu

REPO="striderZA/tern-wingman"
DOWNLOAD_ROOT="https://github.com/$REPO/releases"
ASSET_PREFIX="tern-wingman-"
ASSET_SUFFIX="-linux-x64.tar.gz"

VERSION=""
WINDOW=""
NO_LINK=0
DRY_RUN=0

usage() {
    cat <<'EOF'
Usage: install.sh [options]

Installs the newest Tern Wingman release for Linux. The script downloads the
release archive and SHA256SUMS, verifies the checksum, and runs the archive's
`tern-wingman install` (which keeps the program and plugin in ~/.tern-wingman,
links the plugin in Tern, and writes the omp skill).

Options:
  --version X.Y.Z   Install a specific release instead of the newest one.
  --window KEY      Link the plugin in the Tern window whose daemon is KEY.
  --no-link         Write the files but do not link the plugin in Tern.
  --dry-run         Download, verify and unpack, then print what would run.
  -h, --help        Show this help.

Set http_proxy/https_proxy like curl or wget expects if your network needs them.
EOF
}

die() {
    echo "install.sh: $*" >&2
    exit 1
}

note() {
    echo "$*"
}

while [ $# -gt 0 ]; do
    case "$1" in
    --version)
        [ $# -ge 2 ] || die "--version needs a value"
        VERSION=$2
        shift 2
        ;;
    --window)
        [ $# -ge 2 ] || die "--window needs a value"
        WINDOW=$2
        shift 2
        ;;
    --no-link)
        NO_LINK=1
        shift
        ;;
    --dry-run)
        DRY_RUN=1
        shift
        ;;
    -h | --help)
        usage
        exit 0
        ;;
    *)
        echo "install.sh: unknown option '$1'" >&2
        usage >&2
        exit 2
        ;;
    esac
done

# macOS is not covered by the releases; refuse it explicitly instead of
# letting the Linux archive fail somewhere obscure.
case "$(uname -s 2>/dev/null || echo unknown)" in
Linux*) ;;
Darwin*) die "macOS is not supported. Releases are built for Linux and Windows x86_64 only." ;;
*) die "This script supports Linux only (uname reported '$(uname -s 2>/dev/null || echo unknown)')." ;;
esac

case "$(uname -m 2>/dev/null || echo unknown)" in
x86_64 | amd64) ;;
*) die "Unsupported architecture '$(uname -m)'; releases are x86_64 only." ;;
esac

if command -v curl >/dev/null 2>&1; then
    DOWNLOADER=curl
elif command -v wget >/dev/null 2>&1; then
    DOWNLOADER=wget
else
    die "Neither curl nor wget is installed. Install one and run this install again."
fi
command -v tar >/dev/null 2>&1 || die "tar is required to install."

fetch() {
    url=$1
    output=$2
    if [ "$DOWNLOADER" = curl ]; then
        curl -fsSL --max-time 120 --connect-timeout 20 -o "$output" "$url"
    else
        wget -q -O "$output" --timeout=60 --tries=1 "$url"
    fi
}

if [ -n "$VERSION" ]; then
    printf '%s\n' "$VERSION" | grep -Eq '^[vV]?[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$' ||
        die "'$VERSION' is not a release version like 1.2.3."
    case "$VERSION" in
    v* | V*) VERSION=${VERSION#?} ;;
    esac
    BASE="$DOWNLOAD_ROOT/download/v$VERSION"
    ASSET="${ASSET_PREFIX}${VERSION}${ASSET_SUFFIX}"
else
    # Always resolves to the newest published release.
    BASE="$DOWNLOAD_ROOT/latest/download"
fi
SUMS_URL="$BASE/SHA256SUMS"

WORK=$(mktemp -d "${TMPDIR:-/tmp}/tern-wingman-install.XXXXXX") ||
    die "Could not create a temporary folder."
cleanup() {
    rm -rf "$WORK"
}
trap cleanup EXIT HUP INT TERM

note "Downloading SHA256SUMS..."
fetch "$SUMS_URL" "$WORK/SHA256SUMS" ||
    die "Could not download $SUMS_URL. Check the release exists${VERSION:+ and that version v$VERSION was published}."

# With no version, SHA256SUMS names the newest release's archive for this platform.
if [ -z "$VERSION" ]; then
    ASSET=$(awk -v pre="$ASSET_PREFIX" -v suf="$ASSET_SUFFIX" '
        {
            name = $2
            sub(/^\*/, "", name)
            if (length($1) == 64 && substr(name, 1, length(pre)) == pre &&
                substr(name, length(name) - length(suf) + 1) == suf) {
                print name
                exit
            }
        }' "$WORK/SHA256SUMS")
    [ -n "$ASSET" ] || die "SHA256SUMS has no ${ASSET_PREFIX}<version>${ASSET_SUFFIX} entry."
fi

note "Downloading $BASE/$ASSET..."
fetch "$BASE/$ASSET" "$WORK/$ASSET" ||
    die "Could not download $BASE/$ASSET. Check the release exists${VERSION:+ and that version v$VERSION was published}."

expected=$(awk -v a="$ASSET" '
    {
        name = $2
        sub(/^\*/, "", name)
        if (name == a) {
            print $1
            exit
        }
    }' "$WORK/SHA256SUMS")
[ -n "$expected" ] || die "SHA256SUMS has no entry for $ASSET."
printf '%s\n' "$expected" | grep -Eq '^[0-9a-fA-F]{64}$' ||
    die "The SHA256SUMS entry for $ASSET is not a SHA-256 digest."
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$WORK/$ASSET" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
    actual=$(shasum -a 256 "$WORK/$ASSET" | awk '{ print $1 }')
else
    die "Neither sha256sum nor shasum is installed; cannot verify the download."
fi
[ "$actual" = "$expected" ] ||
    die "Checksum mismatch for $ASSET: the download is corrupt. Nothing was changed."
note "Checksum verified."

listing=$(tar -tzf "$WORK/$ASSET" 2>/dev/null | tr -d '\r') ||
    die "The download is not a valid .tar.gz archive."
printf '%s\n' "$listing" | grep -Eq '(^/|(^|/)\.\.(/|$))' &&
    die "The archive contains an unsafe path."
for item in tern-wingman LICENSE THIRD-PARTY-NOTICES README.md; do
    if ! printf '%s\n' "$listing" | grep -Fxq "$item" &&
        ! printf '%s\n' "$listing" | grep -Fxq "./$item"; then
        die "The archive is missing $item."
    fi
done

mkdir -p "$WORK/extract"
tar -xzf "$WORK/$ASSET" -C "$WORK/extract" || die "Could not extract the archive."
EXE="$WORK/extract/tern-wingman"
[ -f "$EXE" ] || die "The archive does not contain tern-wingman."
chmod +x "$EXE" 2>/dev/null || true

INSTALL_ARGS="install"
[ -z "$WINDOW" ] || INSTALL_ARGS="$INSTALL_ARGS --window $WINDOW"
[ "$NO_LINK" -eq 0 ] || INSTALL_ARGS="$INSTALL_ARGS --no-link"

if [ "$DRY_RUN" -eq 1 ]; then
    note "Dry run: verified $ASSET, would run: tern-wingman $INSTALL_ARGS"
    exit 0
fi

set -- install
[ -z "$WINDOW" ] || set -- "$@" --window "$WINDOW"
[ "$NO_LINK" -eq 0 ] || set -- "$@" --no-link
note "Running: tern-wingman $*"
if ! "$EXE" "$@"; then
    die "tern-wingman install failed. Nothing outside the unpacked release was changed by this script."
fi
