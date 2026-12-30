#!/bin/sh
#
# Stop mvibesd and remove everything install.sh and the programs put on
# this machine. Keeps the configuration unless -c is given.

set -eu

config=keep
while getopts c option; do
	case $option in
	c)	config=remove ;;
	*)	echo "usage: uninstall.sh [-c]" >&2
		exit 2 ;;
	esac
done
shift $((OPTIND - 1))
if [ $# -gt 0 ]; then
	echo "usage: uninstall.sh [-c]" >&2
	exit 2
fi

launchctl bootout "gui/$(id -u)/mvibesd" 2>/dev/null || true
# One started by hand is unknown to launchd.
pkill -xU "$(id -u)" mvibesd || true

rm -f "$HOME/Library/LaunchAgents/mvibesd.plist" \
    "$HOME/Library/Logs/mvibesd.log" \
    "$HOME/.local/bin/mvibesd" \
    "$HOME/.local/bin/mvibesctl" \
    "$HOME/.local/bin/mvibes" \
    "$HOME/.local/share/man/man1/mvibesctl.1" \
    "$HOME/.local/share/man/man1/mvibes.1" \
    "$HOME/.local/share/man/man5/mvibes.conf.5" \
    "$HOME/.local/share/man/man8/mvibesd.8" \
    "$HOME/.local/share/zsh/site-functions/_mvibesctl" \
    "$HOME/Library/Application Support/mvibes/mvibesd.sock"
rmdir "$HOME/Library/Application Support/mvibes" 2>/dev/null || true

if [ $config = remove ]; then
	rm -f "$HOME/.config/mvibes/mvibes.conf"
	rmdir "$HOME/.config/mvibes" 2>/dev/null || true
elif [ -e "$HOME/.config/mvibes/mvibes.conf" ]; then
	echo "Kept $HOME/.config/mvibes/mvibes.conf (use -c to remove it)."
fi

# Scripts cannot, or should not, touch these.
echo "Left for you to remove, if you have them:"
echo "- mvibesd in System Settings, Privacy & Security, Accessibility"
echo "- the \"mvibes\" certificate in Keychain Access"
echo "- the line with .local/share/zsh/site-functions in your .zshrc"
