#!/bin/sh
# Runs install.sh against a made-up release: a curl of our own serves it.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin" "$tmp/release"

cat > "$tmp/bin/curl" <<'EOF'
#!/bin/sh
# As install.sh calls it: -fsSL -o FILE [-w FORMAT] URL
for url; do :; done
case "$url" in
*/releases/latest) echo "https://github.com/henomis/tinyasr-mic/releases/tag/v1.2.3" ;;
*/v1.2.3/*.tar.gz) cp "$RELEASE/archive" "$3" ;;
*/v1.2.3/tinyasr-mic_1.2.3_checksums.txt) cp "$RELEASE/sums" "$3" ;;
*) exit 22 ;;
esac
EOF
chmod +x "$tmp/bin/curl"

# A release whose command prints $1.
release() {
	printf '#!/bin/sh\necho %s\n' "$1" > "$tmp/release/tinyasr-mic"
	chmod +x "$tmp/release/tinyasr-mic"
	tar -czf "$tmp/release/archive" -C "$tmp/release" tinyasr-mic
	hash=$( (sha256sum "$tmp/release/archive" || shasum -a 256 "$tmp/release/archive") 2>/dev/null | cut -d ' ' -f 1)
	for name in Linux_x86_64 Linux_arm64 Darwin_x86_64 Darwin_arm64; do
		echo "$hash  tinyasr-mic_$name.tar.gz"
	done > "$tmp/release/sums"
}

install() {
	PATH="$tmp/bin:$PATH" RELEASE="$tmp/release" TINYASR_MIC_INSTALL_DIR="$tmp/dir" sh "$root/install.sh" 2>&1
}

# Must fail with $1 in what it prints, and leave the old command alone.
refused() {
	if out=$(install); then
		echo "installed anyway: $1" >&2
		exit 1
	fi
	echo "$out" | grep -q "$1"
	[ "$("$tmp/dir/tinyasr-mic")" = old ]
	[ "$(ls -A "$tmp/dir")" = tinyasr-mic ]
}

release old
install | grep "installed tinyasr-mic v1.2.3 in $tmp/dir" >/dev/null
[ "$("$tmp/dir/tinyasr-mic")" = old ]

release new
echo damage >> "$tmp/release/archive"
refused "checksum of .* is wrong"

release new
TINYASR_MIC_VERSION=v9.9.9
export TINYASR_MIC_VERSION
refused "could not download"
unset TINYASR_MIC_VERSION

install >/dev/null
[ "$("$tmp/dir/tinyasr-mic")" = new ]
echo "install.sh: ok"
