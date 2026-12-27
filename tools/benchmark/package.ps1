# Run from the repository with PowerShell 7 after building the benchmark feature.
param([Parameter(Mandatory)][string]$ReleaseDir,[Parameter(Mandatory)][string]$OutputDir)
$ErrorActionPreference='Stop'
$release=(Resolve-Path -LiteralPath $ReleaseDir).Path
$dest=New-Item -ItemType Directory -Path $OutputDir
$zip=$dest.FullName+'.zip'
$bin=New-Item -ItemType Directory -Path (Join-Path $dest.FullName 'bin')
$repo=(Resolve-Path "$PSScriptRoot/../..").Path
Copy-Item -LiteralPath "$release/solfall-benchmark.exe" -Destination "$dest/Solfall Benchmark.exe"
Copy-Item -LiteralPath "$release/solfall.exe" -Destination $bin.FullName
Copy-Item -LiteralPath "$PSScriptRoot/Tester Guide.txt" -Destination $dest.FullName

# Build an offline notice bundle from the locked Windows dependency graph.
$meta=cargo metadata --manifest-path "$repo/Cargo.toml" --format-version 1 --filter-platform x86_64-pc-windows-msvc --locked --offline --features benchmark
if($LASTEXITCODE){throw 'Cargo metadata failed'}
$packages=($meta|ConvertFrom-Json -Depth 100).packages
$notices=Join-Path $dest.FullName 'Notices.txt'
@(
    'Solfall Benchmark / Third-party notices'
    'Fira Mono Medium (Bevy default font). Digitized data copyright © 2012-2015, The Mozilla Foundation and Telefonica S.A. SIL Open Font License 1.1, reproduced below.'
    Get-Content -LiteralPath "$repo/assets/fonts/lato-OFL.txt","$repo/assets/fonts/barlowcondensed-OFL.txt" -Raw
    foreach($pkg in $packages|Where-Object source|Sort-Object name,version){
        "`n=== $($pkg.name) $($pkg.version) / $($pkg.license) ==="
        $files=Get-ChildItem -LiteralPath (Split-Path $pkg.manifest_path) -File | Where-Object Name -Match '^(licen[cs]e|copying|copyright|notice)'
        foreach($file in $files){Get-Content -LiteralPath $file.FullName -Raw}
        if($pkg.name -eq 'taffy'){Get-Content -LiteralPath "$PSScriptRoot/taffy-LICENSE.md" -Raw}
    }
)|Set-Content -LiteralPath $notices -Encoding utf8
# Reject absolute builder paths before creating a shareable archive.
foreach($file in Get-ChildItem -LiteralPath $dest.FullName -Recurse -File){
    $bytes=[IO.File]::ReadAllBytes($file.FullName)
    $text=[Text.Encoding]::Latin1.GetString($bytes)
    foreach($path in @($HOME,$HOME.Replace('\','/'),'C:\Users\','C:/Users/')){
        foreach($enc in @([Text.Encoding]::UTF8,[Text.Encoding]::Unicode)){
            $match=[Text.Encoding]::Latin1.GetString($enc.GetBytes($path))
            if($text.Contains($match,[StringComparison]::OrdinalIgnoreCase)){
                throw "Builder path in $($file.Name). Rebuild with path remapping."
            }
        }
    }
}
Compress-Archive -LiteralPath $dest.FullName -DestinationPath $zip
Get-FileHash -LiteralPath $zip
