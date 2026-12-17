# Downloads sing-box + wintun (same logic as scripts/fetch-core.ps1) and installs them into -Dest.
# Exit codes: 0 = OK, 1 = download/extract failure, 3 = sing-box older than 1.12.
param(
  [Parameter(Mandatory = $true)][string]$Work,
  [Parameter(Mandatory = $true)][string]$Dest,
  [Parameter(Mandatory = $true)][string]$VerFile
)
. (Join-Path $PSScriptRoot 'lib.ps1')

function Get-SingBoxUrl {
  # 1) GitHub API (same as fetch-core.ps1)
  try {
    $rel = Invoke-RestMethod -Uri 'https://api.github.com/repos/SagerNet/sing-box/releases/latest' `
      -Headers @{ 'User-Agent' = $script:UA; 'Accept' = 'application/vnd.github+json' } -UseBasicParsing -TimeoutSec 60
    $asset = $rel.assets | Where-Object { $_.name -match 'windows-amd64\.zip$' -and $_.name -notmatch 'legacy' } | Select-Object -First 1
    if ($asset) { Write-Host "Found $($asset.name) ($($rel.tag_name))"; return $asset.browser_download_url }
    Write-Host 'No windows-amd64 asset in the latest release, trying fallback.'
  } catch {
    Write-Host "GitHub API failed: $($_.Exception.Message). Trying fallback."
  }
  # 2) Fallback without API rate limits: follow the /releases/latest redirect to get the tag.
  $r = Invoke-WebRequest -Uri 'https://github.com/SagerNet/sing-box/releases/latest' -Method Head -UseBasicParsing -UserAgent $script:UA -TimeoutSec 60
  $final = $null
  try { $final = $r.BaseResponse.ResponseUri.AbsoluteUri } catch { }
  if (-not $final) { try { $final = $r.BaseResponse.RequestMessage.RequestUri.AbsoluteUri } catch { } }
  if (-not $final -or $final -notmatch '/tag/') { throw 'Cannot determine the latest sing-box release.' }
  $tag = $final.Substring($final.LastIndexOf('/') + 1)
  $ver = $tag.TrimStart('v')
  return "https://github.com/SagerNet/sing-box/releases/download/${tag}/sing-box-${ver}-windows-amd64.zip"
}

$rc = 1
try {
  if (Test-Path -LiteralPath $Work) { Remove-Item -LiteralPath $Work -Recurse -Force -ErrorAction SilentlyContinue }
  New-Item -ItemType Directory -Force -Path $Work | Out-Null
  New-Item -ItemType Directory -Force -Path $Dest | Out-Null

  Write-Host 'Looking for the latest sing-box release...'
  $url = $null
  for ($i = 1; $i -le 3 -and -not $url; $i++) {
    try { $url = Get-SingBoxUrl } catch {
      Write-Host "Attempt $i failed: $($_.Exception.Message)"
      if ($i -lt 3) { Start-Sleep -Seconds (3 * $i) }
    }
  }
  if (-not $url) { throw 'Could not find the sing-box release (no internet or GitHub unavailable).' }

  $zip = Join-Path $Work 'singbox.zip'
  Get-Aegis -Url $url -Out $zip -MinBytes 1000000 -Magic 'PK'
  $sbDir = Join-Path $Work 'sb'
  Expand-Archive -LiteralPath $zip -DestinationPath $sbDir -Force
  $exe = Get-ChildItem -LiteralPath $sbDir -Recurse -Filter 'sing-box.exe' | Select-Object -First 1
  if (-not $exe) { throw 'sing-box.exe not found inside the archive.' }

  Write-Host 'Downloading wintun.dll...'
  $wz = Join-Path $Work 'wintun.zip'
  Get-Aegis -Url 'https://www.wintun.net/builds/wintun-0.14.1.zip' -Out $wz -MinBytes 100000 -Magic 'PK'
  $wDir = Join-Path $Work 'wintun'
  Expand-Archive -LiteralPath $wz -DestinationPath $wDir -Force
  $dll = Join-Path $wDir 'wintun\bin\amd64\wintun.dll'
  if (-not (Test-Path -LiteralPath $dll)) { throw 'wintun.dll (amd64) not found inside the archive.' }

  # Verify the version BEFORE touching the destination.
  Write-Host 'Checking sing-box version...'
  $old = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  $vout = (& $exe.FullName 'version' 2>&1 | Out-String)
  $ErrorActionPreference = $old
  Write-Host $vout.Trim()
  $vok = $vout -match 'version\s+(\d+)\.(\d+)(?:\.(\d+))?'
  if (-not $vok) { throw 'Cannot read the sing-box version.' }
  $maj = [int]$Matches[1]; $min = [int]$Matches[2]
  $verText = "$maj.$min"
  if ($Matches[3]) { $verText = "$verText.$($Matches[3])" }
  if (($maj -lt 1) -or ($maj -eq 1 -and $min -lt 12)) {
    Write-Host "ERROR: sing-box $verText is too old, Aegis VPN needs 1.12 or newer."
    $rc = 3
  } else {
    Copy-Item -LiteralPath $exe.FullName -Destination (Join-Path $Dest 'sing-box.exe') -Force
    Copy-Item -LiteralPath $dll -Destination (Join-Path $Dest 'wintun.dll') -Force
    Set-Content -LiteralPath $VerFile -Value $verText -Encoding ASCII
    Write-Host "Installed sing-box $verText and wintun.dll into $Dest"
    $rc = 0
  }
} catch {
  Write-Host "ERROR: $($_.Exception.Message)"
  $rc = 1
} finally {
  Remove-Item -LiteralPath $Work -Recurse -Force -ErrorAction SilentlyContinue
}
exit $rc
