#Requires -Version 7.0
# From the repository, use the same path remapping as the benchmark build.
# $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=/build" + [char]31 + "--remap-path-prefix=" + $HOME.Replace('\','/') + "=/build"
# cargo build --locked --release --no-default-features --features first-plate-demo --bin solfall
# ./tools/demo/package.ps1 -ReleaseDir ./target/release -OutputDir './build/Solfall First Plate'
# For the friends build use --features machine-tour and pass -MachineTour here.
param(
    [switch]$MachineTour,
    [Parameter(Mandatory)][string]$ReleaseDir,
    [Parameter(Mandatory)][string]$OutputDir,
    [ValidateNotNullOrEmpty()][string]$DisplayName = 'Solfall'
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$exe = (Get-Item -LiteralPath (Join-Path $ReleaseDir 'solfall.exe')).FullName
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputDir).TrimEnd('\', '/')
$zip = "$dest.zip"
foreach ($path in $dest, $zip, "$zip.sha256") {
    if (Test-Path -LiteralPath $path) { throw "Choose a fresh output. Already exists: $path" }
}

# Inspect the actual bytes being packaged. Never run the supplied executable.
$binary = [IO.File]::ReadAllBytes($exe)
if ($binary.Length -lt 64 -or [BitConverter]::ToUInt16($binary, 0) -ne 0x5a4d) {
    throw 'Expected a Windows executable.'
}
$pe = [BitConverter]::ToInt32($binary, 60)
if ($pe -lt 64 -or $pe -gt $binary.Length - 26 -or
    [BitConverter]::ToUInt32($binary, $pe) -ne 0x4550 -or
    [BitConverter]::ToUInt16($binary, $pe + 4) -ne 0x8664 -or
    [BitConverter]::ToUInt16($binary, $pe + 24) -ne 0x20b) {
    throw 'Expected the Windows x64 build.'
}
$feature = $MachineTour ? 'machine-tour' : 'first-plate-demo'
$markers = @{
    'machine-tour' = 'SOLFALL_FIRST_PLATE_TOUR_1'
    'first-plate-demo' = 'SOLFALL_FIRST_PLATE_PUBLIC_1'
}
$bytesAsText = [Text.Encoding]::Latin1.GetString($binary)
$found = @($markers.Keys | Where-Object { $bytesAsText.Contains($markers[$_]) })
if ($found.Count -ne 1 -or $found[0] -ne $feature) {
    throw "Wrong edition. Expected the release built with --no-default-features --features $feature."
}
$bytesAsText = $null

# Use the Windows graph from the local build cache, including embedded fonts.
$cargo = (Get-Command cargo.exe -CommandType Application -ErrorAction SilentlyContinue).Source
if (!$cargo) { $cargo = "$HOME/.cargo/bin/cargo.exe" }
$target = 'x86_64-pc-windows-msvc'
$meta = & $cargo metadata --manifest-path "$repo/Cargo.toml" --format-version 1 --filter-platform $target --locked --offline --no-default-features --features $feature
if ($LASTEXITCODE) { throw 'Offline Cargo metadata failed. Use the checkout and cache from the release build.' }
$packages = ($meta | ConvertFrom-Json -Depth 100).packages
$notices = @(
    'Solfall / Third-party notices'
    'Fira Mono Medium (Bevy default font). Digitized data copyright © 2012-2015, The Mozilla Foundation and Telefonica S.A. SIL Open Font License 1.1, reproduced below.'
    Get-Content -LiteralPath "$repo/assets/fonts/lato-OFL.txt", "$repo/assets/fonts/barlowcondensed-OFL.txt" -Raw
    foreach ($pkg in $packages | Where-Object source | Sort-Object -Culture en-US name, version) {
        "`n=== $($pkg.name) $($pkg.version) / $($pkg.license) ==="
        $files = Get-ChildItem -LiteralPath (Split-Path -LiteralPath $pkg.manifest_path) -File |
            Where-Object Name -Match '^(licen[cs]e|copying|copyright|notice)' | Sort-Object -Culture en-US Name
        foreach ($file in $files) {
            $file.Name
            Get-Content -LiteralPath $file.FullName -Raw
        }
        # These crates omit their own license files. Reference the same texts
        # included by other packages in this locked graph.
        if (!$files) {
            if ($pkg.name -eq 'taffy' -and $pkg.version -eq '0.7.7') {
                Get-Content -LiteralPath "$PSScriptRoot/../benchmark/taffy-LICENSE.md" -Raw
            } elseif ($pkg.license -match 'Apache-2\.0') {
                'See the Apache License 2.0 text under bevy / LICENSE-APACHE.'
            } elseif ($pkg.license -eq 'MIT-0') {
                'See MIT No Attribution under encase / LICENSE.'
            } elseif ($pkg.license -eq 'CC0-1.0') {
                'See CC0 1.0 Universal under blake3 / LICENSE_CC0.'
            } else {
                throw "Missing license text for $($pkg.name) $($pkg.version)."
            }
        }
    }
) -join "`n"

function Get-TextBytes([string]$Text) {
    return ,([Text.Encoding]::UTF8.GetBytes($Text.Replace("`r`n", "`n").TrimEnd() + "`n"))
}

$metadata = [ordered]@{
    display_name = $DisplayName
    edition = $MachineTour ? 'First Plate with Machine tour' : 'First Plate private demo'
    target = $target
    build_command = "cargo build --locked --release --no-default-features --features $feature --bin solfall"
    lock_sha256 = (Get-FileHash -LiteralPath "$repo/Cargo.lock" -Algorithm SHA256).Hash
    exe_sha256 = (Get-FileHash -InputStream ([IO.MemoryStream]::new($binary)) -Algorithm SHA256).Hash
} | ConvertTo-Json
$guide = Get-Content -LiteralPath "$PSScriptRoot/Tester Guide.txt" -Raw
if ($MachineTour) {
    $intro = @'
SOLFALL   /   MACHINE TOUR                                        Friends only

Extract the entire ZIP and open solfall.exe. Choose Machine tour and then
Start fresh tour to explore a running factory. For the regular First Plate
challenge, choose New shift instead. Both modes work offline.

J opens two lists of machines. Click a name to see its job and live status.
Left and Right switch examples of the same type. Enter tracks a machine.
Right-click it in the world to open it. Backspace in the guide clears a pin.
Press T in the guide for the next type, or Home to return to the Workbench.

Try the benches ahead, the steam row by the river, then follow the split
steel belts into the LV bender. In the north, follow both drills to the
research bench. Supplies are finite. You can change or dismantle everything.

Exit the game and reopen it to switch modes. Tour saves including Auto are
separate in the machine-tour subfolder. In the tour, use Save tour in
the Save / quit menu. Choose Machine tour and Continue tour to return.
Start fresh tour rebuilds the original workshop.

'@
    $guide = $intro + "`n" + $guide
}
# Only these four entries are ever written. Do not enumerate the build tree.
$payload = [ordered]@{
    'solfall.exe' = $binary
    'Tester Guide.txt' = Get-TextBytes $guide
    'Notices.txt' = Get-TextBytes $notices
    'build.json' = Get-TextBytes $metadata
}
foreach ($name in $payload.Keys) {
    $text = [Text.Encoding]::Latin1.GetString($payload[$name])
    foreach ($path in $HOME, $repo, 'C:\Users\') {
        foreach ($prefix in $path, $path.Replace('\', '/')) {
            foreach ($encoding in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) {
                $needle = [Text.Encoding]::Latin1.GetString($encoding.GetBytes($prefix))
                if ($text.Contains($needle, [StringComparison]::OrdinalIgnoreCase)) {
                    throw "Local path in $name. Rebuild with path remapping."
                }
            }
        }
    }
}

# Stable order, paths and timestamps make identical inputs repeatable on the
# same PowerShell/.NET version, even when the destination name changes.
$null = New-Item -ItemType Directory -Path $dest
$archive = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($name in $payload.Keys) {
        [IO.File]::WriteAllBytes((Join-Path $dest $name), $payload[$name])
        $entry = $archive.CreateEntry("Solfall/$name")
        $entry.LastWriteTime = [DateTimeOffset]::new(1980, 1, 1, 0, 0, 0, [TimeSpan]::Zero)
        $entry.ExternalAttributes = 0
        $stream = $entry.Open()
        try { $stream.Write($payload[$name], 0, $payload[$name].Length) }
        finally { $stream.Dispose() }
    }
} finally {
    $archive.Dispose()
}
$hash = Get-FileHash -LiteralPath $zip -Algorithm SHA256
$checksum = [IO.File]::Open("$zip.sha256", [IO.FileMode]::CreateNew)
try {
    $line = Get-TextBytes "$($hash.Hash) *$([IO.Path]::GetFileName($zip))"
    $checksum.Write($line, 0, $line.Length)
} finally {
    $checksum.Dispose()
}
$hash
