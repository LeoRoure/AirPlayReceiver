# Installe MSYS2 (si absent), GStreamer, puis compile et installe UxPlay dans C:\msys64\ucrt64\bin.
# Compile la branche principale : depuis la 1.74, UxPlay a son propre mDNS, sans SDK Bonjour.
$ErrorActionPreference = 'Stop'
$bash = 'C:\msys64\usr\bin\bash.exe'

if (-not (Test-Path $bash)) {
    Write-Host 'Installation de MSYS2...'
    winget install -e --id MSYS2.MSYS2 --accept-source-agreements --accept-package-agreements
    if (-not (Test-Path $bash)) { throw 'MSYS2 introuvable dans C:\msys64 après installation.' }
}

$env:MSYSTEM = 'UCRT64'
$env:CHERE_INVOKING = '1'

function Invoke-Msys([string]$command) {
    & $bash -lc $command
    if ($LASTEXITCODE -ne 0) { throw "Échec MSYS2 ($LASTEXITCODE) : $command" }
}

# Deux passes : la première mise à jour de MSYS2 ne traite que le noyau.
Invoke-Msys 'pacman -Syu --noconfirm'
Invoke-Msys 'pacman -Syu --noconfirm'

$p = 'mingw-w64-ucrt-x86_64'
$packages = 'cmake', 'gcc', 'ninja', 'pkgconf', 'openssl', 'libplist', 'gstreamer',
    'gst-plugins-base', 'gst-plugins-good', 'gst-plugins-bad', 'gst-libav' | ForEach-Object { "$p-$_" }
Invoke-Msys "pacman -S --needed --noconfirm git $($packages -join ' ')"

Invoke-Msys 'test -d ~/UxPlay || git clone --depth 1 https://github.com/FDH2/UxPlay ~/UxPlay'
# Version relue et testée : ne livrer aux utilisateurs que celle-là. La changer après vérification.
$commit = '026f9ba0a59d41002958e32f594c50d4be12c687'
Invoke-Msys "cd ~/UxPlay && git fetch --depth 1 origin $commit && git checkout --force --detach $commit"
# Correctif maison : UxPlay annonce la taille de la vidéo, pour que la fenêtre suive la rotation de l'iPhone.
$patch = (Join-Path $PSScriptRoot 'uxplay-video-size.patch') -replace '\\', '/'
Invoke-Msys "cd ~/UxPlay && git apply '$patch'"
Invoke-Msys 'cd ~/UxPlay && cmake -S . -B build -G Ninja && cmake --build build && cmake --install build --prefix /ucrt64'

# Sans ce réglage, le journal arriverait par blocs au lieu de ligne par ligne.
& $bash -lc "grep -q 'setbuf(stdout' ~/UxPlay/uxplay.cpp"
if ($LASTEXITCODE -ne 0) { Write-Warning 'uxplay.cpp ne désactive pas le tampon de stdout : l''état peut arriver en retard.' }

& 'C:\msys64\ucrt64\bin\gst-inspect-1.0.exe' d3d12videosink | Out-Null
if ($LASTEXITCODE -ne 0) { Write-Warning 'd3d12videosink absent : choisir Direct3D 11 dans l''application.' }

Write-Host 'Terminé : C:\msys64\ucrt64\bin\uxplay.exe'
