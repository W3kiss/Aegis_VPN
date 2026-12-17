# Downloads one file with retries and sanity checks. Exit code 0 = OK, 1 = failed.
param(
  [Parameter(Mandatory = $true)][string]$Url,
  [Parameter(Mandatory = $true)][string]$Out,
  [int]$MinBytes = 10240,
  [string]$Magic = ''
)
. (Join-Path $PSScriptRoot 'lib.ps1')
try {
  Get-Aegis -Url $Url -Out $Out -MinBytes $MinBytes -Magic $Magic
} catch {
  Write-Host "ERROR: $($_.Exception.Message)"
  exit 1
}
exit 0
