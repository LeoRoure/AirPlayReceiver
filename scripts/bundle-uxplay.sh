#!/usr/bin/env bash
# Rassemble UxPlay, les plugins GStreamer utiles et leurs DLL dans src-tauri/uxplay-bundle,
# avec les licences et la liste des sources. À lancer dans MSYS2 UCRT64, après build-uxplay.ps1.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/src-tauri/uxplay-bundle"
src=/ucrt64
# Pas « ~ » : lancé depuis Git Bash, HOME désigne le profil Windows.
uxplay="/home/$(id -un)/UxPlay"
rm -rf "$out"
mkdir -p "$out/bin" "$out/lib/gstreamer-1.0" "$out/libexec/gstreamer-1.0" "$out/licenses" "$root/dist"

plugins="app audioconvert audioparsers audiorate audioresample autodetect codectimestamper
 coreelements d3d d3d11 d3d12 directsound imagefreeze isomp4 jpeg jpegformat level libav
 nvcodec pango playback rtp typefindfunctions udp videoconvertscale videofilter
 videoparsersbad volume wasapi wasapi2"

files=("$src/bin/uxplay.exe" "$src/bin/gst-inspect-1.0.exe" "$src/libexec/gstreamer-1.0/gst-plugin-scanner.exe")
for p in $plugins; do files+=("$src/lib/gstreamer-1.0/libgst$p.dll"); done

# DLL nécessaires, de proche en proche. Celles de Windows ne sont pas dans /ucrt64/bin.
declare -A seen
queue=("${files[@]}")
while ((${#queue[@]})); do
    file="${queue[0]}"
    queue=("${queue[@]:1}")
    for dll in $(objdump -p "$file" | awk '/DLL Name:/ {print $3}'); do
        if [[ -z "${seen[$dll]:-}" && -f "$src/bin/$dll" ]]; then
            seen[$dll]=1
            files+=("$src/bin/$dll")
            queue+=("$src/bin/$dll")
        fi
    done
done

for file in "${files[@]}"; do cp "$file" "$out${file#"$src"}"; done

# Licences et sources des paquets réellement livrés.
# uxplay.exe n'appartient à aucun paquet : pacman sort alors en erreur.
packages=$({ pacman -Qoq "${files[@]}" 2>/dev/null || true; } | sort -u)
commit=$(git -C "$uxplay" rev-parse --short HEAD)
# Les sources jointes doivent contenir le correctif appliqué par build-uxplay.ps1 (GPL).
grep -q "raop_rtp_mirror video size" "$uxplay/lib/raop_rtp_mirror.c" && grep -q "video turned" "$uxplay/renderers/video_renderer.c" || { echo "UxPlay sans correctif : lancer build-uxplay.ps1"; exit 1; }
tree=$(git -C "$uxplay" stash create)
{
    echo "UxPlay (GPL-3.0), commit $commit: https://github.com/FDH2/UxPlay"
    echo "Modified for AirPlay Receiver: it logs the video size (lib/raop_rtp_mirror.c)"
    echo "and the R key turns the picture (renderers/video_renderer.c)."
    echo "Its source is attached to the release as uxplay-source.tar.gz."
    echo
    echo "Other components come unmodified from MSYS2 (UCRT64). Source packages:"
    for package in $packages; do
        [[ $package == mingw-w64-* ]] || continue
        version=$(pacman -Q "$package" | awk '{print $2}')
        base=$(awk '/^%BASE%$/ {getline; print}' "/var/lib/pacman/local/$package-$version/desc")
        echo "$package $version: https://repo.msys2.org/mingw/sources/$base-${version//:/~}.src.tar.zst"
        name=${package#mingw-w64-ucrt-x86_64-}
        for dir in "$src/share/licenses/$name" "$src/share/licenses/${base#mingw-w64-}"; do
            if [[ -d $dir ]]; then cp -r "$dir" "$out/licenses/"; fi
        done
    done
} > "$out/licenses/SOURCES.txt"
cp "$uxplay"/LICENSE "$out/licenses/UxPlay-GPL-3.0.txt"
git -C "$uxplay" archive --format=tar.gz --prefix="UxPlay-$commit/" -o "$root/dist/uxplay-source.tar.gz" "${tree:-HEAD}"

echo "${#files[@]} fichiers, $(du -sh "$out" | cut -f1)"
