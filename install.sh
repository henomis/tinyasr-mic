#!/bin/sh
# Installs tinyasr-mic from its releases on GitHub:
#
#   curl -fsSL https://raw.githubusercontent.com/henomis/tinyasr-mic/main/install.sh | sh
#
# TINYASR_MIC_VERSION picks a release, such as v0.1.0, instead of the latest.
# TINYASR_MIC_INSTALL_DIR is where the binary goes, instead of ~/.local/bin.

set -eu

repo="https://github.com/henomis/tinyasr-mic"

fail() {
	echo "tinyasr-mic: $*" >&2
	exit 1
}

# Everything runs from a function, so that a script cut short while it was
# downloaded does nothing.
main() {
	command -v curl >/dev/null || fail "curl is needed to download it"
	command -v tar >/dev/null || fail "tar is needed to unpack it"

	# The archives are named as "uname" names the system and the processor.
	os=$(uname -s)
	arch=$(uname -m)
	case "$arch" in
	amd64) arch=x86_64 ;;
	aarch64) arch=arm64 ;;
	esac
	# A terminal under Rosetta reports x86_64 on Apple Silicon: take the
	# native build.
	if [ "$os" = Darwin ] && [ "$arch" = x86_64 ] &&
		[ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then
		arch=arm64
	fi
	case "${os}_${arch}" in
	Linux_x86_64 | Linux_arm64 | Darwin_x86_64 | Darwin_arm64) ;;
	*) fail "there is no release for $os on $arch: build it from $repo" ;;
	esac

	# The page of the latest release leads to the one of its tag.
	version=${TINYASR_MIC_VERSION:-}
	if [ -z "$version" ]; then
		url=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$repo/releases/latest") ||
			fail "could not find the latest release"
		version=${url##*/}
		# Without one, the page of all the releases answers.
		[ "$version" != releases ] || fail "there is no full release yet: name a pre-release in TINYASR_MIC_VERSION"
	fi
	case "$version" in
	v[0-9]*) ;;
	*) fail "'$version' is not a release: one is named like v0.1.0" ;;
	esac

	dir=${TINYASR_MIC_INSTALL_DIR:-$HOME/.local/bin}
	archive="tinyasr-mic_${os}_${arch}.tar.gz"
	sums="tinyasr-mic_${version#v}_checksums.txt"
	tmp=$(mktemp -d)
	new="$dir/.tinyasr-mic.new"
	trap 'rm -rf "$tmp" "$new"' EXIT
	trap 'exit 130' INT TERM

	echo "downloading tinyasr-mic $version for $os on $arch"
	curl -fsSL -o "$tmp/$archive" "$repo/releases/download/$version/$archive" ||
		fail "could not download $archive of $version"
	curl -fsSL -o "$tmp/$sums" "$repo/releases/download/$version/$sums" ||
		fail "could not download the checksums of $version"

	# What was downloaded must be what was released.
	want=$(awk -v name="$archive" '$2 == name { print $1 }' "$tmp/$sums")
	if command -v sha256sum >/dev/null; then
		got=$(sha256sum "$tmp/$archive" | awk '{ print $1 }')
	elif command -v shasum >/dev/null; then
		got=$(shasum -a 256 "$tmp/$archive" | awk '{ print $1 }')
	else
		fail "sha256sum or shasum is needed to check the download"
	fi
	[ -n "$want" ] && [ "$want" = "$got" ] || fail "the checksum of $archive is wrong: nothing was installed"

	tar -xzf "$tmp/$archive" -C "$tmp" tinyasr-mic
	mkdir -p "$dir"
	# Moved into place in one step, so that a tinyasr-mic that is running
	# keeps the file it was started from.
	cp "$tmp/tinyasr-mic" "$new"
	chmod 755 "$new"
	"$new" --version >/dev/null ||
		fail "it does not run on this system: nothing was installed. On Linux it needs ALSA's library (libasound.so.2) and glibc 2.35 or later, on macOS version 14.2 or later"
	mv "$new" "$dir/tinyasr-mic"
	echo "installed tinyasr-mic $version in $dir"

	case ":$PATH:" in
	*":$dir:"*) cmd=tinyasr-mic ;;
	*)
		cmd="$dir/tinyasr-mic"
		echo
		echo "$dir is not on your PATH. To add it:"
		case "${SHELL:-}" in
		*/zsh) echo "  echo 'export PATH=\"$dir:\$PATH\"' >> ~/.zshrc" ;;
		*/bash) echo "  echo 'export PATH=\"$dir:\$PATH\"' >> ~/.bashrc" ;;
		*/fish) echo "  fish_add_path $dir" ;;
		*) echo "  add $dir to PATH in your shell's startup file" ;;
		esac
		echo "then open a new terminal."
		;;
	esac
	echo
	echo "get the models of your languages, English here:"
	echo "  $cmd setup en"
}

main
