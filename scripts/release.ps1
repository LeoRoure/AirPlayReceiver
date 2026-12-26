# Publie la version écrite dans Cargo.toml : tests, installateur signé, release GitHub.
# Seules les 3 releases les plus récentes sont gardées.
#   powershell -File scripts\release.ps1 -Notes "What changed"
param([Parameter(Mandatory)][string]$Notes)

$ErrorActionPreference = 'Stop'
$repo = 'LeoRoure/AirPlayReceiver'
$keep = 3
$root = Split-Path $PSScriptRoot
Set-Location $root

function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    # Seul le code de sortie compte : cargo écrit sa progression sur la sortie d'erreur.
    $ErrorActionPreference = 'Continue'
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "Échec : $Program $($Arguments -join ' ')" }
}

$gh = (Get-Command gh -ErrorAction SilentlyContinue).Source
if (-not $gh) { $gh = "$env:ProgramFiles\GitHub CLI\gh.exe" }
$key = "$env:USERPROFILE\.airplayreceiver\updater.key"
if (-not (Test-Path $key)) { throw "Clé de signature introuvable : $key" }

$version = (Select-String -Path src-tauri\Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$tag = "v$version"
if (git status --porcelain) { throw 'Commitez les modifications avant de publier' }
$published = @(& $gh release list --repo $repo --limit 100 --json tagName --jq '.[].tagName')
if ($LASTEXITCODE -ne 0) { throw 'GitHub inaccessible : lancez gh auth login' }
if ($published -contains $tag) { throw "La version $version existe déjà : augmentez-la dans Cargo.toml" }
# Demandé avant la compilation, jamais enregistré. Voir scripts\protect-key.
$secure = Read-Host 'Mot de passe de la clé de signature (Entrée si elle n''en a pas)' -AsSecureString
$password = (New-Object Net.NetworkCredential('', $secure)).Password

# UxPlay et GStreamer livrés dans l'installeur (MSYS2 requis sur le PC qui publie seulement).
$env:MSYSTEM = 'UCRT64'
$env:CHERE_INVOKING = '1'
Invoke-Checked C:\msys64\usr\bin\bash.exe @('-lc', 'scripts/bundle-uxplay.sh')

# Aucun chemin de ce PC (nom d'utilisateur compris) ne doit rester dans l'exécutable.
$flags = @(
    '-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$env:USERPROFILE=~",
    "--remap-path-prefix=$root=."
)
Set-Location "$root\src-tauri"
Invoke-Checked cargo @('test', '--release')
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw $key
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $password
try {
    Invoke-Checked cargo @('tauri', 'build', '--ci', '--config', 'tauri.bundle.conf.json')
}
finally {
    Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD, Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
    Set-Location $root
}

$built = "src-tauri\target\release\bundle\nsis\AirPlay Receiver_${version}_x64-setup.exe"
$name = "AirPlayReceiver-Setup-$version.exe"
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item $built "dist\$name" -Force
$signature = (Get-Content -Raw "$built.sig").Trim()

$latest = [ordered]@{
    version   = $version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{ 'windows-x86_64' = @{
            signature = $signature
            url       = "https://github.com/$repo/releases/download/$tag/$name"
        }
    }
} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText("$root\dist\latest.json", $latest)
$hash = (Get-FileHash "dist\$name" -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$root\dist\SHA256SUMS.txt", "$hash  $name`n")

Invoke-Checked git @('push', 'origin', 'main')
Invoke-Checked $gh @('release', 'create', $tag, "dist\$name", 'dist\latest.json', 'dist\SHA256SUMS.txt', 'dist\uxplay-source.tar.gz',
    '--repo', $repo, '--target', 'main', '--title', "AirPlay Receiver $version", '--notes', $Notes)

$json = & $gh release list --repo $repo --limit 100 --json 'tagName,createdAt'
$all = $json | ConvertFrom-Json
$all | Sort-Object createdAt -Descending | Select-Object -Skip $keep | ForEach-Object {
    Invoke-Checked $gh @('release', 'delete', $_.tagName, '--repo', $repo, '--yes', '--cleanup-tag')
}
Write-Output "Version $version publiée : https://github.com/$repo/releases/tag/$tag"
