#!/bin/sh
#
# Build mvibes, install it for the current user and start mvibesd, now
# and at every login. Run it again to upgrade. Needs no root.
# With -m it only installs, and the user starts mvibesd by hand.
# uninstall.sh undoes it.

set -eu

start=launchd
while getopts m option; do
	case $option in
	m)	start=manual ;;
	*)	echo "usage: install.sh [-m]" >&2
		exit 2 ;;
	esac
done
shift $((OPTIND - 1))
if [ $# -gt 0 ]; then
	echo "usage: install.sh [-m]" >&2
	exit 2
fi

cd "$(dirname "$0")"

bin=$HOME/.local/bin
man=$HOME/.local/share/man
zsh=$HOME/.local/share/zsh/site-functions
conf=$HOME/.config/mvibes/mvibes.conf
domain=gui/$(id -u)

# The user may have told cargo to build elsewhere; we install from here.
cargo build --release --locked --target-dir target

# macOS ties the Accessibility permission to the signature. Without a
# certificate of our own, every build looks like a new program. Started
# by hand, mvibesd uses the permission of the terminal instead.
if [ $start = manual ]; then
	:
elif security find-identity -p codesigning | grep -q '"mvibes"'; then
	codesign --force --sign mvibes --identifier mvibesd target/release/mvibesd
else
	echo "install.sh: no code signing certificate called \"mvibes\":" \
	    "after each upgrade you will have to remove the permission and" \
	    "grant it again" >&2
fi

# Stop the old version. launchd needs a moment to forget it.
launchctl bootout "$domain/mvibesd" 2>/dev/null || true
tries=0
while pgrep -qxU "$(id -u)" mvibesd ||
    launchctl print "$domain/mvibesd" >/dev/null 2>&1; do
	tries=$((tries + 1))
	if [ $tries -gt 5 ]; then
		echo "install.sh: mvibesd is still running; stop it and try again" >&2
		exit 1
	fi
	sleep 1
done

mkdir -p "$bin" "$man/man1" "$man/man5" "$man/man8" \
    "$zsh" "$(dirname "$conf")"
install -m 755 target/release/mvibesd target/release/mvibesctl "$bin"
ln -sf mvibesctl "$bin/mvibes"
install -m 644 man/mvibesctl.1 "$man/man1"
ln -sf mvibesctl.1 "$man/man1/mvibes.1"
install -m 644 man/mvibes.conf.5 "$man/man5"
install -m 644 man/mvibesd.8 "$man/man8"
install -m 644 zsh/_mvibesctl "$zsh"
# A link to a file that does not exist yet is the user's, too.
[ -e "$conf" ] || [ -L "$conf" ] || install -m 644 mvibes.conf.sample "$conf"

if [ $start = manual ]; then
	# Left by an install without -m, it would start mvibesd at login.
	"$bin/mvibesctl" disable
	echo "mvibes is installed. Start it with: $bin/mvibesd"
	echo "If macOS asks, allow your terminal in Privacy & Security," \
	    "Accessibility."
else
	"$bin/mvibesctl" enable
	echo "mvibes is installed and mvibesd was started."
	echo "If macOS asks, allow mvibesd in Privacy & Security, Accessibility."
	echo "Then check with: $bin/mvibes status"
	# The switch in System Settings stays on, but is for the old build.
	echo "If the permission is missing though mvibesd is allowed there," \
	    "remove mvibesd from the list, run \"$bin/mvibes enable\" and" \
	    "allow it again."
fi

case :$PATH: in
*:"$bin":*) ;;
*)	echo "Add $bin to PATH to run mvibes without its full path." ;;
esac

# zsh looks there only if told to.
case ${SHELL:-} in
*/zsh)
	if ! grep -qs .local/share/zsh/site-functions "${ZDOTDIR:-$HOME}/.zshrc"
	then
		echo "To complete mvibes commands with Tab, put this near the top" \
		    "of your .zshrc:"
		echo '    fpath=(~/.local/share/zsh/site-functions $fpath)'
	fi ;;
esac
