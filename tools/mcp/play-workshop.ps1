#Requires -Version 7.4
# Local playtest only. Keep the three trial saves separate from the player's profile.
[CmdletBinding(SupportsShouldProcess)]
param([Parameter(Mandatory)][string]$Game)

$ErrorActionPreference = 'Stop'
$exe = Get-Item -LiteralPath $Game
if ($exe.Name -ne 'Solfall.exe' -or $exe.PSIsContainer) {
    throw 'Choose a normal Solfall.exe build.'
}
if (Select-String -LiteralPath $exe.FullName -Pattern 'SOLFALL_MCP_TOKEN' -SimpleMatch -CaseSensitive -Quiet -Encoding Latin1) {
    throw 'Choose an ordinary Solfall.exe built without dev-mcp.'
}
$trial = Join-Path $exe.DirectoryName 'Playtest'
foreach ($slot in 1..3) {
    $save = Join-Path $trial "Solfall/saves/manual-$slot.sav"
    if (!(Test-Path -LiteralPath $save -PathType Leaf)) {
        throw "Missing workshop save $save"
    }
}
if ($PSCmdlet.ShouldProcess($exe.FullName, "Launch with playtest data in $trial")) {
    Start-Process -FilePath $exe.FullName -WorkingDirectory $exe.DirectoryName -ArgumentList '--valley=1' `
        -Environment @{ LOCALAPPDATA = $trial } -WindowStyle Normal
}
