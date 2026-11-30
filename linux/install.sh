#!/bin/sh
# Install Platformer for your user: the game in ~/.local/bin, its levels in
# ~/.local/share/platformer/assets, its icon, and an entry in the program
# list. Run it again after pulling to update.
# `linux/install.sh --uninstall` removes all four; your save in
# ~/.local/share/platformer stays.
#
# The game loads its levels from assets/ in the folder it starts in, so the
# menu entry starts it in ~/.local/share/platformer.
set -eu
cd "$(dirname "$0")/.."
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/platformer"
home="$data/platformer"
icon="$data/icons/hicolor/scalable/apps/platformer.svg"
entry="$data/applications/platformer.desktop"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$bin" "$icon" "$entry"
    rm -rf "$home/assets"
else
    cargo build --release
    install -Dm755 target/release/platformer "$bin"
    rm -rf "$home/assets"
    mkdir -p "$home"
    cp -R assets "$home/assets"
    install -Dm644 linux/icon.svg "$icon"
    mkdir -p "$(dirname "$entry")"
    sed -e "s|^Exec=.*|Exec=$bin|" -e "s|^Path=.*|Path=$home|" linux/platformer.desktop > "$entry"
    chmod 644 "$entry"
fi

# Tell the desktop the list changed, with whichever tool it has.
update-desktop-database "$data/applications" 2>/dev/null || true
for tool in kbuildsycoca6 kbuildsycoca5; do
    if command -v "$tool" >/dev/null; then
        "$tool" >/dev/null 2>&1 || true
        break
    fi
done
