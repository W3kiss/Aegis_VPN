# Shared helpers for the Aegis VPN web installer. ASCII only on purpose.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$script:UA = 'AegisVPN-Installer/1.0 (Windows; PowerShell)'

function Get-Aegis {
  param(
    [string]$Url,
    [string]$Out,
    [int]$MinBytes = 10240,
    [string]$Magic = '',
    [int]$Retries = 3,
    [int]$TimeoutSec = 300
  )
  for ($i = 1; $i -le $Retries; $i++) {
    try {
      Write-Host "Download attempt $i of ${Retries}: $Url"
      if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out -Force }
      Invoke-WebRequest -Uri $Url -OutFile $Out -UserAgent $script:UA -UseBasicParsing -TimeoutSec $TimeoutSec | Out-Null
      $len = (Get-Item -LiteralPath $Out).Length
      if ($len -lt $MinBytes) { throw "Downloaded file is too small ($len bytes, need at least $MinBytes)" }
      if ($Magic) {
        $fs = [IO.File]::OpenRead($Out)
        try {
          $buf = New-Object byte[] $Magic.Length
          [void]$fs.Read($buf, 0, $buf.Length)
        } finally { $fs.Dispose() }
        $got = [Text.Encoding]::ASCII.GetString($buf)
        if ($got -ne $Magic) { throw "Unexpected file type (header '$got', expected '$Magic')" }
      }
      Write-Host "Download OK: $len bytes"
      return
    } catch {
      Write-Host "Attempt $i failed: $($_.Exception.Message)"
      if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out -Force -ErrorAction SilentlyContinue }
      if ($i -lt $Retries) { Start-Sleep -Seconds (3 * $i) }
    }
  }
  throw "Download failed after $Retries attempts: $Url"
}
