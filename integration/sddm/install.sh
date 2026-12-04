#!/bin/sh
set -eu

if [ "$(id -u)" -ne 0 ]; then
    printf '%s\n' 'Run this installer as root.' >&2
    exit 1
fi

source_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
theme_dir=/usr/share/sddm/themes/consoleplus-startup
config_file=/etc/sddm.conf.d/zz-consoleplus-startup.conf

case "${1:-install}" in
    install)
        for file in /usr/bin/sddm-greeter-qt6 /usr/share/wayland-sessions/consoleplus.desktop /usr/share/wayland-sessions/hyprland.desktop; do
            if [ ! -r "$file" ]; then
                printf 'Required file is missing: %s\n' "$file" >&2
                exit 1
            fi
        done
        install -d -m 0755 "$theme_dir"
        for file in Main.qml Atmosphere.qml atmosphere.frag.qsb metadata.desktop theme.conf; do
            install -m 0644 "$source_dir/consoleplus-startup/$file" "$theme_dir/$file"
        done
        install -m 0644 "$source_dir/zz-consoleplus-startup.conf" "$config_file"
        # Clean up the theme installed under the launcher's former name (PlayDeck).
        rm -f -- /etc/sddm.conf.d/zz-playdeck-startup.conf
        if [ -d /usr/share/sddm/themes/playdeck-startup ]; then
            rm -f -- /usr/share/sddm/themes/playdeck-startup/Main.qml /usr/share/sddm/themes/playdeck-startup/Atmosphere.qml \
                /usr/share/sddm/themes/playdeck-startup/atmosphere.frag.qsb /usr/share/sddm/themes/playdeck-startup/metadata.desktop \
                /usr/share/sddm/themes/playdeck-startup/theme.conf
            rmdir --ignore-fail-on-non-empty /usr/share/sddm/themes/playdeck-startup
        fi
        printf '%s\n' 'Startup chooser installed. It will appear the next time SDDM starts.'
        ;;
    remove)
        rm -f -- "$config_file" \
            "$theme_dir/Main.qml" "$theme_dir/Atmosphere.qml" "$theme_dir/atmosphere.frag.qsb" \
            "$theme_dir/metadata.desktop" "$theme_dir/theme.conf"
        if [ -d "$theme_dir" ]; then
            rmdir --ignore-fail-on-non-empty "$theme_dir"
        fi
        printf '%s\n' 'Startup chooser removed. Previous SDDM settings will apply at its next start.'
        ;;
    *)
        printf '%s\n' 'Usage: install.sh [install|remove]' >&2
        exit 2
        ;;
esac
